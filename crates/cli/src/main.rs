// SPDX-License-Identifier: AGPL-3.0-only
//! `lockpick`: we pick your app's locks before attackers do.

mod ask;
mod badge;
mod ci;
mod config;
mod db;
mod doctor;
mod document;
mod errors;
mod fixing;
mod folder;
mod githistory;
mod gitref;
mod history;
mod home;
mod init;
mod install;
mod locale;
mod news;
mod progress;
mod render;
mod term;
mod update;
mod watch;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand, ValueEnum};
use errors::CliError;
use lockpick_engine::{fix, output, scan, Lang, RuleSet, ScanOptions, Severity};
use lockpick_report_schema as schema;
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "lockpick",
    version,
    about = "We pick your app's locks before attackers do.",
    long_about = "Lockpick scans an app folder on your machine for the security holes AI-built apps ship with \
                  (leaked keys, Supabase tables without RLS, open Firebase rules, unverified Stripe webhooks, \
                  vulnerable packages...), shows the proof, and suggests verified fixes.\n\n\
                  Everything runs locally: no code, findings or telemetry leave your machine.",
    after_help = "Exit codes: 0 nothing at or above --fail-on, 1 findings at or above --fail-on, \
                  2 error (the message has an LP-E0xx code; see https://getlockpick.com/docs/errors)."
)]
struct Cli {
    /// Without one, an interactive terminal opens the start screen.
    #[command(subcommand)]
    command: Option<Command>,

    /// Language of the report [default: from LOCKPICK_LANG, LANG or the system].
    #[arg(long, global = true, value_name = "pt|en")]
    lang: Option<String>,

    /// Disable colors.
    #[arg(long, global = true)]
    no_color: bool,
}

#[derive(Clone, Copy, ValueEnum)]
enum FailOn {
    Critical,
    High,
    Medium,
    Low,
    Info,
    None,
}

/// Where the settings come from.
#[derive(clap::Args, Clone, Default)]
struct ConfigArgs {
    /// Settings file [default: lockpick.toml in the folder, if any].
    #[arg(long, value_name = "FILE", conflicts_with = "no_config")]
    config: Option<PathBuf>,
    /// Ignore lockpick.toml.
    #[arg(long)]
    no_config: bool,
}

impl ConfigArgs {
    fn load(&self, folder: &Path, rules: &RuleSet) -> Result<config::Loaded> {
        if self.no_config {
            return Ok(config::Loaded::default());
        }
        config::load(folder, self.config.as_deref(), rules)
    }
}

#[derive(Subcommand)]
enum HookAction {
    /// Install it in this repository (git hooks or Husky; prints the lefthook snippet).
    Install {
        /// A folder inside the repository.
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Remove what `lockpick hook install` added, and nothing else.
    Uninstall {
        /// A folder inside the repository.
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// What the hook runs: `lockpick ci --staged`.
    Run {
        /// A folder inside the repository.
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Block the commit on a staged finding of this severity or worse [default: high].
        #[arg(long, value_enum)]
        fail_on: Option<FailOn>,
        #[command(flatten)]
        config: ConfigArgs,
    },
}

#[derive(Subcommand)]
enum Command {
    /// Scan a project folder and print the report.
    ///
    /// In a terminal, the steps show on stderr as they run; set
    /// LOCKPICK_NO_MOTION=1 (or run in CI) to print them only when done.
    Scan {
        /// Folder to scan.
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Print the report as JSON (lockpick.report.v1).
        #[arg(long, conflicts_with = "sarif")]
        json: bool,
        /// Print the report as SARIF 2.1.0 (GitHub code scanning).
        #[arg(long)]
        sarif: bool,
        /// Write the report as a document to hand over (pdf needs -o).
        #[arg(long, value_enum, conflicts_with_all = ["json", "sarif"])]
        format: Option<document::Format>,
        /// Write the report to a file instead of stdout.
        #[arg(short, long, value_name = "FILE", required_if_eq("format", "pdf"))]
        output: Option<PathBuf>,
        #[command(flatten)]
        doc: document::DocArgs,
        /// Exit with code 1 when a finding of this severity or worse exists [default: high].
        #[arg(long, value_enum)]
        fail_on: Option<FailOn>,
        /// Hide problems below this severity in the terminal report.
        #[arg(long, value_name = "SEVERITY")]
        min_severity: Option<Severity>,
        /// Leave out findings Lockpick is less sure about than this (low, medium,
        /// high) everywhere: report, grade and exit code.
        #[arg(long, value_name = "LEVEL")]
        min_confidence: Option<lockpick_engine::model::Confidence>,
        /// Only run these rules (repeatable).
        #[arg(long = "rule", value_name = "ID")]
        rules: Vec<String>,
        /// Extra OSV advisories (folder of OSV JSON files, e.g. an export from osv.dev).
        #[arg(long, value_name = "DIR")]
        osv_db: Vec<PathBuf>,
        /// Show every place, the proof and the plain-language explanation.
        #[arg(short, long)]
        verbose: bool,
        /// A folder with nothing to scan is not an error (exit 0 instead of 2).
        #[arg(long)]
        allow_empty: bool,
        /// Also look for secrets in the git history: every old version of every
        /// file, on all branches and tags (read with git plumbing, nothing is
        /// changed). A key that was deleted is still readable there.
        #[arg(long, conflicts_with_all = ["watch", "interactive"])]
        git_history: bool,
        /// Stop reading the git history after this many seconds (the oldest
        /// versions are the ones left out, and the report says so).
        #[arg(long, value_name = "SECONDS", requires = "git_history", default_value_t = githistory::DEFAULT_TIMEOUT_SECS)]
        git_history_timeout: u64,
        /// Skip files that were clean in an earlier scan with the same bytes,
        /// rules and Lockpick binary. Same result, faster on big projects. The
        /// cache keeps only keyed hashes, never code or findings
        /// (`lockpick cache clear` empties it).
        #[arg(long)]
        incremental: bool,
        /// Keep watching: scan again on every save and print only what changed
        /// (same as `lockpick watch`). Ctrl-C stops.
        #[arg(short, long, conflicts_with_all = ["json", "sarif", "format", "output", "fail_on", "allow_empty", "interactive"])]
        watch: bool,
        /// Browse the findings and fix them interactively (same as `lockpick ui`).
        #[arg(short, long, conflicts_with_all = ["json", "sarif", "format", "output"])]
        interactive: bool,
        #[command(flatten)]
        config: ConfigArgs,
    },
    /// Scan, then scan again on every save and print only what changed.
    ///
    /// Respects .lockpickignore and lockpick.toml (editing them reloads
    /// them). Read only: nothing is written to the project. Ctrl-C stops.
    Watch {
        /// Folder to watch.
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Hide problems below this severity.
        #[arg(long, value_name = "SEVERITY")]
        min_severity: Option<Severity>,
        /// Only run these rules (repeatable).
        #[arg(long = "rule", value_name = "ID")]
        rules: Vec<String>,
        /// Extra OSV advisories (folder of OSV JSON files).
        #[arg(long, value_name = "DIR")]
        osv_db: Vec<PathBuf>,
        /// Show what an attacker could do with each new problem.
        #[arg(short, long)]
        verbose: bool,
        #[command(flatten)]
        config: ConfigArgs,
    },
    /// Browse the findings in the terminal and fix them one by one.
    ///
    /// Panels for the list, the detail and the fix's diff; vim keys (j/k,
    /// g/G, Tab, ? for help). `f` previews a fix and proves it with a
    /// re-scan, `y` writes it with a backup and scans again, `u` undoes it.
    /// `F` fixes everything at once (with the grade it leads to), `c`/`C`
    /// narrow the list to a category, and the detail shows the attacker's
    /// path. Keyboard only; works without colors (--no-color, NO_COLOR).
    #[command(verbatim_doc_comment)]
    Ui {
        /// Folder to scan.
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Exit with code 1 when a finding of this severity or worse is left [default: high].
        #[arg(long, value_enum)]
        fail_on: Option<FailOn>,
        /// Only run these rules (repeatable).
        #[arg(long = "rule", value_name = "ID")]
        rules: Vec<String>,
        /// Extra OSV advisories (folder of OSV JSON files).
        #[arg(long, value_name = "DIR")]
        osv_db: Vec<PathBuf>,
        #[command(flatten)]
        config: ConfigArgs,
    },
    /// The check for a CI pipeline: with a baseline, fails only on new findings.
    ///
    /// Writes a Markdown summary to $GITHUB_STEP_SUMMARY when it is set.
    /// Exit codes: 0 nothing new at or above --fail-on, 1 new findings at or
    /// above it, 2 error.
    #[command(verbatim_doc_comment)]
    Ci {
        /// Folder to scan.
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Check only what is staged for commit (the pre-commit check): findings in
        /// staged files, with their staged content, and a patch block an agent can apply.
        #[arg(long, conflicts_with_all = ["baseline", "diff", "write_baseline", "sarif", "json", "comment", "osv_db"])]
        staged: bool,
        /// Only report findings not in this baseline: a git ref (origin/main)
        /// or a file from `lockpick ci --write-baseline` or `lockpick scan --json`
        /// [default: [ci] baseline in lockpick.toml].
        #[arg(long, value_name = "FILE|REF", conflicts_with = "diff")]
        baseline: Option<String>,
        /// Only report findings new since this branch forked off <BASE> (merge base).
        #[arg(long, value_name = "BASE")]
        diff: Option<String>,
        /// Write the fingerprints of every finding to FILE, to use as --baseline later.
        #[arg(long, value_name = "FILE")]
        write_baseline: Option<PathBuf>,
        /// Also write the new findings as SARIF 2.1.0 to FILE.
        #[arg(long, value_name = "FILE")]
        sarif: Option<PathBuf>,
        /// Also write the new findings as JSON (lockpick.report.v1) to FILE.
        #[arg(long, value_name = "FILE")]
        json: Option<PathBuf>,
        /// Post the summary on the pull request, updating Lockpick's earlier comment
        /// (GitHub Actions; needs GITHUB_TOKEN with pull-requests: write).
        #[arg(long)]
        comment: bool,
        /// Exit with code 1 when a new finding of this severity or worse exists [default: high].
        #[arg(long, value_enum)]
        fail_on: Option<FailOn>,
        /// Extra OSV advisories (folder of OSV JSON files).
        #[arg(long, value_name = "DIR")]
        osv_db: Vec<PathBuf>,
        #[command(flatten)]
        config: ConfigArgs,
    },
    /// Write a lockpick.toml for this project (and, if asked, a .lockpickignore and a GitHub workflow).
    Init {
        /// Project folder.
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Also write .github/workflows/lockpick.yml.
        #[arg(long)]
        workflow: bool,
        /// Also write a .lockpickignore.
        #[arg(long)]
        ignore: bool,
        /// Also install the pre-commit hook (`lockpick hook install`).
        #[arg(long)]
        hook: bool,
        /// Write lockpick.toml, .lockpickignore and the workflow without asking
        /// (the hook only with --hook).
        #[arg(short, long)]
        yes: bool,
    },
    /// The pre-commit hook: blocks a commit with a critical or high finding in staged files.
    Hook {
        #[command(subcommand)]
        action: HookAction,
    },
    /// Print a saved report (`lockpick scan --json`) like `lockpick scan` does.
    Show {
        /// The report file (lockpick.report.v1 JSON).
        file: PathBuf,
        /// Hide problems below this severity.
        #[arg(long, value_name = "SEVERITY")]
        min_severity: Option<Severity>,
        /// Show every place, the proof and the plain-language explanation.
        #[arg(short, long)]
        verbose: bool,
    },
    /// Turn a saved report (`lockpick scan --json`) into HTML, Markdown, PDF
    /// or an SVG grade badge for a README.
    Report {
        /// The report file (lockpick.report.v1 JSON).
        file: PathBuf,
        /// Document format.
        #[arg(long, value_enum, default_value = "html")]
        format: document::Format,
        /// Where to write it (stdout for html, md and badge when left out).
        #[arg(short, long, value_name = "FILE", required_if_eq("format", "pdf"))]
        output: Option<PathBuf>,
        #[command(flatten)]
        doc: document::DocArgs,
    },
    /// Suggest patches for common findings and prove they close them.
    Fix {
        /// Folder to fix.
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Show the diff and the re-scan result without writing anything.
        #[arg(long, conflicts_with_all = ["yes", "undo"])]
        dry_run: bool,
        /// Write without asking (required when not running in a terminal).
        #[arg(short, long)]
        yes: bool,
        /// Put back the files changed by the last `lockpick fix` (same as `lockpick undo`).
        #[arg(long, conflicts_with_all = ["rules", "yes", "patch"])]
        undo: bool,
        /// Ask about each patch (y/n/a/d/q), also when stdin is not a terminal
        /// [default in a terminal].
        #[arg(short, long, visible_alias = "interactive", short_alias = 'i', conflicts_with_all = ["yes", "dry_run"])]
        patch: bool,
        /// Only fix these rules (repeatable).
        #[arg(long = "rule", value_name = "ID")]
        rules: Vec<String>,
        /// Fix everything at once: plan every automatic fix, check for
        /// conflicts, show the grade it leads to, then the same review file
        /// by file (or write it all with --yes).
        #[arg(long, conflicts_with = "undo")]
        all: bool,
        /// Put back the files of a fix that was interrupted (a crash, a
        /// kill): shows what changes, then asks (or --yes).
        #[arg(long, conflicts_with_all = ["dry_run", "undo", "patch", "rules", "all"])]
        recover: bool,
    },
    /// Put back the files changed by the last `lockpick fix`.
    ///
    /// Refuses when a file was edited after the fix, so no work is lost.
    Undo {
        /// Project folder.
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Check this install: version, copies on the PATH, config, terminal, permissions.
    Doctor {
        /// Project folder whose lockpick.toml is checked.
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Update lockpick: verified in place for the install script, or the
    /// package manager's command.
    ///
    /// With `lockpick db update`, the only command that goes online. A copy from the install script is
    /// replaced only after the release's SHA256SUMS checks out against the
    /// signing key built into this binary, and the archive against it.
    Update {
        /// Only say whether there is a newer release.
        #[arg(long)]
        check: bool,
        /// Install this version instead of the latest (e.g. 0.2.1).
        #[arg(long, value_name = "VERSION")]
        version: Option<String>,
    },
    /// The OSV advisory base dependencies are checked against.
    ///
    /// A base of the most used packages is built in; `lockpick db update`
    /// installs the full one (npm and PyPI, published daily), only after its
    /// signature checks out against the key built into this binary.
    Db {
        #[command(subcommand)]
        action: DbAction,
    },
    /// List the rules.
    Rules {
        /// Print as JSON.
        #[arg(long)]
        json: bool,
    },
    /// What is new in this version.
    News,
    /// Explain a rule in plain language.
    Explain {
        /// Rule id, e.g. LP-SUPA-001.
        id: String,
    },
    /// Ask about a rule: what it means, how it is attacked, how to fix it,
    /// what to do about a false positive.
    ///
    /// Answers come from the rule itself, offline; without a question, all
    /// of them. Example: lockpick ask LP-SUPA-001 how do I fix it
    #[command(verbatim_doc_comment)]
    Ask {
        /// Rule id, e.g. LP-SUPA-001.
        id: String,
        /// The question, in English or Portuguese.
        question: Vec<String>,
    },
    /// Print the shell completion script for bash, zsh, fish, powershell or elvish.
    ///
    /// bash: lockpick completions bash > ~/.local/share/bash-completion/completions/lockpick
    /// zsh:  lockpick completions zsh > "${fpath[1]}/_lockpick"
    /// fish: lockpick completions fish > ~/.config/fish/completions/lockpick.fish
    /// PowerShell: lockpick completions powershell >> $PROFILE
    #[command(verbatim_doc_comment)]
    Completions {
        /// The shell.
        #[arg(value_enum)]
        shell: clap_complete::Shell,
    },
    /// The scan cache used by `watch` and `scan --incremental`.
    Cache {
        #[command(subcommand)]
        action: CacheAction,
    },
}

#[derive(Subcommand)]
enum CacheAction {
    /// Print the cache folder.
    Path,
    /// Delete every cache file (only files Lockpick wrote there).
    Clear,
}

#[derive(Subcommand)]
enum DbAction {
    /// Download the latest full base, verify its signature and install it.
    Update {
        /// Install this base file instead of downloading (its signature is
        /// FILE.minisig unless --sig says otherwise).
        #[arg(long, value_name = "FILE")]
        file: Option<PathBuf>,
        /// Signature of --file.
        #[arg(long, value_name = "FILE", requires = "file")]
        sig: Option<PathBuf>,
    },
    /// Show which base scans use and how old it is.
    Status,
}

fn threshold(f: FailOn) -> Option<Severity> {
    match f {
        FailOn::Critical => Some(Severity::Critical),
        FailOn::High => Some(Severity::High),
        FailOn::Medium => Some(Severity::Medium),
        FailOn::Low => Some(Severity::Low),
        FailOn::Info => Some(Severity::Info),
        FailOn::None => None,
    }
}

/// `lockpick db update` and `lockpick db status`.
fn run_db(action: DbAction, lang: Lang) -> Result<ExitCode> {
    use lockpick_engine::osvdb;
    let say = |text: String| -> Result<()> {
        let mut out = anstream::stdout().lock();
        writeln!(out, "  {}", render::clean(&text))?;
        Ok(())
    };
    let dir = db::dir(&env);
    let age = |generated: u64| {
        let d = db::age_days(generated);
        render::t(
            lang,
            &format!(
                "{} ({d} day{} old)",
                osvdb::date(generated),
                if d == 1 { "" } else { "s" }
            ),
            &format!(
                "{} ({d} dia{})",
                osvdb::date(generated),
                if d == 1 { "" } else { "s" }
            ),
        )
    };
    match action {
        DbAction::Update { file, sig } => {
            let dir = dir.ok_or_else(|| {
                CliError::db_update_failed(
                    "no cache folder on this system (set LOCKPICK_OSV_DIR)".into(),
                )
            })?;
            let outcome = db::update(&dir, file.as_deref(), sig.as_deref())
                .map_err(|e| CliError::db_update_failed(format!("{e:#}")))?;
            match outcome {
                db::Outcome::UpToDate { generated } => say(render::t(
                    lang,
                    &format!("The advisory base is up to date: {}.", age(generated)),
                    &format!("A base de alertas já está em dia: {}.", age(generated)),
                ))?,
                db::Outcome::Installed { generated, advisories, previous } => {
                    say(render::t(
                        lang,
                        &format!(
                            "Advisory base of {} installed: {advisories} advisories, signature verified{}.",
                            osvdb::date(generated),
                            previous.map(|p| format!(" (was {})", osvdb::date(p))).unwrap_or_default()
                        ),
                        &format!(
                            "Base de alertas de {} instalada: {advisories} alertas, assinatura conferida{}.",
                            osvdb::date(generated),
                            previous.map(|p| format!(" (era de {})", osvdb::date(p))).unwrap_or_default()
                        ),
                    ))?
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        DbAction::Status => {
            let builtin = osvdb::bundled_db();
            say(render::t(
                lang,
                &format!(
                    "Built in: {} · {} advisories (most used packages)",
                    age(builtin.generated),
                    builtin.len()
                ),
                &format!(
                    "Embutida: {} · {} alertas (pacotes mais usados)",
                    age(builtin.generated),
                    builtin.len()
                ),
            ))?;
            match db::installed(dir.as_deref(), osvdb::DB_PUBLIC_KEY) {
                db::Installed::None => say(render::t(
                    lang,
                    "Full base: not installed. Install it: lockpick db update",
                    "Base completa: não instalada. Instale: lockpick db update",
                ))?,
                db::Installed::Ok(s) => {
                    let stale = db::age_days(s.generated) > db::STALE_DAYS;
                    say(render::t(
                        lang,
                        &format!(
                            "Full base: {} · {} advisories · signature verified{}",
                            age(s.generated),
                            s.advisories.len(),
                            if stale {
                                " · update: lockpick db update"
                            } else {
                                ""
                            }
                        ),
                        &format!(
                            "Base completa: {} · {} alertas · assinatura conferida{}",
                            age(s.generated),
                            s.advisories.len(),
                            if stale {
                                " · atualize: lockpick db update"
                            } else {
                                ""
                            }
                        ),
                    ))?
                }
                db::Installed::Bad(e) => {
                    say(render::t(
                        lang,
                        &format!("Full base: NOT USED, it does not verify ({e}). Reinstall: lockpick db update"),
                        &format!("Base completa: NÃO USADA, não confere ({e}). Reinstale: lockpick db update"),
                    ))?;
                    return Ok(ExitCode::from(1));
                }
            }
            Ok(ExitCode::SUCCESS)
        }
    }
}

/// Columns to draw for: `COLUMNS`, else the terminal's, else 96.
fn columns() -> usize {
    env("COLUMNS")
        .and_then(|c| c.trim().parse().ok())
        .or_else(|| {
            std::io::stdout()
                .is_terminal()
                .then(lockpick_tui::terminal_width)
                .flatten()
                .map(usize::from)
        })
        .unwrap_or(render::DEFAULT_WIDTH)
}

fn env(key: &str) -> Option<String> {
    std::env::var(key).ok().filter(|v| !v.is_empty())
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let palette = lockpick_tui::theme::Palette::detect(&env);
    render::set_theme(
        palette,
        lockpick_tui::theme::truecolor(palette, &env),
        lockpick_tui::theme::ascii(&env),
    );
    render::set_width(columns());
    if cli.no_color || std::env::var_os("NO_COLOR").is_some() {
        anstream::ColorChoice::Never.write_global();
    }
    let flag = match cli.lang.as_deref().map(str::parse::<Lang>) {
        Some(Ok(l)) => Some(l),
        Some(Err(_)) => {
            let e = CliError::unknown_language(cli.lang.as_deref().unwrap_or(""));
            return fail(&e, locale::detect(None));
        }
        None => None,
    };
    if cli.command.as_ref().is_some_and(news_line_allowed) {
        if let Some(line) = news::check(&env, locale::detect(flag)) {
            let _ = anstream::stderr().write_all(line.as_bytes());
        }
    }
    // A project's lockpick.toml may set the language once it is read.
    let mut lang = Lang::En;
    let result = match cli.command {
        Some(command) => run(command, flag, &mut lang),
        None => start_screen(flag, &mut lang),
    };
    match result {
        Ok(code) => code,
        Err(e) => {
            // `lockpick scan | head` closes the pipe early: not an error.
            if e.downcast_ref::<std::io::Error>()
                .is_some_and(|io| io.kind() == std::io::ErrorKind::BrokenPipe)
            {
                return ExitCode::SUCCESS;
            }
            fail(&errors::classify(&e), lang)
        }
    }
}

/// The "new in" line (CL9) is for a person at a terminal: never with
/// machine output, in CI checks or hooks, or before `lockpick news` itself.
fn news_line_allowed(command: &Command) -> bool {
    let machine = match command {
        Command::Scan {
            json,
            sarif,
            format,
            output,
            ..
        } => *json || *sarif || format.is_some() || output.is_some(),
        Command::Rules { json } => *json,
        Command::Ci { .. }
        | Command::Hook { .. }
        | Command::Report { .. }
        | Command::News
        | Command::Completions { .. } => true,
        _ => false,
    };
    !machine && std::io::stderr().is_terminal() && std::io::stdout().is_terminal()
}

fn fail(e: &CliError, lang: Lang) -> ExitCode {
    let _ = anstream::stderr().write_all(render::error(e, lang).as_bytes());
    ExitCode::from(e.exit)
}

fn write_out(output: Option<&Path>, text: impl AsRef<[u8]>) -> Result<()> {
    let text = text.as_ref();
    match output {
        Some(p) => std::fs::write(p, text).map_err(|e| CliError::cannot_write(p, &e).into()),
        None => {
            let mut out = std::io::stdout().lock();
            out.write_all(text)?;
            out.flush()?;
            Ok(())
        }
    }
}

/// The scan cache folder, or `None` (with one line on stderr) when it holds
/// files Lockpick did not write: the scan then runs without a cache.
pub(crate) fn cache_dir(lang: Lang) -> Option<PathBuf> {
    let dir = lockpick_engine::cache::default_dir()?;
    if let Some(warning) = cache_warning(&dir, lang) {
        let _ = writeln!(anstream::stderr(), "  ! {warning}");
        return None;
    }
    Some(dir)
}

fn cache_warning(dir: &Path, lang: Lang) -> Option<String> {
    lockpick_engine::cache::holds_other_files(dir).then(|| {
        let shown = dir.display().to_string();
        let d = render::clean(&shown);
        match lang {
            Lang::Pt => format!(
                "A pasta do cache ({d}) tem arquivos que não são do Lockpick, então a varredura segue sem cache. \
                 Aponte LOCKPICK_CACHE_DIR para uma pasta só dele."
            ),
            _ => format!(
                "The cache folder ({d}) holds files that are not Lockpick's, so the scan runs without a cache. \
                 Point LOCKPICK_CACHE_DIR at a folder of its own."
            ),
        }
    })
}

/// Reads and checks a saved `lockpick.report.v1` file.
fn read_report(file: &Path) -> Result<schema::Report> {
    let text = std::fs::read_to_string(file).map_err(|e| {
        CliError::cannot_read_report(file, errors::io_kind(&e).get(Lang::En).to_string())
    })?;
    let doc: schema::Report = serde_json::from_str(&text)
        .map_err(|e| CliError::cannot_read_report(file, e.to_string()))?;
    doc.check()
        .map_err(|e| CliError::cannot_read_report(file, e))?;
    Ok(doc)
}

/// Every id must name a rule, or the error suggests the closest one.
fn check_rules(rules: &RuleSet, ids: &[String]) -> Result<()> {
    for id in ids {
        if rules.get(id).is_none() {
            return Err(
                CliError::unknown_rule(id, rules.rules.iter().map(|r| r.rule.id.as_str())).into(),
            );
        }
    }
    Ok(())
}

/// Writes a checked plan with a backup, re-scans from disk and reports.
/// Exit 1 when a finding the plan targeted is still there.
fn write_fix(
    path: &Path,
    before: &lockpick_engine::Report,
    plan: &fix::FixPlan,
    opts: &ScanOptions,
    lang: Lang,
) -> Result<ExitCode> {
    let backup = plan.apply_with_backup(path).context("applying the fix")?;
    let after = scan(path, opts)?;
    let mut out = anstream::stdout().lock();
    out.write_all(render::applied(plan, before, &after, &backup, lang).as_bytes())?;
    out.flush()?;
    Ok(if fixing::left(plan, &after) > 0 {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    })
}

/// `lockpick fix --recover` (S1): lists what recovering the interrupted
/// fixes puts back, asks, and does exactly that.
fn recover_fix(path: &Path, yes: bool, lang: Lang) -> Result<ExitCode> {
    let journals = fix::Journals::user()?;
    let pending = fix::pending(path, &journals)?;
    let mut out = anstream::stdout().lock();
    out.write_all(render::recovery_plan(&pending, lang).as_bytes())?;
    out.flush()?;
    if pending.is_empty() {
        return Ok(ExitCode::SUCCESS);
    }
    if !yes {
        let stdin = std::io::stdin();
        if !stdin.is_terminal() {
            return Err(CliError::fix_needs_confirmation().into());
        }
        let mut err = anstream::stderr().lock();
        let ask = match lang {
            Lang::Pt => "  Recuperar? [s/N] ",
            _ => "  Recover? [y/N] ",
        };
        err.write_all(ask.as_bytes())?;
        err.flush()?;
        let mut line = String::new();
        stdin.read_line(&mut line)?;
        if !matches!(
            line.trim().to_ascii_lowercase().as_str(),
            "y" | "yes" | "s" | "sim"
        ) {
            out.write_all(render::not_written(lang).as_bytes())?;
            return Ok(ExitCode::SUCCESS);
        }
    }
    let done = fix::recover(path, &journals, &pending)?;
    out.write_all(render::recovered(&done, lang).as_bytes())?;
    Ok(ExitCode::SUCCESS)
}

/// A journal from Lockpick 0.3 or earlier, inside the project, is never
/// used (S1): say so once.
fn warn_legacy_journals(path: &Path, lang: Lang) {
    if fix::legacy_in_project(path).is_empty() {
        return;
    }
    let text = match lang {
        Lang::Pt => format!(
            "Há um registro de correção de uma versão antiga do Lockpick em {}. Ele não é mais usado (um registro dentro do projeto pode ser forjado). Se uma correção foi interrompida antes de você atualizar, confira os arquivos dela e apague essa pasta.",
            fix::journal::LEGACY_TX_DIR
        ),
        _ => format!(
            "Found a fix journal from an older Lockpick in {}. It is not used anymore (a journal inside the project can be forged). If a fix was interrupted before you updated, check its files, then delete that folder.",
            fix::journal::LEGACY_TX_DIR
        ),
    };
    let _ = writeln!(anstream::stderr(), "  ! {text}");
}

/// `lockpick fix` patch by patch: each diff, then y/n/a/d/q.
fn fix_one_by_one(
    path: &Path,
    before: &lockpick_engine::Report,
    plan: &fix::FixPlan,
    opts: &ScanOptions,
    rules: &RuleSet,
    lang: Lang,
) -> Result<ExitCode> {
    // Check the paths before asking, so the user is never asked to approve
    // a write that would be refused.
    plan.check(path).context("checking the fix")?;
    let mut text = String::new();
    render::brand_line(&mut text, lang, &render::t(lang, "fix", "correção"));
    let mut out = anstream::stdout().lock();
    out.write_all(text.as_bytes())?;
    let total = plan.patches.len();
    let stdin = std::io::stdin();
    let taken = fixing::choose(total, |i| {
        out.write_all(render::patch(&plan.patches[i], lang).as_bytes())?;
        out.flush()?;
        loop {
            let mut err = anstream::stderr().lock();
            err.write_all(fixing::prompt(i, total, lang).as_bytes())?;
            err.flush()?;
            let mut line = String::new();
            // End of input answers "quit": nothing is written.
            if stdin.read_line(&mut line)? == 0 {
                err.write_all(b"\n")?;
                return Ok(fixing::Answer::Quit);
            }
            if !stdin.is_terminal() {
                // Answers from a pipe are not echoed: show them.
                writeln!(err, "{}", render::clean(line.trim()))?;
            }
            match fixing::parse(&line) {
                Some(a) => return Ok(a),
                None => err.write_all(fixing::help(lang).as_bytes())?,
            }
        }
    })?;
    let chosen = match taken {
        Some(t) if !t.is_empty() => fixing::subset(plan, &t, before),
        _ => {
            out.write_all(render::not_written(lang).as_bytes())?;
            out.flush()?;
            return Ok(ExitCode::SUCCESS);
        }
    };
    // Patches can depend on each other: verify what was taken on its own.
    let v = fix::verify(path, before, &chosen, opts).context("verifying the fix")?;
    out.write_all(render::verified(&v, before, rules, lang).as_bytes())?;
    out.write_all(render::still_on_you(&chosen, lang).as_bytes())?;
    out.flush()?;
    drop(out);
    chosen.check(path).context("checking the fix")?;
    write_fix(path, before, &chosen, opts, lang)
}

/// `lockpick fix --all` (CL6): every automatic fix planned at once with
/// `fix::plan_all`, refused on a conflict or a fix that does not prove
/// itself, then the review file by file (or `--yes`). A part taken is
/// planned and verified again on its own before it is written.
fn fix_all(
    path: &Path,
    only: &[String],
    dry_run: bool,
    yes: bool,
    patch: bool,
    lang: Lang,
) -> Result<ExitCode> {
    let opts = ScanOptions::new();
    let before = scan(path, &opts)?;
    let sel = fix::Selection {
        rules: only.to_vec(),
        fingerprints: Vec::new(),
    };
    let all =
        fix::plan_all_selection(path, &before, &sel, &opts, &|_| {}).context("planning the fix")?;
    let mut out = anstream::stdout().lock();
    out.write_all(render::fix_all_head(&all, lang, dry_run).as_bytes())?;
    out.flush()?;
    if all.plan.is_empty() {
        return Ok(ExitCode::SUCCESS);
    }
    if !all.ready() {
        out.write_all(render::not_written(lang).as_bytes())?;
        return Ok(ExitCode::from(1));
    }
    all.plan.check(path).context("checking the fix")?;
    if dry_run {
        for p in &all.plan.patches {
            out.write_all(render::patch(p, lang).as_bytes())?;
        }
        out.write_all(render::still_on_you(&all.plan, lang).as_bytes())?;
        render::next_to(
            &mut out,
            lang,
            &format!(
                "lockpick fix {} --all   {}",
                path.display(),
                render::t(lang, "# write these changes", "# grava estas mudanças")
            ),
        )?;
        return Ok(ExitCode::SUCCESS);
    }
    if yes {
        drop(out);
        return write_fix(path, &before, &all.plan, &opts, lang);
    }
    if !(patch || std::io::stdin().is_terminal()) {
        return Err(CliError::fix_needs_confirmation().into());
    }
    let plan = &all.plan;
    let total = plan.patches.len();
    let stdin = std::io::stdin();
    let taken = fixing::choose(total, |i| {
        out.write_all(render::patch(&plan.patches[i], lang).as_bytes())?;
        out.flush()?;
        loop {
            let mut err = anstream::stderr().lock();
            err.write_all(fixing::prompt(i, total, lang).as_bytes())?;
            err.flush()?;
            let mut line = String::new();
            if stdin.read_line(&mut line)? == 0 {
                err.write_all(b"\n")?;
                return Ok(fixing::Answer::Quit);
            }
            if !stdin.is_terminal() {
                writeln!(err, "{}", render::clean(line.trim()))?;
            }
            match fixing::parse(&line) {
                Some(a) => return Ok(a),
                None => err.write_all(fixing::help(lang).as_bytes())?,
            }
        }
    })?;
    let taken = match taken {
        Some(t) if !t.is_empty() => t,
        _ => {
            out.write_all(render::not_written(lang).as_bytes())?;
            out.flush()?;
            return Ok(ExitCode::SUCCESS);
        }
    };
    if taken.len() == total {
        out.write_all(render::still_on_you(plan, lang).as_bytes())?;
        drop(out);
        return write_fix(path, &before, plan, &opts, lang);
    }
    // A part: planned and proved again on its own (patches can depend on
    // each other), with the grade that part leads to.
    let part = fixing::subset(plan, &taken, &before);
    let again = if part.targeted.is_empty() {
        None
    } else {
        let sel = fix::Selection {
            rules: Vec::new(),
            fingerprints: part.targeted.clone(),
        };
        Some(
            fix::plan_all_selection(path, &before, &sel, &opts, &|_| {})
                .context("planning the fix")?,
        )
    };
    let Some(again) = again.filter(|a| a.ready()) else {
        out.write_all(render::part_does_not_hold(lang).as_bytes())?;
        out.write_all(render::not_written(lang).as_bytes())?;
        return Ok(ExitCode::from(1));
    };
    out.write_all(render::prediction(&again, lang).as_bytes())?;
    out.write_all(render::still_on_you(&again.plan, lang).as_bytes())?;
    out.flush()?;
    drop(out);
    again.plan.check(path).context("checking the fix")?;
    write_fix(path, &before, &again.plan, &opts, lang)
}

/// `lockpick watch` and `lockpick scan --watch`.
fn watch_folder(s: watch::Settings, rules: &RuleSet, lang: &mut Lang) -> Result<ExitCode> {
    watch::run(&s, rules, lang)?;
    Ok(ExitCode::SUCCESS)
}

/// `lockpick ui` / `scan -i`: the interactive view, then one sober line.
/// Exit 1 when a finding at or above `fail_on` is left, like `scan`.
fn ui(
    path: &Path,
    report: lockpick_engine::Report,
    opts: &ScanOptions,
    cfg: &config::Loaded,
    fail_on: Option<Severity>,
    lang: Lang,
) -> Result<ExitCode> {
    if !(std::io::stdin().is_terminal() && std::io::stdout().is_terminal()) {
        return Err(CliError::ui_needs_terminal().into());
    }
    let root = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let rescan = || -> Result<lockpick_engine::Report> {
        let mut r = scan(path, opts)?;
        r.root = path.display().to_string();
        cfg.apply(&mut r);
        Ok(r)
    };
    let done = lockpick_tui::run(lockpick_tui::Options {
        root,
        lang,
        color: anstream::ColorChoice::global() != anstream::ColorChoice::Never,
        report,
        rescan: Box::new(rescan),
    })?;
    let (fixes, left) = (done.fixes, done.report.findings.len());
    let en = format!(
        "lockpick ui: {fixes} {} written, {left} {} left.",
        if fixes == 1 { "fix" } else { "fixes" },
        if left == 1 { "finding" } else { "findings" }
    );
    let pt = format!(
        "lockpick ui: {fixes} {}, {left} {}.",
        if fixes == 1 {
            "correção gravada"
        } else {
            "correções gravadas"
        },
        if left == 1 {
            "achado restante"
        } else {
            "achados restantes"
        }
    );
    let mut out = anstream::stdout().lock();
    writeln!(out, "  {}", render::t(lang, &en, &pt))?;
    out.flush()?;
    let failed = fail_on
        .zip(done.report.max_severity())
        .is_some_and(|(t, max)| max >= t);
    Ok(if failed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    })
}

/// `lockpick` alone (CL1): the start screen in an interactive terminal,
/// then the command its key asks for. Elsewhere, the help, as before.
fn start_screen(flag: Option<Lang>, lang_out: &mut Lang) -> Result<ExitCode> {
    use clap::CommandFactory;
    let interactive = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
    if !interactive || env("CI").is_some() {
        Cli::command()
            .error(
                clap::error::ErrorKind::MissingSubcommand,
                "a command is required (in a terminal, `lockpick` alone opens the start screen)",
            )
            .exit();
    }
    let lang = locale::detect(flag);
    *lang_out = lang;
    let recent = home::recent(&env);
    let osv_generated = match db::installed(
        db::dir(&env).as_deref(),
        lockpick_engine::osvdb::DB_PUBLIC_KEY,
    ) {
        db::Installed::Ok(s) => s.generated,
        _ => lockpick_engine::osvdb::bundled_db().generated,
    };
    let here = std::env::current_dir()
        .ok()
        .and_then(|d| std::fs::canonicalize(d).ok())
        .map(|d| home::shown(&d))
        .unwrap_or_default();
    let screen = home::render(&home::Home {
        lang,
        version: lockpick_engine::VERSION,
        osv_date: lockpick_engine::osvdb::date(osv_generated),
        here,
        home_dir: env(if cfg!(windows) { "USERPROFILE" } else { "HOME" }),
        recent: &recent,
        now: lockpick_engine::osvdb::now(),
    });
    let mut out = anstream::stdout().lock();
    out.write_all(screen.as_bytes())?;
    let action = loop {
        out.write_all(home::prompt(lang).as_bytes())?;
        out.flush()?;
        let key = lockpick_tui::read_menu_key()?;
        writeln!(out)?;
        if let Some(a) = home::action(key, &recent) {
            break a;
        }
    };
    drop(out);
    let here = PathBuf::from(".");
    let command = match action {
        home::Action::Quit => return Ok(ExitCode::SUCCESS),
        home::Action::Help => {
            Cli::command().print_help()?;
            return Ok(ExitCode::SUCCESS);
        }
        home::Action::Scan(path) => Command::Scan {
            path,
            json: false,
            sarif: false,
            format: None,
            output: None,
            doc: document::DocArgs::default(),
            fail_on: Some(FailOn::None),
            min_severity: None,
            min_confidence: None,
            rules: Vec::new(),
            osv_db: Vec::new(),
            verbose: false,
            allow_empty: false,
            git_history: false,
            git_history_timeout: githistory::DEFAULT_TIMEOUT_SECS,
            incremental: false,
            watch: false,
            interactive: false,
            config: ConfigArgs::default(),
        },
        home::Action::Ui => Command::Ui {
            path: here,
            fail_on: Some(FailOn::None),
            rules: Vec::new(),
            osv_db: Vec::new(),
            config: ConfigArgs::default(),
        },
        home::Action::Watch => Command::Watch {
            path: here,
            min_severity: None,
            rules: Vec::new(),
            osv_db: Vec::new(),
            verbose: false,
            config: ConfigArgs::default(),
        },
        home::Action::Fix => Command::Fix {
            path: here,
            dry_run: false,
            yes: false,
            undo: false,
            patch: false,
            rules: Vec::new(),
            all: true,
            recover: false,
        },
    };
    run(command, flag, lang_out)
}

/// Whether styled text written to stdout reaches a terminal.
fn stdout_colors() -> bool {
    anstream::AutoStream::choice(&std::io::stdout()) != anstream::ColorChoice::Never
}

/// Language: --lang, then lockpick.toml, then the environment and system.
fn choose_lang(flag: Option<Lang>, cfg: &config::Loaded) -> Lang {
    flag.or(cfg.lang()).unwrap_or_else(|| locale::detect(None))
}

fn run(command: Command, flag: Option<Lang>, lang_out: &mut Lang) -> Result<ExitCode> {
    let rules = lockpick_engine::builtin_rules();
    *lang_out = locale::detect(flag);
    let lang = *lang_out;
    match command {
        Command::Scan {
            path,
            json,
            sarif,
            format,
            output,
            doc: doc_args,
            fail_on,
            min_severity,
            min_confidence,
            rules: only,
            osv_db,
            verbose,
            allow_empty,
            git_history,
            git_history_timeout,
            incremental,
            watch,
            interactive,
            config,
        } => {
            check_rules(rules, &only)?;
            folder::check(&path)?;
            if watch {
                return watch_folder(
                    watch::Settings {
                        path,
                        only,
                        osv_db,
                        min: min_severity,
                        verbose,
                        config_file: config.config,
                        no_config: config.no_config,
                        lang_flag: flag,
                    },
                    rules,
                    lang_out,
                );
            }
            let cfg = config.load(&path, rules)?;
            let lang = choose_lang(flag, &cfg);
            *lang_out = lang;
            let fail_on = fail_on
                .map(threshold)
                .or(cfg.fail_on())
                .unwrap_or(Some(Severity::High));
            let min_severity = min_severity.or(cfg.min_severity());
            let to_run = cfg.rules_to_run(&only, rules);
            let filtered = !to_run.is_empty();
            let mut opts = ScanOptions {
                only_rules: to_run,
                osv_paths: osv_db,
                advisory_db: db::for_scan(&env, lang),
                ..ScanOptions::new()
            };
            opts.load.supabase = cfg.config.project.supabase;
            let steps = progress::Steps::new(
                progress::Mode::pick(
                    std::io::stderr().is_terminal(),
                    json || sarif || format.is_some() || interactive,
                    progress::motion(&env),
                ),
                lang,
            );
            let control = lockpick_engine::ScanControl {
                cache_dir: if incremental { cache_dir(lang) } else { None },
                cancel: None,
            };
            let mut report =
                lockpick_engine::scan_with_control(rules, &path, &opts, &control, &|p| {
                    steps.observe(p)
                })?;
            steps.finish(&report);
            report.root = path.display().to_string();
            if git_history {
                let limits = githistory::Limits {
                    time: std::time::Duration::from_secs(git_history_timeout),
                    ..Default::default()
                };
                let h = githistory::scan_history(&path, rules, &report.findings, limits)
                    .map_err(|e| CliError::git_history_failed(format!("{e:#}")))?;
                if !(json || sarif || format.is_some()) {
                    let _ = writeln!(
                        anstream::stderr(),
                        "  {}",
                        render::t(
                            lang,
                            &format!(
                                "git history: {} commits, {} old file versions, {} secret(s) only there",
                                h.commits,
                                h.versions,
                                h.findings.len()
                            ),
                            &format!(
                                "histórico do git: {} commits, {} versões antigas de arquivos, {} segredo(s) só lá",
                                h.commits,
                                h.versions,
                                h.findings.len()
                            ),
                        )
                    );
                }
                report.findings.extend(h.findings);
                if h.shallow {
                    report.notices.push(lockpick_engine::Notice::new(
                        "shallow-history",
                        "This is a shallow clone: most of the git history is not here, so old secrets can be missed. In CI, check out with `fetch-depth: 0`.",
                        "Este é um clone raso: a maior parte do histórico do git não está aqui, então segredos antigos podem passar. No CI, faça o checkout com `fetch-depth: 0`.",
                    ));
                }
                if h.truncated {
                    report.notices.push(lockpick_engine::Notice::new(
                        "history-truncated",
                        format!("The git history is too large for one scan: only the {} most recent old file versions were read; older ones were not checked. Raise --git-history-timeout to read more.", h.versions),
                        format!("O histórico do git é grande demais para uma varredura: só as {} versões antigas de arquivos mais recentes foram lidas; as mais antigas não foram conferidas. Aumente --git-history-timeout para ler mais.", h.versions),
                    ));
                }
                // Also on stderr, where a CI log shows it whatever the format.
                for n in report
                    .notices
                    .iter()
                    .filter(|n| n.code == "shallow-history" || n.code == "history-truncated")
                {
                    let _ = writeln!(anstream::stderr(), "  ! {}", n.text(lang));
                }
            }
            cfg.apply(&mut report);
            if let Some(min) = min_confidence {
                report.findings.retain(|f| f.confidence >= min);
            }
            let doc = output::to_report(&report, rules, lang);
            let empty = doc.status == schema::Status::Empty;
            if interactive && !(empty && !allow_empty) {
                return ui(&path, report, &opts, &cfg, fail_on, lang);
            }
            if let Some(format) = format {
                let bytes = document::render(&doc, format, &doc_args, document::today())?;
                write_out(output.as_deref(), bytes)?;
            } else if json || sarif {
                let v = if json {
                    serde_json::to_value(&doc)?
                } else {
                    output::to_sarif(&report, rules, lang)
                };
                write_out(
                    output.as_deref(),
                    &(serde_json::to_string_pretty(&v)? + "\n"),
                )?;
            } else if !empty || allow_empty {
                let hist = (!filtered && !empty)
                    .then(|| history::History::open(&path, &env))
                    .flatten();
                let previous = hist.as_ref().and_then(|h| h.previous());
                let to_terminal = output.is_none();
                let links = if to_terminal {
                    term::links(stdout_colors(), &env)
                } else {
                    term::Links::Off
                };
                let root = std::fs::canonicalize(&path).ok();
                let shown = path.display().to_string();
                let view = render::ReportView {
                    lang,
                    shown_path: &shown,
                    root: root.as_deref(),
                    links: &links,
                    min: min_severity,
                    verbose,
                    previous: previous.as_ref(),
                    config: cfg.summary(lang),
                    heading: None,
                };
                let text = render::report(&doc, &view);
                match &output {
                    Some(p) => {
                        let plain = String::from_utf8(
                            anstream::adapter::strip_bytes(text.as_bytes()).into_vec(),
                        )?;
                        write_out(Some(p), &plain)?;
                    }
                    None => {
                        let mut out = anstream::stdout().lock();
                        out.write_all(text.as_bytes())?;
                        out.flush()?;
                    }
                }
                if let Some(h) = &hist {
                    h.record(&report.scorecard());
                    home::record(&path, &doc, &env);
                }
            }
            if empty && !allow_empty {
                // C13: exit 2, pointing at the app this folder belongs to, if any.
                let app = folder::project_above(&path);
                return Err(CliError::nothing_to_scan(&path, app.as_deref()).into());
            }
            let failed = fail_on
                .zip(report.max_severity())
                .is_some_and(|(t, max)| max >= t);
            Ok(if failed {
                ExitCode::from(1)
            } else {
                ExitCode::SUCCESS
            })
        }
        Command::Watch {
            path,
            min_severity,
            rules: only,
            osv_db,
            verbose,
            config,
        } => {
            check_rules(rules, &only)?;
            folder::check(&path)?;
            watch_folder(
                watch::Settings {
                    path,
                    only,
                    osv_db,
                    min: min_severity,
                    verbose,
                    config_file: config.config,
                    no_config: config.no_config,
                    lang_flag: flag,
                },
                rules,
                lang_out,
            )
        }
        Command::Ui {
            path,
            fail_on,
            rules: only,
            osv_db,
            config,
        } => run(
            Command::Scan {
                path,
                json: false,
                sarif: false,
                format: None,
                output: None,
                doc: document::DocArgs::default(),
                fail_on,
                min_severity: None,
                min_confidence: None,
                rules: only,
                osv_db,
                verbose: false,
                allow_empty: false,
                git_history: false,
                git_history_timeout: githistory::DEFAULT_TIMEOUT_SECS,
                incremental: false,
                watch: false,
                interactive: true,
                config,
            },
            flag,
            lang_out,
        ),
        Command::Ci {
            path,
            staged,
            baseline,
            diff,
            write_baseline,
            sarif,
            json,
            comment,
            fail_on,
            osv_db,
            config,
        } => {
            folder::check(&path)?;
            let cfg = config.load(&path, rules)?;
            let lang = choose_lang(flag, &cfg);
            *lang_out = lang;
            let fail_on = fail_on
                .map(threshold)
                .or(cfg.fail_on())
                .unwrap_or(Some(Severity::High));
            if staged {
                return ci::run_staged(&path, &cfg, rules, fail_on, lang);
            }
            ci::run(
                &ci::Options {
                    path,
                    baseline: baseline.or_else(|| cfg.config.ci.baseline.clone()),
                    diff,
                    write_baseline,
                    sarif,
                    json,
                    comment,
                    fail_on,
                    osv_db,
                },
                &cfg,
                rules,
                lang,
                &env,
            )
        }
        Command::Init {
            path,
            workflow,
            ignore,
            hook,
            yes,
        } => {
            folder::check(&path)?;
            let asked = init::Asked {
                workflow: workflow || yes,
                ignore: ignore || yes,
                hook,
            };
            init::run(&path, asked, yes, flag, lang)?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Hook { action } => match action {
            HookAction::Install { path } => {
                folder::check(&path)?;
                let done = lockpick_mcp::hook::install(&path)?;
                let mut out = anstream::stdout().lock();
                out.write_all(render::hook_installed(&done, lang).as_bytes())?;
                out.flush()?;
                Ok(ExitCode::SUCCESS)
            }
            HookAction::Uninstall { path } => {
                folder::check(&path)?;
                let done = lockpick_mcp::hook::uninstall(&path)?;
                let mut out = anstream::stdout().lock();
                out.write_all(render::hook_removed(&done, lang).as_bytes())?;
                out.flush()?;
                Ok(ExitCode::SUCCESS)
            }
            HookAction::Run {
                path,
                fail_on,
                config,
            } => {
                folder::check(&path)?;
                let cfg = config.load(&path, rules)?;
                let lang = choose_lang(flag, &cfg);
                *lang_out = lang;
                let fail_on = fail_on
                    .map(threshold)
                    .or(cfg.fail_on())
                    .unwrap_or(Some(Severity::High));
                ci::run_staged(&path, &cfg, rules, fail_on, lang)
            }
        },
        Command::Show {
            file,
            min_severity,
            verbose,
        } => {
            let doc = read_report(&file)?;
            // The report's own language, unless --lang asks otherwise.
            let words = doc.lang.parse().unwrap_or(lang);
            let links = term::Links::Off;
            let view = render::ReportView {
                lang: words,
                shown_path: &doc.root,
                root: None,
                links: &links,
                min: min_severity,
                verbose,
                previous: None,
                config: None,
                heading: None,
            };
            let mut out = anstream::stdout().lock();
            out.write_all(render::report(&doc, &view).as_bytes())?;
            out.flush()?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Report {
            file,
            format,
            output,
            doc: doc_args,
        } => {
            let doc = read_report(&file)?;
            let bytes = document::render(&doc, format, &doc_args, document::modified(&file))?;
            write_out(output.as_deref(), bytes)?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Fix {
            path,
            dry_run,
            yes,
            undo,
            patch,
            rules: only,
            all,
            recover,
        } => {
            folder::check(&path)?;
            if recover {
                return recover_fix(&path, yes, lang);
            }
            warn_legacy_journals(&path, lang);
            if all {
                check_rules(rules, &only)?;
                return fix_all(&path, &only, dry_run, yes, patch, lang);
            }
            if undo {
                let mut out = anstream::stdout().lock();
                out.write_all(render::undone(fix::undo(&path)?, lang).as_bytes())?;
                return Ok(ExitCode::SUCCESS);
            }
            check_rules(rules, &only)?;
            let opts = ScanOptions::new();
            let before = scan(&path, &opts)?;
            let plan = fix::plan(&path, &before, &only).context("planning the fix")?;
            let one_by_one =
                !dry_run && !yes && (patch || std::io::stdin().is_terminal()) && !plan.is_empty();
            if one_by_one {
                return fix_one_by_one(&path, &before, &plan, &opts, rules, lang);
            }
            let verification = if plan.is_empty() {
                None
            } else {
                Some(fix::verify(&path, &before, &plan, &opts).context("verifying the fix")?)
            };
            let mut out = anstream::stdout().lock();
            out.write_all(
                render::fix_plan(
                    &plan,
                    verification.as_ref(),
                    &before,
                    rules,
                    lang,
                    dry_run,
                    &path,
                )
                .as_bytes(),
            )?;
            out.flush()?;
            if dry_run || plan.is_empty() {
                return Ok(ExitCode::SUCCESS);
            }
            // Check the paths before asking, so the user is never asked to
            // approve a write that would be refused.
            plan.check(&path).context("checking the fix")?;
            if !yes {
                return Err(CliError::fix_needs_confirmation().into());
            }
            write_fix(&path, &before, &plan, &opts, lang)
        }
        Command::Doctor { path } => {
            let mut config_attention = false;
            let config = match config::load(&path, None, rules) {
                Ok(l) if l.path.is_none() => None,
                Ok(l) => {
                    config_attention = l.exceptions_need_attention();
                    Some(Ok(l.summary(lang).unwrap_or_default()))
                }
                Err(e) => Some(Err(errors::classify(&e)
                    .detail
                    .unwrap_or_else(|| format!("{e:#}")))),
            };
            let facts = doctor::Facts {
                exe: std::env::current_exe().ok(),
                script_dir: install::script_dir(&env),
                copies: install::on_path(std::env::var_os("PATH").as_deref()),
                folder: &path,
                config,
                config_attention,
                colors: stdout_colors(),
                links: term::links(stdout_colors(), &env) != term::Links::Off,
                long_paths: doctor::long_paths(),
                state_dir: history::state_dir(&env),
                advisories: doctor::Advisories {
                    builtin: {
                        let b = lockpick_engine::osvdb::bundled_db();
                        (b.generated, b.len())
                    },
                    installed: match db::installed(
                        db::dir(&env).as_deref(),
                        lockpick_engine::osvdb::DB_PUBLIC_KEY,
                    ) {
                        db::Installed::None => None,
                        db::Installed::Ok(s) => Some(Ok((s.generated, s.advisories.len()))),
                        db::Installed::Bad(e) => Some(Err(e)),
                    },
                    now: lockpick_engine::osvdb::now(),
                },
            };
            let checks = doctor::checks(&facts, rules, lang);
            let mut out = anstream::stdout().lock();
            out.write_all(doctor::render(&checks, lang).as_bytes())?;
            out.flush()?;
            let broken = checks.iter().any(|c| c.status == doctor::Status::Fail);
            Ok(if broken {
                ExitCode::from(1)
            } else {
                ExitCode::SUCCESS
            })
        }
        Command::Update { check, version } => {
            let exe = std::env::current_exe().context("finding this executable")?;
            update::clean_aside(&exe);
            let method = install::method(&exe, install::script_dir(&env).as_deref());
            let say = |text: String| -> Result<()> {
                let mut out = anstream::stdout().lock();
                writeln!(out, "  {}", render::clean(&text))?;
                Ok(())
            };
            if let Err(cmd) = update::plan(method) {
                say(render::t(
                    lang,
                    &format!(
                        "This lockpick was installed with {}. Update it with:\n    {cmd}",
                        method.name()
                    ),
                    &format!(
                        "Este lockpick foi instalado com {}. Atualize com:\n    {cmd}",
                        method.name()
                    ),
                ))?;
                return Ok(ExitCode::SUCCESS);
            }
            let fetched = update::fetch(update::PUBLIC_KEY, version.as_deref())
                .map_err(|e| CliError::update_failed(format!("{e:#}")))?;
            let Some(release) = fetched else {
                say(render::t(
                    lang,
                    &format!(
                        "lockpick {} is the latest release.",
                        lockpick_engine::VERSION
                    ),
                    &format!(
                        "lockpick {} é a versão mais recente.",
                        lockpick_engine::VERSION
                    ),
                ))?;
                return Ok(ExitCode::SUCCESS);
            };
            if check {
                say(render::t(
                    lang,
                    &format!(
                        "lockpick {} is out (this is {}). Install: lockpick update",
                        release.version,
                        lockpick_engine::VERSION
                    ),
                    &format!(
                        "Saiu o lockpick {} (este é {}). Instale: lockpick update",
                        release.version,
                        lockpick_engine::VERSION
                    ),
                ))?;
                return Ok(ExitCode::SUCCESS);
            }
            update::swap(&release.exe, &exe)
                .map_err(|e| CliError::update_failed(format!("{e:#}")))?;
            say(render::t(
                lang,
                &format!(
                    "Updated {} → {} (signature and checksum verified).",
                    lockpick_engine::VERSION,
                    release.version
                ),
                &format!(
                    "Atualizado {} → {} (assinatura e checksum conferidos).",
                    lockpick_engine::VERSION,
                    release.version
                ),
            ))?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Db { action } => run_db(action, lang),
        Command::Undo { path } => {
            folder::check(&path)?;
            let mut out = anstream::stdout().lock();
            out.write_all(render::undone(fix::undo(&path)?, lang).as_bytes())?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Rules { json } => {
            if json {
                let v: Vec<serde_json::Value> = rules
                    .rules
                    .iter()
                    .map(|r| {
                        serde_json::json!({
                            "id": r.rule.id,
                            "name": r.rule.name,
                            "severity": r.rule.severity,
                            "category": r.rule.category,
                            "title": r.rule.title.get(lang),
                            "autofix": r.rule.autofix,
                        })
                    })
                    .collect();
                write_out(None, &(serde_json::to_string_pretty(&v)? + "\n"))?;
            } else {
                let mut out = anstream::stdout().lock();
                out.write_all(render::rules(rules, lang).as_bytes())?;
            }
            Ok(ExitCode::SUCCESS)
        }
        Command::News => {
            let mut out = anstream::stdout().lock();
            out.write_all(news::render(lang).as_bytes())?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Explain { id } => {
            let Some(r) = rules.get(&id) else {
                return Err(CliError::unknown_rule(
                    &id,
                    rules.rules.iter().map(|r| r.rule.id.as_str()),
                )
                .into());
            };
            let mut out = anstream::stdout().lock();
            out.write_all(render::explain(r, lang).as_bytes())?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Ask { id, question } => {
            let Some(r) = rules.get(&id) else {
                return Err(CliError::unknown_rule(
                    &id,
                    rules.rules.iter().map(|r| r.rule.id.as_str()),
                )
                .into());
            };
            let mut out = anstream::stdout().lock();
            out.write_all(ask::reply(r, &question.join(" "), lang).as_bytes())?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Completions { shell } => {
            use clap::CommandFactory;
            let mut cmd = Cli::command();
            clap_complete::generate(shell, &mut cmd, "lockpick", &mut std::io::stdout());
            Ok(ExitCode::SUCCESS)
        }
        Command::Cache { action } => {
            let Some(dir) = lockpick_engine::cache::default_dir() else {
                let _ = writeln!(
                    anstream::stderr(),
                    "{}",
                    render::t(
                        lang,
                        "no cache folder on this system",
                        "não há pasta de cache neste sistema"
                    )
                );
                return Ok(ExitCode::from(2));
            };
            match action {
                CacheAction::Path => println!("{}", dir.display()),
                CacheAction::Clear => {
                    let n = lockpick_engine::cache::clear(&dir)?;
                    println!(
                        "{}",
                        render::t(
                            lang,
                            &format!("removed {n} file(s) from {}", dir.display()),
                            &format!("{n} arquivo(s) removido(s) de {}", dir.display()),
                        )
                    );
                }
            }
            Ok(ExitCode::SUCCESS)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cache_folder_with_other_files_is_not_refused_in_silence() {
        // QA: LOCKPICK_CACHE_DIR at a folder of other files ran without a
        // cache and said nothing.
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(cache_warning(tmp.path(), Lang::En), None);
        std::fs::write(tmp.path().join("notes.txt"), "mine").unwrap();
        let en = cache_warning(tmp.path(), Lang::En).unwrap();
        assert!(
            en.contains("without a cache") && en.contains("LOCKPICK_CACHE_DIR"),
            "{en}"
        );
        let pt = cache_warning(tmp.path(), Lang::Pt).unwrap();
        assert!(pt.contains("sem cache"), "{pt}");
        assert!(tmp.path().join("notes.txt").exists());
    }
}
