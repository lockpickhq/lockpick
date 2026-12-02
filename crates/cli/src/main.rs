// SPDX-License-Identifier: AGPL-3.0-only
//! `lockpick`: we pick your app's locks before attackers do.

mod document;
mod errors;
mod folder;
mod history;
mod locale;
mod render;
mod term;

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
    #[command(subcommand)]
    command: Command,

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

#[derive(Subcommand)]
enum Command {
    /// Scan a project folder and print the report.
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
        /// Exit with code 1 when a finding of this severity or worse exists.
        #[arg(long, value_enum, default_value = "high")]
        fail_on: FailOn,
        /// Hide problems below this severity in the terminal report.
        #[arg(long, value_name = "SEVERITY")]
        min_severity: Option<Severity>,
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
    /// Turn a saved report (`lockpick scan --json`) into HTML, Markdown or PDF.
    Report {
        /// The report file (lockpick.report.v1 JSON).
        file: PathBuf,
        /// Document format.
        #[arg(long, value_enum, default_value = "html")]
        format: document::Format,
        /// Where to write it (stdout for html and md when left out).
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
        /// Put back the files changed by the last `lockpick fix`.
        #[arg(long, conflicts_with_all = ["rules", "yes"])]
        undo: bool,
        /// Only fix these rules (repeatable).
        #[arg(long = "rule", value_name = "ID")]
        rules: Vec<String>,
    },
    /// List the rules.
    Rules {
        /// Print as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Explain a rule in plain language.
    Explain {
        /// Rule id, e.g. LP-SUPA-001.
        id: String,
    },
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

fn env(key: &str) -> Option<String> {
    std::env::var(key).ok().filter(|v| !v.is_empty())
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    if cli.no_color || std::env::var_os("NO_COLOR").is_some() {
        anstream::ColorChoice::Never.write_global();
    }
    let lang = match cli.lang.as_deref().map(str::parse::<Lang>) {
        Some(Ok(l)) => l,
        Some(Err(_)) => {
            let e = CliError::unknown_language(cli.lang.as_deref().unwrap_or(""));
            return fail(&e, locale::detect(None));
        }
        None => locale::detect(None),
    };
    match run(cli.command, lang) {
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

/// Asks on the terminal before writing; anything but yes means no.
fn confirm(plan: &fix::FixPlan, lang: Lang) -> Result<bool> {
    let mut err = anstream::stderr().lock();
    err.write_all(render::confirm_prompt(plan, lang).as_bytes())?;
    err.flush()?;
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer)?;
    Ok(matches!(
        answer.trim().to_lowercase().as_str(),
        "y" | "yes" | "s" | "sim"
    ))
}

/// Whether styled text written to stdout reaches a terminal.
fn stdout_colors() -> bool {
    anstream::AutoStream::choice(&std::io::stdout()) != anstream::ColorChoice::Never
}

fn run(command: Command, lang: Lang) -> Result<ExitCode> {
    let rules = lockpick_engine::builtin_rules();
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
            rules: only,
            osv_db,
            verbose,
            allow_empty,
        } => {
            check_rules(rules, &only)?;
            folder::check(&path)?;
            let filtered = !only.is_empty();
            let opts = ScanOptions {
                only_rules: only,
                osv_paths: osv_db,
                ..ScanOptions::new()
            };
            let mut report = scan(&path, &opts)?;
            report.root = path.display().to_string();
            let doc = output::to_report(&report, rules, lang);
            let empty = doc.status == schema::Status::Empty;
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
                }
            }
            if empty && !allow_empty {
                // C13: exit 2, pointing at the app this folder belongs to, if any.
                let app = folder::project_above(&path);
                return Err(CliError::nothing_to_scan(&path, app.as_deref()).into());
            }
            let failed = threshold(fail_on)
                .zip(report.max_severity())
                .is_some_and(|(t, max)| max >= t);
            Ok(if failed {
                ExitCode::from(1)
            } else {
                ExitCode::SUCCESS
            })
        }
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
            rules: only,
        } => {
            folder::check(&path)?;
            if undo {
                let mut out = anstream::stdout().lock();
                out.write_all(render::undone(fix::undo(&path)?, lang).as_bytes())?;
                return Ok(ExitCode::SUCCESS);
            }
            check_rules(rules, &only)?;
            let opts = ScanOptions::new();
            let before = scan(&path, &opts)?;
            let plan = fix::plan(&path, &before, &only).context("planning the fix")?;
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
                if !std::io::stdin().is_terminal() {
                    return Err(CliError::fix_needs_confirmation().into());
                }
                if !confirm(&plan, lang)? {
                    out.write_all(render::not_written(lang).as_bytes())?;
                    out.flush()?;
                    return Ok(ExitCode::SUCCESS);
                }
            }
            let backup = plan.apply_with_backup(&path).context("applying the fix")?;
            let after = scan(&path, &opts)?;
            out.write_all(render::applied(&plan, &before, &after, &backup, lang).as_bytes())?;
            out.flush()?;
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
    }
}
