// SPDX-License-Identifier: AGPL-3.0-only
//! `lockpick ci` (C5): the check a pipeline runs. With a baseline it fails
//! only on what is new, so a pull request that adds one secret fails for
//! that secret, not for the twenty findings the project already had.
//!
//! Exit codes: 0 nothing new at or above `--fail-on`; 1 new findings at or
//! above it; 2 error (coded, see `errors.rs`).

use crate::config::Loaded;
use crate::errors::CliError;
use anyhow::{bail, Context, Result};
use lockpick_engine::{output, scan, Lang, Report, RuleSet, ScanOptions, Severity};
use lockpick_report_schema as schema;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// What `lockpick ci` was asked to do.
pub struct Options {
    pub path: PathBuf,
    pub baseline: Option<String>,
    pub diff: Option<String>,
    pub write_baseline: Option<PathBuf>,
    pub sarif: Option<PathBuf>,
    pub json: Option<PathBuf>,
    pub comment: bool,
    pub fail_on: Option<Severity>,
    pub osv_db: Vec<PathBuf>,
}

/// Scans `dir` the way `lockpick ci` does, with the project's settings.
fn scan_with_config(dir: &Path, opts: &ScanOptions, cfg: &Loaded) -> Result<Report> {
    let mut report = scan(dir, opts)?;
    cfg.apply(&mut report);
    Ok(report)
}

/// Scans the files of a git commit, in a temporary copy.
fn scan_rev(
    dir: &Path,
    rev: &str,
    label: &str,
    opts: &ScanOptions,
    cfg: &Loaded,
) -> Result<Baseline> {
    let tmp = tempfile::tempdir()?;
    let commit = crate::gitref::materialize(dir, rev, tmp.path())
        .map_err(|e| CliError::baseline(label, format!("{e:#}")))?;
    let report = scan_with_config(tmp.path(), opts, cfg)?;
    Ok(Baseline {
        label: label.to_string(),
        commit: Some(commit),
        fingerprints: report.findings.into_iter().map(|f| f.fingerprint).collect(),
    })
}

/// The baseline `--diff` or `--baseline` names, if any.
fn baseline(
    dir: &Path,
    diff: Option<&str>,
    file_or_ref: Option<&str>,
    opts: &ScanOptions,
    cfg: &Loaded,
) -> Result<Option<Baseline>> {
    if let Some(base) = diff {
        let fork = merge_base(dir, base).map_err(|e| CliError::baseline(base, format!("{e:#}")))?;
        return scan_rev(dir, &fork, base, opts, cfg).map(Some);
    }
    let Some(b) = file_or_ref else {
        return Ok(None);
    };
    if Path::new(b).is_file() {
        return Ok(Some(Baseline {
            label: b.to_string(),
            commit: None,
            fingerprints: read_baseline_file(Path::new(b))?,
        }));
    }
    scan_rev(dir, b, b, opts, cfg).map(Some)
}

/// `lockpick ci`.
pub fn run(
    o: &Options,
    cfg: &Loaded,
    rules: &RuleSet,
    lang: Lang,
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<ExitCode> {
    let mut opts = ScanOptions {
        only_rules: cfg.rules_to_run(&[], rules),
        osv_paths: o.osv_db.clone(),
        advisory_db: crate::db::for_scan(env, lang),
        ..ScanOptions::new()
    };
    opts.load.supabase = cfg.config.project.supabase;
    let mut full = scan_with_config(&o.path, &opts, cfg)?;
    full.root = o.path.display().to_string();
    let full_doc = output::to_report(&full, rules, lang);
    if full_doc.status == schema::Status::Empty {
        let app = crate::folder::project_above(&o.path);
        return Err(CliError::nothing_to_scan(&o.path, app.as_deref()).into());
    }
    if let Some(p) = &o.write_baseline {
        std::fs::write(p, baseline_json(&full)).map_err(|e| CliError::cannot_write(p, &e))?;
    }
    let service = provider(env);
    let base = match (
        o.diff.is_none() && o.baseline.is_none(),
        pull_request_base(env),
    ) {
        // A pull request with no baseline named: compare with its target
        // branch if this checkout has it, else report everything.
        (true, Some(target)) => match baseline(&o.path, Some(&target), None, &opts, cfg) {
            Ok(b) => b,
            Err(_) => {
                let ci = service.unwrap_or("CI");
                let why = match lang {
                    Lang::En => format!(
                        "{ci} · {target} is not in this checkout (fetch-depth: 0), so every finding counts."
                    ),
                    Lang::Pt => format!(
                        "{ci} · {target} não está neste checkout (fetch-depth: 0), então todo achado conta."
                    ),
                };
                writeln!(anstream::stderr(), "  {}", crate::render::clean(&why))?;
                None
            }
        },
        _ => baseline(
            &o.path,
            o.diff.as_deref(),
            o.baseline.as_deref(),
            &opts,
            cfg,
        )?,
    };
    let mut new = full.clone();
    let known = base.as_ref().map_or(0, |b| keep_new(&mut new, b));
    let doc = output::to_report(&new, rules, lang);

    let save = |p: &Path, v: &Value| -> Result<()> {
        let text = serde_json::to_string_pretty(v)? + "\n";
        std::fs::write(p, text).map_err(|e| CliError::cannot_write(p, &e).into())
    };
    if let Some(p) = &o.json {
        save(p, &serde_json::to_value(&doc)?)?;
    }
    if let Some(p) = &o.sarif {
        save(p, &output::to_sarif(&new, rules, lang))?;
    }

    let shown = o.path.display().to_string();
    let links = crate::term::Links::Off;
    let heading = base
        .as_ref()
        .map(|b| heading(new.findings.len(), b, known, lang));
    let view = crate::render::ReportView {
        lang,
        shown_path: &shown,
        root: None,
        links: &links,
        min: None,
        verbose: false,
        previous: None,
        config: cfg.summary(lang),
        heading,
    };
    let mut out = anstream::stdout().lock();
    out.write_all(crate::render::report(&doc, &view).as_bytes())?;
    out.flush()?;
    if let Some(warn) = hidden_warning(&full_doc, lang) {
        writeln!(anstream::stderr(), "  {}", crate::render::clean(&warn))?;
    }
    for n in &full_doc.notices {
        writeln!(
            anstream::stderr(),
            "  ! {}",
            crate::render::clean(&n.message)
        )?;
    }

    let summary = markdown(&doc, &full_doc, base.as_ref(), known, lang);
    if let Some(p) = env("GITHUB_STEP_SUMMARY") {
        step_summary(Path::new(&p), &summary)?;
    }
    if o.comment {
        // A fork's pull request gets a read-only token: the check still
        // counts, only the comment is skipped.
        let posted = env("GITHUB_TOKEN")
            .context("GITHUB_TOKEN is not set")
            .and_then(|token| comment(&pr_target(env)?, &token, &summary));
        let line = match (posted, lang) {
            (Ok(how), Lang::En) => format!("Pull request comment {how}."),
            (Ok("created"), Lang::Pt) => "Comentário criado no pull request.".into(),
            (Ok(_), Lang::Pt) => "Comentário atualizado no pull request.".into(),
            (Err(e), Lang::En) => format!("Could not comment on the pull request: {e:#}"),
            (Err(e), Lang::Pt) => format!("Não consegui comentar no pull request: {e:#}"),
        };
        writeln!(anstream::stderr(), "  {}", crate::render::clean(&line))?;
    }
    Ok(if fails(&new, o.fail_on) {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    })
}

/// The line above the new findings in the terminal.
fn heading(n: usize, b: &Baseline, known: usize, lang: Lang) -> String {
    let commit = b
        .commit
        .as_deref()
        .map(|c| format!(" ({})", &c[..c.len().min(7)]))
        .unwrap_or_default();
    let label = crate::render::clean(&b.label);
    match lang {
        Lang::En => format!(
            "{n} new problem{} since {label}{commit} · {known} already there",
            if n == 1 { "" } else { "s" }
        ),
        Lang::Pt => format!(
            "{n} {} desde {label}{commit} · {known} já existiam",
            if n == 1 { "falha nova" } else { "falhas novas" }
        ),
    }
}

/// Marks the pull request comment Lockpick keeps up to date.
pub const MARKER: &str = "<!-- lockpick:ci -->";

/// The CI service this runs on, from its environment variables.
pub fn provider(env: &dyn Fn(&str) -> Option<String>) -> Option<&'static str> {
    [
        ("GITHUB_ACTIONS", "GitHub Actions"),
        ("GITLAB_CI", "GitLab CI"),
        ("CIRCLECI", "CircleCI"),
        ("BUILDKITE", "Buildkite"),
        ("JENKINS_URL", "Jenkins"),
        ("TF_BUILD", "Azure Pipelines"),
        ("BITBUCKET_BUILD_NUMBER", "Bitbucket Pipelines"),
        ("VERCEL", "Vercel"),
        ("NETLIFY", "Netlify"),
        ("CI", "CI"),
    ]
    .into_iter()
    .find(|(k, _)| env(k).is_some())
    .map(|(_, n)| n)
}

/// The branch a pull request (GitHub) or merge request (GitLab) goes into,
/// as a remote-tracking ref.
pub fn pull_request_base(env: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let branch = env("GITHUB_BASE_REF").or_else(|| env("CI_MERGE_REQUEST_TARGET_BRANCH_NAME"))?;
    let rev = format!("origin/{branch}");
    crate::gitref::valid_rev(&rev).then_some(rev)
}

/// What the new scan is compared with.
pub struct Baseline {
    /// How the user named it (`origin/main`, `baseline.json`).
    pub label: String,
    /// Commit id, for a git baseline.
    pub commit: Option<String>,
    pub fingerprints: BTreeSet<String>,
}

/// Fingerprints from a report (`lockpick.report.v1`) or a baseline file
/// (`lockpick.baseline.v1`).
pub fn read_baseline_file(path: &Path) -> Result<BTreeSet<String>> {
    let text = std::fs::read_to_string(path).map_err(|e| {
        CliError::baseline(
            &path.display().to_string(),
            crate::errors::io_kind(&e).get(Lang::En).to_string(),
        )
    })?;
    let v: Value = serde_json::from_str(&text)
        .map_err(|e| CliError::baseline(&path.display().to_string(), e.to_string()))?;
    let list = match v["schema"].as_str() {
        Some(schema::SCHEMA_ID) => v["findings"].as_array().map(|a| {
            a.iter()
                .filter_map(|f| f["fingerprint"].as_str())
                .collect::<Vec<_>>()
        }),
        Some("lockpick.baseline.v1") => v["fingerprints"]
            .as_array()
            .map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>()),
        _ => None,
    };
    match list {
        Some(l) => Ok(l.into_iter().map(str::to_string).collect()),
        None => Err(CliError::baseline(
            &path.display().to_string(),
            "not a lockpick.report.v1 or lockpick.baseline.v1 file".into(),
        )
        .into()),
    }
}

/// The baseline file `--write-baseline` writes.
pub fn baseline_json(report: &Report) -> String {
    let fps: BTreeSet<&str> = report
        .findings
        .iter()
        .map(|f| f.fingerprint.as_str())
        .collect();
    let v = json!({
        "schema": "lockpick.baseline.v1",
        "tool": { "name": "lockpick", "version": lockpick_engine::VERSION },
        "fingerprints": fps,
    });
    serde_json::to_string_pretty(&v).expect("json") + "\n"
}

/// Removes the findings the baseline already had; returns how many.
pub fn keep_new(report: &mut Report, base: &Baseline) -> usize {
    let before = report.findings.len();
    report
        .findings
        .retain(|f| !base.fingerprints.contains(&f.fingerprint));
    before - report.findings.len()
}

/// The merge base of `base` and HEAD: what a pull request is compared with.
pub fn merge_base(dir: &Path, base: &str) -> Result<String> {
    if !crate::gitref::valid_rev(base) {
        bail!("not a git revision: {base:?}");
    }
    let o = std::process::Command::new("git")
        .current_dir(dir)
        .args([
            "-c",
            "core.fsmonitor=false",
            "merge-base",
            "--end-of-options",
            base,
            "HEAD",
        ])
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C")
        .stdin(std::process::Stdio::null())
        .output()
        .context("running git merge-base; is git installed?")?;
    if !o.status.success() {
        bail!(
            "git merge-base {base} HEAD failed (fetch the base with enough history: fetch-depth: 0)"
        );
    }
    Ok(String::from_utf8(o.stdout)?.trim().to_string())
}

/// Text from the project, made inert for Markdown: no HTML, no links, no
/// table breaks, no @mentions.
pub fn md(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in crate::render::clean(text).chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '|' => out.push_str("&#124;"),
            '@' => out.push_str("&#64;"),
            '`' => out.push_str("&#96;"),
            '[' | ']' | '(' | ')' | '*' | '_' | '~' | '#' | '!' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            '\n' | '\r' | '\t' => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

/// The shapes of `lockpick_tui::theme` (Markdown is always UTF-8).
fn sev_word(s: schema::Severity, lang: Lang) -> &'static str {
    use schema::Severity as S;
    match (s, lang) {
        (S::Critical, Lang::En) => "■ critical",
        (S::High, Lang::En) => "◆ high",
        (S::Medium, Lang::En) => "▲ medium",
        (S::Low, Lang::En) => "● low",
        (S::Info, Lang::En) => "○ info",
        (S::Critical, Lang::Pt) => "■ crítica",
        (S::High, Lang::Pt) => "◆ alta",
        (S::Medium, Lang::Pt) => "▲ média",
        (S::Low, Lang::Pt) => "● baixa",
        (S::Info, Lang::Pt) => "○ info",
    }
}

/// The Markdown for the step summary and the pull request comment.
pub fn markdown(
    new: &schema::Report,
    full: &schema::Report,
    base: Option<&Baseline>,
    known: usize,
    lang: Lang,
) -> String {
    let t = |en: &str, pt: &str| match lang {
        Lang::En => en.to_string(),
        Lang::Pt => pt.to_string(),
    };
    let n = new.summary.findings;
    let mut out = String::new();
    out.push_str(MARKER);
    out.push('\n');
    let title = match (n, base.is_some()) {
        (0, _) if full.summary.hidden > 0 => t(
            "No security problems shown",
            "Nenhuma falha de segurança mostrada",
        ),
        (0, true) => t(
            "No new security problems",
            "Nenhuma falha de segurança nova",
        ),
        (0, false) => t(
            "No security problems found",
            "Nenhuma falha de segurança encontrada",
        ),
        (n, true) => match lang {
            Lang::En => format!("{n} new security problem{}", if n == 1 { "" } else { "s" }),
            Lang::Pt => format!(
                "{n} falha{} de segurança nova{}",
                if n == 1 { "" } else { "s" },
                if n == 1 { "" } else { "s" }
            ),
        },
        (n, false) => match lang {
            Lang::En => format!("{n} security problem{}", if n == 1 { "" } else { "s" }),
            Lang::Pt => format!("{n} falha{} de segurança", if n == 1 { "" } else { "s" }),
        },
    };
    out.push_str(&format!("### ▚ Lockpick · {title}\n\n"));
    if let Some(warn) = hidden_warning(full, lang) {
        out.push_str(&format!("> [!WARNING]\n> {}\n\n", md(&warn)));
    }
    for n in &full.notices {
        out.push_str(&format!("> [!NOTE]\n> {}\n\n", md(&n.message)));
    }
    if n > 0 {
        out.push_str(&t(
            "| Severity | Problem | Where | Rule |\n|---|---|---|---|\n",
            "| Gravidade | Problema | Onde | Regra |\n|---|---|---|---|\n",
        ));
        for f in new.findings.iter().take(50) {
            out.push_str(&format!(
                "| {} | {} | <code>{}:{}</code> | {} |\n",
                sev_word(f.severity, lang),
                md(&f.title),
                md(&f.file),
                f.line,
                md(&f.rule_id)
            ));
        }
        if new.findings.len() > 50 {
            out.push_str(&match lang {
                Lang::En => format!("\n…and {} more.\n", new.findings.len() - 50),
                Lang::Pt => format!("\n…e mais {}.\n", new.findings.len() - 50),
            });
        }
        out.push('\n');
    }
    let mut foot = Vec::new();
    if let Some(b) = base {
        let commit = b
            .commit
            .as_deref()
            .map(|c| format!(" (<code>{}</code>)", &c[..c.len().min(7)]))
            .unwrap_or_default();
        foot.push(match lang {
            Lang::En => format!(
                "Compared with <code>{}</code>{commit}; {known} already there",
                md(&b.label)
            ),
            Lang::Pt => format!(
                "Comparado com <code>{}</code>{commit}; {known} já existiam",
                md(&b.label)
            ),
        });
    }
    if let Some(s) = &full.score {
        let note = full
            .grade_note(lang == Lang::Pt)
            .map(|x| format!(" {x}"))
            .unwrap_or_default();
        foot.push(match lang {
            Lang::En => format!("score {}{note} {}/100", s.grade, s.overall),
            Lang::Pt => format!("nota {}{note} {}/100", s.grade, s.overall),
        });
    }
    foot.push(format!("lockpick {}", lockpick_engine::VERSION));
    out.push_str(&foot.join(" · "));
    out.push_str("\n\n<sub>");
    out.push_str(&crate::render::disclaimer(lang));
    out.push_str("</sub>\n");
    out
}

/// The warning when `lockpick.toml` hid findings. In CI the file comes from
/// the pull request itself, so a pull request can waive its own findings:
/// the warning says so, every time.
fn hidden_warning(full: &schema::Report, lang: Lang) -> Option<String> {
    let n = full.summary.hidden;
    if n == 0 {
        return None;
    }
    let worst = full
        .hidden
        .iter()
        .filter_map(|h| h.worst)
        .max()
        .map(|w| {
            sev_word(w, lang)
                .trim_start_matches(|c: char| !c.is_alphabetic())
                .to_lowercase()
        })
        .unwrap_or_default();
    Some(match lang {
        Lang::En => format!(
            "{n} finding(s) hidden by lockpick.toml (worst: {worst}). The file is read from this checkout, so a pull request that edits it can hide its own findings: review changes to lockpick.toml."
        ),
        Lang::Pt => format!(
            "{n} achado(s) ocultado(s) pelo lockpick.toml (pior: {worst}). O arquivo é lido deste checkout, então um pull request que o altera pode ocultar os próprios achados: revise mudanças no lockpick.toml."
        ),
    })
}

/// Appends to `$GITHUB_STEP_SUMMARY`.
pub fn step_summary(path: &Path, text: &str) -> Result<()> {
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(path)
        .map_err(|e| CliError::cannot_write(path, &e))?;
    f.write_all(text.as_bytes())
        .map_err(|e| CliError::cannot_write(path, &e))?;
    Ok(())
}

/// Where a pull request comment goes, from the GitHub Actions environment.
#[derive(Debug, PartialEq, Eq)]
pub struct PrTarget {
    pub api: String,
    pub repo: String,
    pub number: u64,
}

pub fn pr_target(env: &dyn Fn(&str) -> Option<String>) -> Result<PrTarget> {
    let api = env("GITHUB_API_URL").unwrap_or_else(|| "https://api.github.com".into());
    if !api.starts_with("https://") || api.chars().any(|c| c.is_whitespace() || c.is_control()) {
        bail!("GITHUB_API_URL must be an https URL");
    }
    let repo = env("GITHUB_REPOSITORY").context("GITHUB_REPOSITORY is not set")?;
    let ok = |s: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    match repo.split_once('/') {
        Some((o, r)) if ok(o) && ok(r) && !r.starts_with('.') => {}
        _ => bail!("GITHUB_REPOSITORY is not owner/repo"),
    }
    let event = env("GITHUB_EVENT_PATH").context("GITHUB_EVENT_PATH is not set")?;
    let v: Value =
        serde_json::from_str(&std::fs::read_to_string(&event).context("reading the event")?)
            .context("reading the event")?;
    let number = v["pull_request"]["number"]
        .as_u64()
        .or_else(|| v["number"].as_u64())
        .context("not a pull request event")?;
    Ok(PrTarget {
        api: api.trim_end_matches('/').to_string(),
        repo,
        number,
    })
}

/// One GitHub API call through the system `curl`: HTTPS only, the token in
/// a header file (never on the command line, where other users can see
/// it), a time limit. Returns the response body.
fn github(token: &str, method: &str, url: &str, body: Option<&str>) -> Result<String> {
    let dir = tempfile::tempdir()?;
    let headers = dir.path().join("h");
    std::fs::write(
        &headers,
        format!(
            "Authorization: Bearer {token}\nAccept: application/vnd.github+json\nX-GitHub-Api-Version: 2022-11-28\nUser-Agent: lockpick/{}\n",
            lockpick_engine::VERSION
        ),
    )?;
    let mut c = std::process::Command::new("curl");
    c.args([
        "--silent",
        "--show-error",
        "--fail",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "--tlsv1.2",
        "--max-time",
        "30",
        "-X",
        method,
        "-H",
    ])
    .arg(format!("@{}", headers.display()));
    if let Some(b) = body {
        let file = dir.path().join("b");
        std::fs::write(&file, b)?;
        c.args(["-H", "Content-Type: application/json", "--data-binary"])
            .arg(format!("@{}", file.display()));
    }
    c.arg(url).stdin(std::process::Stdio::null());
    let o = c.output().context("running curl")?;
    if !o.status.success() {
        bail!(
            "{method} {url}: {}",
            crate::render::clean(String::from_utf8_lossy(&o.stderr).trim())
        );
    }
    Ok(String::from_utf8_lossy(&o.stdout).into_owned())
}

/// Creates the pull request comment, or updates the one Lockpick wrote
/// before (a bot comment carrying [`MARKER`]).
pub fn comment(target: &PrTarget, token: &str, text: &str) -> Result<&'static str> {
    let issue = format!(
        "{}/repos/{}/issues/{}",
        target.api, target.repo, target.number
    );
    let mut existing: Option<u64> = None;
    for page in 1..=10 {
        let list = github(
            token,
            "GET",
            &format!("{issue}/comments?per_page=100&page={page}"),
            None,
        )?;
        let v: Value = serde_json::from_str(&list).context("reading the comments")?;
        let Some(items) = v.as_array() else { break };
        existing = items
            .iter()
            .find(|c| {
                c["user"]["type"] == "Bot"
                    && c["body"].as_str().is_some_and(|b| b.starts_with(MARKER))
            })
            .and_then(|c| c["id"].as_u64());
        if existing.is_some() || items.len() < 100 {
            break;
        }
    }
    let body = json!({ "body": text }).to_string();
    match existing {
        Some(id) => {
            github(
                token,
                "PATCH",
                &format!("{}/repos/{}/issues/comments/{id}", target.api, target.repo),
                Some(&body),
            )?;
            Ok("updated")
        }
        None => {
            github(token, "POST", &format!("{issue}/comments"), Some(&body))?;
            Ok("created")
        }
    }
}

/// `lockpick ci --staged`: only what is about to be committed. The same
/// check as the pre-commit hook (`lockpick_mcp::hook::run`), with the
/// project's `lockpick.toml` applied on top. Exit 1 blocks the commit.
pub fn run_staged(
    dir: &Path,
    cfg: &Loaded,
    rules: &RuleSet,
    fail_on: Option<Severity>,
    lang: Lang,
) -> Result<ExitCode> {
    use lockpick_mcp::hook;
    let opts = hook::RunOptions {
        // With no threshold nothing blocks; `blocking` is recounted below.
        fail_on: fail_on.unwrap_or(Severity::Critical),
        lang,
    };
    let mut outcome = hook::run(dir, &opts)?;
    let hidden: usize = cfg
        .apply_to_findings(&mut outcome.findings, rules)
        .iter()
        .map(|h| h.count)
        .sum();
    let blocking: Vec<&schema::Finding> = outcome
        .findings
        .iter()
        .filter(|f| fail_on.is_some_and(|t| engine_sev(f.severity) >= t))
        .collect();
    // The patch was built for the findings before the config; offer it only
    // when every file it touches still has a blocking finding.
    let still_needed = outcome.fix.as_ref().is_some_and(|fx| {
        fx.files
            .iter()
            .all(|file| blocking.iter().any(|f| &f.file == file))
    });
    outcome.blocking = blocking.len();
    if !still_needed {
        outcome.fix = None;
    }
    // Plain text (agents read it too); control characters from the scanned
    // files are neutralized, CRLF lines in the diff shown as LF.
    let mut text = outcome.render().replace("\r\n", "\n");
    if hidden > 0 {
        text.push_str(&match lang {
            Lang::En => format!("lockpick: {hidden} finding(s) hidden by lockpick.toml\n"),
            Lang::Pt => format!("lockpick: {hidden} achado(s) ocultado(s) pelo lockpick.toml\n"),
        });
    }
    let mut out = anstream::stdout().lock();
    out.write_all(crate::render::clean(&text).as_bytes())?;
    out.flush()?;
    Ok(ExitCode::from(outcome.exit_code()))
}

fn engine_sev(s: schema::Severity) -> Severity {
    match s {
        schema::Severity::Critical => Severity::Critical,
        schema::Severity::High => Severity::High,
        schema::Severity::Medium => Severity::Medium,
        schema::Severity::Low => Severity::Low,
        _ => Severity::Info,
    }
}

/// Whether the new findings fail the build.
pub fn fails(new: &Report, fail_on: Option<Severity>) -> bool {
    fail_on
        .zip(new.max_severity())
        .is_some_and(|(t, max)| max >= t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env_of(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let v: Vec<(String, String)> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        move |k| v.iter().find(|(a, _)| a == k).map(|(_, b)| b.clone())
    }

    #[test]
    fn detects_ci_services() {
        assert_eq!(
            provider(&env_of(&[("GITHUB_ACTIONS", "true"), ("CI", "true")])),
            Some("GitHub Actions")
        );
        assert_eq!(
            provider(&env_of(&[("GITLAB_CI", "true")])),
            Some("GitLab CI")
        );
        assert_eq!(provider(&env_of(&[("CI", "1")])), Some("CI"));
        assert_eq!(provider(&env_of(&[])), None);
    }

    #[test]
    fn pull_request_targets() {
        assert_eq!(
            pull_request_base(&env_of(&[("GITHUB_BASE_REF", "main")])).as_deref(),
            Some("origin/main")
        );
        assert_eq!(
            pull_request_base(&env_of(&[(
                "CI_MERGE_REQUEST_TARGET_BRANCH_NAME",
                "develop"
            )]))
            .as_deref(),
            Some("origin/develop")
        );
        assert_eq!(
            pull_request_base(&env_of(&[("GITHUB_BASE_REF", "a b")])),
            None
        );
        assert_eq!(
            pull_request_base(&env_of(&[("GITHUB_REF", "refs/heads/main")])),
            None
        );
    }

    #[test]
    fn markdown_is_inert() {
        let hostile = "<img src=x onerror=alert(1)> @everyone [click](https://evil) | `x` ![i](u)";
        let m = md(hostile);
        for bad in ["<img", "@everyone", "](", "| `", "`x`"] {
            assert!(!m.contains(bad), "{bad:?} in {m}");
        }
        assert!(m.contains("&lt;img"));
        assert_eq!(md("a\nb"), "a b");
        assert!(!md("\u{1b}]52;c;x\u{7}").contains('\u{1b}'));
    }

    #[test]
    fn pr_target_from_the_actions_environment() {
        let tmp = tempfile::tempdir().unwrap();
        let ev = tmp.path().join("event.json");
        std::fs::write(&ev, r#"{"pull_request":{"number":42}}"#).unwrap();
        let e = ev.to_string_lossy().into_owned();
        let t = pr_target(&env_of(&[
            ("GITHUB_REPOSITORY", "acme/shop"),
            ("GITHUB_EVENT_PATH", &e),
        ]))
        .unwrap();
        assert_eq!(
            t,
            PrTarget {
                api: "https://api.github.com".into(),
                repo: "acme/shop".into(),
                number: 42
            }
        );
        for (k, v) in [
            ("GITHUB_API_URL", "http://api.github.com"),
            ("GITHUB_REPOSITORY", "acme/../x"),
            ("GITHUB_REPOSITORY", "acme/shop?x=1"),
        ] {
            let mut pairs = vec![
                ("GITHUB_REPOSITORY", "acme/shop"),
                ("GITHUB_EVENT_PATH", e.as_str()),
            ];
            pairs.retain(|(a, _)| *a != k);
            pairs.push((k, v));
            assert!(pr_target(&env_of(&pairs)).is_err(), "{k}={v}");
        }
        std::fs::write(&ev, r#"{"ref":"refs/heads/main"}"#).unwrap();
        assert!(pr_target(&env_of(&[
            ("GITHUB_REPOSITORY", "acme/shop"),
            ("GITHUB_EVENT_PATH", &e)
        ]))
        .is_err());
    }

    #[test]
    fn baseline_files_of_both_kinds() {
        let tmp = tempfile::tempdir().unwrap();
        let a = tmp.path().join("a.json");
        std::fs::write(
            &a,
            r#"{"schema":"lockpick.baseline.v1","fingerprints":["x","y"]}"#,
        )
        .unwrap();
        assert_eq!(read_baseline_file(&a).unwrap().len(), 2);
        let b = tmp.path().join("b.json");
        std::fs::write(
            &b,
            r#"{"schema":"lockpick.report.v1","findings":[{"fingerprint":"z"}]}"#,
        )
        .unwrap();
        assert_eq!(
            read_baseline_file(&b)
                .unwrap()
                .into_iter()
                .collect::<Vec<_>>(),
            ["z"]
        );
        let c = tmp.path().join("c.json");
        std::fs::write(&c, "{}").unwrap();
        assert!(read_baseline_file(&c).is_err());
    }
}
