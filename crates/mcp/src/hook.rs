// SPDX-License-Identifier: AGPL-3.0-only
//! The pre-commit hook (A2): `lockpick hook install|uninstall|run`.
//!
//! `run` scans **what is about to be committed**: the project as it is on
//! disk, with every staged file replaced by its staged content, and reports
//! only findings in staged files. Project-wide rules (the Supabase migration
//! replay, for example) still see the whole project. When something at or
//! above the threshold is staged, the commit is blocked and the output ends
//! with a `<lockpick-fix>` block an agent can act on: the rule, the files,
//! the command that applies the verified fix, the masked diff and the manual
//! steps.
//!
//! `install` never overwrites a hook it did not write: it adds a marked
//! block to Husky's `pre-commit`, writes `.git/hooks/pre-commit` when there
//! is none, and prints the snippet for lefthook (whose YAML is the user's).

use anyhow::{bail, Context, Result};
use lockpick_engine::model::Severity;
use lockpick_engine::{builtin_rules, fix, output, safe_fs, scan, Lang, ScanOptions};
use lockpick_report_schema as schema;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::agent::mask_diff;
use crate::git;

/// First line after the shebang of a hook this module wrote.
const MARK: &str = "# lockpick:pre-commit v1";
const BLOCK_START: &str = "# >>> lockpick (added by `lockpick hook install`)";
const BLOCK_END: &str = "# <<< lockpick";
/// Staged content read for one run, in total.
const MAX_STAGED_BYTES: u64 = 64 * 1024 * 1024;

const GIT_HOOK: &str = "#!/bin/sh
# lockpick:pre-commit v1
# Installed by `lockpick hook install`; remove with `lockpick hook uninstall`.
# Scans the staged files and blocks the commit on a critical or high finding.
if command -v lockpick >/dev/null 2>&1; then
  exec lockpick hook run
fi
echo \"lockpick: not found on PATH. Install it (https://getlockpick.com) or run 'lockpick hook uninstall'.\" >&2
exit 1
";

/// The lines Husky's `pre-commit` gets, and what lefthook users paste.
const HUSKY_BLOCK: &str = "# >>> lockpick (added by `lockpick hook install`)
lockpick hook run || exit 1
# <<< lockpick
";

pub const LEFTHOOK_SNIPPET: &str = "pre-commit:
  commands:
    lockpick:
      run: lockpick hook run
";

/// How the repository runs its git hooks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Manager {
    /// Plain `.git/hooks` (or `core.hooksPath` inside the repository).
    Git,
    /// `.husky/pre-commit`.
    Husky,
    /// `lefthook.yml`: the user adds [`LEFTHOOK_SNIPPET`].
    Lefthook,
}

#[derive(Debug)]
pub struct InstallOutcome {
    pub manager: Manager,
    /// The file written, if any.
    pub path: Option<PathBuf>,
    /// The hook was already there.
    pub already: bool,
    /// For lefthook: what to add to its config.
    pub snippet: Option<&'static str>,
}

#[derive(Debug)]
pub struct UninstallOutcome {
    /// Files changed or removed.
    pub paths: Vec<PathBuf>,
}

fn detect(top: &Path) -> Manager {
    if top.join(".husky").is_dir() {
        Manager::Husky
    } else if [
        "lefthook.yml",
        "lefthook.yaml",
        ".lefthook.yml",
        ".lefthook.yaml",
    ]
    .iter()
    .any(|f| top.join(f).is_file())
    {
        Manager::Lefthook
    } else {
        Manager::Git
    }
}

/// The git hooks folder as (base, relative path), where base is the work
/// tree or the common git folder. Refuses a `core.hooksPath` outside both
/// (a global hooks folder would change every repository on the machine).
fn hooks_dir(top: &Path) -> Result<(PathBuf, String)> {
    let hooks = git::git_path(top, "hooks")?;
    let hooks = hooks.canonicalize().unwrap_or(hooks);
    let bases = [top.to_path_buf(), git::common_dir(top)?];
    for base in bases {
        let base = base.canonicalize().unwrap_or(base);
        if let Ok(rel) = hooks.strip_prefix(&base) {
            let rel: Vec<String> = rel
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect();
            return Ok((base, rel.join("/")));
        }
    }
    bail!(
        "git hooks live in {} (core.hooksPath), outside this repository; add `lockpick hook run` to the pre-commit hook there yourself",
        hooks.display()
    )
}

fn join_rel(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_string()
    } else {
        format!("{dir}/{name}")
    }
}

#[cfg(unix)]
fn make_executable(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut perm = std::fs::metadata(path)?.permissions();
    perm.set_mode(perm.mode() | 0o755);
    std::fs::set_permissions(path, perm)?;
    Ok(())
}

#[cfg(not(unix))]
fn make_executable(_: &Path) -> Result<()> {
    Ok(())
}

/// Installs the hook in the repository that contains `dir`.
pub fn install(dir: &Path) -> Result<InstallOutcome> {
    let top = git::toplevel(dir)?.canonicalize()?;
    match detect(&top) {
        Manager::Lefthook => Ok(InstallOutcome {
            manager: Manager::Lefthook,
            path: None,
            already: false,
            snippet: Some(LEFTHOOK_SNIPPET),
        }),
        Manager::Husky => {
            let rel = ".husky/pre-commit";
            let current = safe_fs::read(&top, rel)?;
            let path = top.join(".husky").join("pre-commit");
            if current.as_deref().is_some_and(|c| c.contains(BLOCK_START)) {
                return Ok(InstallOutcome {
                    manager: Manager::Husky,
                    path: Some(path),
                    already: true,
                    snippet: None,
                });
            }
            let mut text = current.unwrap_or_default();
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            text.push_str(HUSKY_BLOCK);
            safe_fs::write(&top, rel, &text)?;
            make_executable(&path)?;
            Ok(InstallOutcome {
                manager: Manager::Husky,
                path: Some(path),
                already: false,
                snippet: None,
            })
        }
        Manager::Git => {
            let (base, hooks) = hooks_dir(&top)?;
            let rel = join_rel(&hooks, "pre-commit");
            let path = base.join(&rel);
            match safe_fs::read(&base, &rel)? {
                Some(c) if c.contains(MARK) => Ok(InstallOutcome {
                    manager: Manager::Git,
                    path: Some(path),
                    already: true,
                    snippet: None,
                }),
                Some(_) => bail!(
                    "{} already exists and was not written by Lockpick; add the line `lockpick hook run || exit 1` to it",
                    path.display()
                ),
                None => {
                    safe_fs::write(&base, &rel, GIT_HOOK)?;
                    make_executable(&path)?;
                    Ok(InstallOutcome {
                        manager: Manager::Git,
                        path: Some(path),
                        already: false,
                        snippet: None,
                    })
                }
            }
        }
    }
}

/// Removes what [`install`] added, and nothing else.
pub fn uninstall(dir: &Path) -> Result<UninstallOutcome> {
    let top = git::toplevel(dir)?.canonicalize()?;
    let mut paths = Vec::new();
    let husky = ".husky/pre-commit";
    if let Some(text) = safe_fs::read(&top, husky)? {
        if let Some(rest) = remove_block(&text) {
            safe_fs::write(&top, husky, &rest)?;
            paths.push(top.join(".husky").join("pre-commit"));
        }
    }
    if let Ok((base, hooks)) = hooks_dir(&top) {
        let rel = join_rel(&hooks, "pre-commit");
        if safe_fs::read(&base, &rel)?.is_some_and(|c| c.contains(MARK)) {
            safe_fs::remove(&base, &rel)?;
            paths.push(base.join(&rel));
        }
    }
    Ok(UninstallOutcome { paths })
}

/// `text` without the marked block, or `None` when there is none.
fn remove_block(text: &str) -> Option<String> {
    let start = text.find(BLOCK_START)?;
    let end = text[start..].find(BLOCK_END)? + start + BLOCK_END.len();
    let end = if text[end..].starts_with("\r\n") {
        end + 2
    } else if text[end..].starts_with('\n') {
        end + 1
    } else {
        end
    };
    Some(format!("{}{}", &text[..start], &text[end..]))
}

#[derive(Clone, Debug)]
pub struct RunOptions {
    /// Lowest severity that blocks the commit.
    pub fail_on: Severity,
    pub lang: Lang,
}

impl Default for RunOptions {
    fn default() -> Self {
        RunOptions {
            fail_on: Severity::High,
            lang: Lang::En,
        }
    }
}

/// A verified patch for the blocking findings.
#[derive(Debug)]
pub struct HookFix {
    pub rules: Vec<String>,
    pub files: Vec<String>,
    /// Unified diff, secrets masked.
    pub diff: String,
    pub manual: Vec<String>,
}

#[derive(Debug)]
pub struct RunOutcome {
    /// Staged files looked at.
    pub staged: usize,
    /// Findings in staged files, worst first.
    pub findings: Vec<schema::Finding>,
    /// Those at or above the threshold.
    pub blocking: usize,
    pub fail_on: Severity,
    pub fix: Option<HookFix>,
    /// Blocking findings whose file has unstaged changes: no patch offered.
    pub unstaged_changes: bool,
    pub duration_ms: u128,
    pub lang: Lang,
}

impl RunOutcome {
    pub fn blocked(&self) -> bool {
        self.blocking > 0
    }

    /// 0 lets the commit through, 1 blocks it.
    pub fn exit_code(&self) -> u8 {
        u8::from(self.blocked())
    }
}

fn to_engine_sev(s: schema::Severity) -> Severity {
    match s {
        schema::Severity::Critical => Severity::Critical,
        schema::Severity::High => Severity::High,
        schema::Severity::Medium => Severity::Medium,
        schema::Severity::Low => Severity::Low,
        _ => Severity::Info,
    }
}

/// Scans what is staged in the repository that contains `dir`.
pub fn run(dir: &Path, opts: &RunOptions) -> Result<RunOutcome> {
    let started = Instant::now();
    let top = git::toplevel(dir)?
        .canonicalize()
        .context("cannot open the repository folder")?;
    let staged = git::staged_paths(&top)?;
    let mut out = RunOutcome {
        staged: staged.len(),
        findings: Vec::new(),
        blocking: 0,
        fail_on: opts.fail_on,
        fix: None,
        unstaged_changes: false,
        duration_ms: 0,
        lang: opts.lang,
    };
    if staged.is_empty() {
        out.duration_ms = started.elapsed().as_millis();
        return Ok(out);
    }
    let blobs = git::index_blobs(&top, &staged)?;
    let content = git::read_blobs(&top, &blobs, MAX_STAGED_BYTES)?;
    let staged_set: BTreeSet<&str> = staged.iter().map(String::as_str).collect();

    let mut scan_opts = ScanOptions::new();
    scan_opts.load.overlay = content.clone();
    let report = scan(&top, &scan_opts)?;
    let mut doc = output::to_report(&report, builtin_rules(), opts.lang);
    doc.findings
        .retain(|f| staged_set.contains(f.file.as_str()));
    let blocking: Vec<&schema::Finding> = doc
        .findings
        .iter()
        .filter(|f| to_engine_sev(f.severity) >= opts.fail_on)
        .collect();
    out.blocking = blocking.len();

    if !blocking.is_empty() {
        // A patch is built from the files on disk; offer it only when they
        // are what is staged, so applying it fixes what gets committed.
        // (Line endings aside: with core.autocrlf the index has LF and the
        // work tree CRLF, and the fixers keep the file's own endings.)
        let lf = |s: &str| s.replace("\r\n", "\n");
        let clean = blocking.iter().all(|f| {
            safe_fs::read(&top, &f.file)
                .ok()
                .flatten()
                .is_some_and(|disk| content.get(&f.file).map(|c| lf(c)) == Some(lf(&disk)))
        });
        if clean {
            let sel = fix::Selection {
                rules: Vec::new(),
                fingerprints: blocking.iter().map(|f| f.fingerprint.clone()).collect(),
            };
            let plan = fix::plan_selection(&top, &report, &sel)?;
            if !plan.is_empty() && plan.conflicts.is_empty() {
                let rules: BTreeSet<String> = plan
                    .patches
                    .iter()
                    .flat_map(|p| p.rules.iter().cloned())
                    .collect();
                out.fix = Some(HookFix {
                    rules: rules.into_iter().collect(),
                    files: plan.patches.iter().map(|p| p.file.clone()).collect(),
                    diff: plan.patches.iter().map(|p| mask_diff(&p.diff())).collect(),
                    manual: plan
                        .notes
                        .iter()
                        .map(|n| n.text.get(opts.lang).to_string())
                        .collect(),
                });
            }
        } else {
            out.unstaged_changes = true;
        }
    }
    out.findings = doc.findings;
    out.duration_ms = started.elapsed().as_millis();
    Ok(out)
}

fn sev_label(s: schema::Severity, lang: Lang) -> &'static str {
    match (to_engine_sev(s), lang) {
        (Severity::Critical, Lang::En) => "CRITICAL",
        (Severity::Critical, Lang::Pt) => "CRÍTICA",
        (Severity::High, Lang::En) => "HIGH",
        (Severity::High, Lang::Pt) => "ALTA",
        (Severity::Medium, Lang::En) => "MEDIUM",
        (Severity::Medium, Lang::Pt) => "MÉDIA",
        (Severity::Low, Lang::En) => "LOW",
        (Severity::Low, Lang::Pt) => "BAIXA",
        (Severity::Info, _) => "INFO",
    }
}

impl RunOutcome {
    /// What the hook prints (plain text, no color: agents read it too).
    pub fn render(&self) -> String {
        let pt = self.lang == Lang::Pt;
        let t = |en: &str, ptx: &str| if pt { ptx.to_string() } else { en.to_string() };
        let mut s = String::new();
        if !self.blocked() {
            let shown = self.findings.len();
            if shown == 0 {
                s.push_str(&t(
                    &format!(
                        "lockpick: {} staged file(s) checked, nothing found ({} ms)\n",
                        self.staged, self.duration_ms
                    ),
                    &format!(
                        "lockpick: {} arquivo(s) no stage conferido(s), nada encontrado ({} ms)\n",
                        self.staged, self.duration_ms
                    ),
                ));
            } else {
                s.push_str(&t(
                    &format!("lockpick: {shown} finding(s) below the blocking level in staged files; commit allowed ({} ms)\n", self.duration_ms),
                    &format!("lockpick: {shown} achado(s) abaixo do nível que bloqueia nos arquivos do stage; commit liberado ({} ms)\n", self.duration_ms),
                ));
                for f in &self.findings {
                    s.push_str(&format!(
                        "  {:<8} {}  {}:{}\n",
                        sev_label(f.severity, self.lang),
                        f.rule_id,
                        f.file,
                        f.line
                    ));
                }
            }
            return s;
        }
        s.push_str(&t(
            &format!(
                "lockpick: commit blocked: {} finding(s) in staged files\n\n",
                self.blocking
            ),
            &format!(
                "lockpick: commit bloqueado: {} achado(s) nos arquivos do stage\n\n",
                self.blocking
            ),
        ));
        let mut by_rule: BTreeMap<&str, Vec<&schema::Finding>> = BTreeMap::new();
        for f in self
            .findings
            .iter()
            .filter(|f| to_engine_sev(f.severity) >= self.fail_on)
        {
            by_rule.entry(f.rule_id.as_str()).or_default().push(f);
        }
        let mut groups: Vec<_> = by_rule.into_iter().collect();
        groups.sort_by(|a, b| b.1[0].severity.cmp(&a.1[0].severity).then(a.0.cmp(b.0)));
        for (rule, fs) in &groups {
            let f = fs[0];
            s.push_str(&format!(
                "  {:<8} {}  {}\n",
                sev_label(f.severity, self.lang),
                rule,
                f.title
            ));
            for f in fs {
                s.push_str(&format!("           {}:{}\n", f.file, f.line));
            }
            s.push_str(&format!("           {}\n\n", first_line(&f.fix)));
        }

        s.push_str("<lockpick-fix version=\"1\">\n");
        match &self.fix {
            Some(fx) => {
                let rules: String = fx.rules.iter().map(|r| format!(" --rule {r}")).collect();
                s.push_str(&format!(
                    "apply: lockpick fix{rules} --yes && git add -- {}\n",
                    fx.files.join(" ")
                ));
                s.push_str(&format!("files: {}\n", fx.files.join(", ")));
                for m in &fx.manual {
                    s.push_str(&format!("manual: {}\n", m.trim()));
                }
                s.push_str("diff (secret values masked; run the apply command rather than copying masked lines):\n");
                s.push_str(&fx.diff);
                if !fx.diff.ends_with('\n') {
                    s.push('\n');
                }
            }
            None => {
                if self.unstaged_changes {
                    s.push_str("apply: none (the files have unstaged changes; stage or stash them and commit again for a patch)\n");
                } else {
                    s.push_str("apply: none (no automatic fix; fix by hand as described above)\n");
                }
                for (rule, _) in &groups {
                    s.push_str(&format!("explain: lockpick explain {rule}\n"));
                }
            }
        }
        s.push_str("then: git commit again; the hook re-checks the staged files\n");
        s.push_str("</lockpick-fix>\n");
        s.push_str(&t(
            "\nFix the findings and commit again. Bypassing the hook (--no-verify) commits the hole.\n",
            "\nCorrija os achados e faça o commit de novo. Pular o hook (--no-verify) grava a falha.\n",
        ));
        s
    }
}

fn first_line(s: &str) -> &str {
    s.lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_only_the_marked_block() {
        let text = format!("npm test\n{HUSKY_BLOCK}echo done\n");
        assert_eq!(remove_block(&text).unwrap(), "npm test\necho done\n");
        assert!(remove_block("npm test\n").is_none());
        let crlf = text.replace('\n', "\r\n");
        assert_eq!(remove_block(&crlf).unwrap(), "npm test\r\necho done\r\n");
    }

    #[test]
    fn git_hook_carries_the_mark() {
        assert!(GIT_HOOK.starts_with("#!/bin/sh\n"));
        assert!(GIT_HOOK.contains(MARK));
        assert!(HUSKY_BLOCK.starts_with(BLOCK_START));
        assert!(HUSKY_BLOCK.trim_end().ends_with(BLOCK_END));
    }
}
