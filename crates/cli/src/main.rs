// SPDX-License-Identifier: AGPL-3.0-only
//! `lockpick`: we pick your app's locks before attackers do.

mod render;

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand, ValueEnum};
use lockpick_engine::{fix, output, scan, Lang, ScanOptions, Severity};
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
                  Everything runs locally: no code, findings or telemetry leave your machine."
)]
struct Cli {
    #[command(subcommand)]
    command: Command,

    /// Language of the report.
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
        /// Print the report as JSON.
        #[arg(long, conflicts_with = "sarif")]
        json: bool,
        /// Print the report as SARIF 2.1.0 (GitHub code scanning).
        #[arg(long)]
        sarif: bool,
        /// Write the JSON/SARIF/text report to a file instead of stdout.
        #[arg(short, long, value_name = "FILE")]
        output: Option<PathBuf>,
        /// Exit with code 1 when a finding of this severity or worse exists.
        #[arg(long, value_enum, default_value = "high")]
        fail_on: FailOn,
        /// Hide findings below this severity in the terminal report.
        #[arg(long, value_name = "SEVERITY")]
        min_severity: Option<Severity>,
        /// Only run these rules (repeatable).
        #[arg(long = "rule", value_name = "ID")]
        rules: Vec<String>,
        /// Extra OSV advisories (folder of OSV JSON files, e.g. an export from osv.dev).
        #[arg(long, value_name = "DIR")]
        osv_db: Vec<PathBuf>,
        /// Show the plain-language explanation of every rule.
        #[arg(short, long)]
        verbose: bool,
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

fn detect_lang(flag: Option<&str>) -> Result<Lang> {
    if let Some(l) = flag {
        return l.parse().map_err(anyhow::Error::msg);
    }
    for var in ["LOCKPICK_LANG", "LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(v) = std::env::var(var) {
            if let Ok(l) = v.parse::<Lang>() {
                return Ok(l);
            }
        }
    }
    Ok(Lang::En)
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

fn main() -> ExitCode {
    let cli = Cli::parse();
    if cli.no_color || std::env::var_os("NO_COLOR").is_some() {
        anstream::ColorChoice::Never.write_global();
    }
    match run(cli) {
        Ok(code) => code,
        Err(e) => {
            // `lockpick scan | head` closes the pipe early: not an error.
            if e.downcast_ref::<std::io::Error>()
                .is_some_and(|io| io.kind() == std::io::ErrorKind::BrokenPipe)
            {
                return ExitCode::SUCCESS;
            }
            let msg = format!("{e:#}");
            let _ = writeln!(anstream::stderr(), "lockpick: {}", render::clean(&msg));
            ExitCode::from(2)
        }
    }
}

fn write_out(output: Option<&Path>, text: &str) -> Result<()> {
    match output {
        Some(p) => std::fs::write(p, text).with_context(|| format!("writing {}", p.display())),
        None => {
            let mut out = std::io::stdout().lock();
            out.write_all(text.as_bytes())?;
            out.flush()?;
            Ok(())
        }
    }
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

fn run(cli: Cli) -> Result<ExitCode> {
    let lang = detect_lang(cli.lang.as_deref())?;
    let rules = lockpick_engine::builtin_rules();
    match cli.command {
        Command::Scan {
            path,
            json,
            sarif,
            output,
            fail_on,
            min_severity,
            rules: only,
            osv_db,
            verbose,
        } => {
            for id in &only {
                if rules.get(id).is_none() {
                    bail!("unknown rule {id:?} (see `lockpick rules`)");
                }
            }
            let opts = ScanOptions {
                only_rules: only,
                osv_paths: osv_db,
                ..ScanOptions::new()
            };
            let mut report = scan(&path, &opts)?;
            report.root = path.display().to_string();
            if json || sarif {
                let v = if json {
                    output::to_json(&report, rules, lang)
                } else {
                    output::to_sarif(&report, rules, lang)
                };
                write_out(
                    output.as_deref(),
                    &(serde_json::to_string_pretty(&v)? + "\n"),
                )?;
            } else {
                let text = render::report(&report, rules, lang, &path, min_severity, verbose);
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
        Command::Fix {
            path,
            dry_run,
            yes,
            undo,
            rules: only,
        } => {
            if undo {
                let mut out = anstream::stdout().lock();
                out.write_all(render::undone(fix::undo(&path)?, lang).as_bytes())?;
                return Ok(ExitCode::SUCCESS);
            }
            for id in &only {
                if rules.get(id).is_none() {
                    bail!("unknown rule {id:?} (see `lockpick rules`)");
                }
            }
            let opts = ScanOptions::new();
            let before = scan(&path, &opts)?;
            let plan = fix::plan(&path, &before, &only)?;
            let verification = if plan.is_empty() {
                None
            } else {
                Some(fix::verify(&path, &before, &plan, &opts)?)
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
            plan.check(&path)?;
            if !yes {
                if !std::io::stdin().is_terminal() {
                    bail!("not writing without confirmation: run it in a terminal, or pass --yes (review first with --dry-run)");
                }
                if !confirm(&plan, lang)? {
                    out.write_all(render::not_written(lang).as_bytes())?;
                    out.flush()?;
                    return Ok(ExitCode::SUCCESS);
                }
            }
            let backup = plan.apply_with_backup(&path)?;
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
                bail!("unknown rule {id:?} (see `lockpick rules`)");
            };
            let mut out = anstream::stdout().lock();
            out.write_all(render::explain(r, lang).as_bytes())?;
            Ok(ExitCode::SUCCESS)
        }
    }
}
