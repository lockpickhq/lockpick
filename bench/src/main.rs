// SPDX-License-Identifier: AGPL-3.0-only
//! ```text
//! lockpick-bench [--cases DIR]... [--real DIR --sources DIR]
//!                [--out results.json] [--private-out triage.json]
//!                [--baseline baseline.json] [--write-baseline]
//! ```
//!
//! With no `--cases`, runs `bench/synthetic`. With `--baseline`, exits 1 when
//! a rule's precision or recall dropped more than 2 points.

use anyhow::{bail, Context, Result};
use lockpick_bench::{discover, markdown, regressions, run, Results};
use std::io::Write;
use std::path::{Path, PathBuf};

const USAGE: &str = "lockpick-bench [--cases DIR]... [--real DIR --sources DIR]
               [--out results.json] [--private-out triage.json]
               [--baseline baseline.json] [--write-baseline]";

struct Args {
    cases: Vec<PathBuf>,
    real: Vec<PathBuf>,
    sources: Option<PathBuf>,
    out: Option<PathBuf>,
    private_out: Option<PathBuf>,
    baseline: Option<PathBuf>,
    write_baseline: bool,
}

fn args() -> Result<Args> {
    let mut a = Args {
        cases: Vec::new(),
        real: Vec::new(),
        sources: None,
        out: None,
        private_out: None,
        baseline: None,
        write_baseline: false,
    };
    let mut it = std::env::args_os().skip(1);
    while let Some(flag) = it.next() {
        let flag = flag.to_string_lossy().into_owned();
        let mut value = || {
            it.next()
                .map(PathBuf::from)
                .with_context(|| format!("{flag} needs a value"))
        };
        match flag.as_str() {
            "--cases" => a.cases.push(value()?),
            "--real" => a.real.push(value()?),
            "--sources" => a.sources = Some(value()?),
            "--out" => a.out = Some(value()?),
            "--private-out" => a.private_out = Some(value()?),
            "--baseline" => a.baseline = Some(value()?),
            "--write-baseline" => a.write_baseline = true,
            "-h" | "--help" => {
                println!("{USAGE}");
                std::process::exit(0);
            }
            other => bail!("unknown argument {other}"),
        }
    }
    if a.cases.is_empty() && a.real.is_empty() {
        a.cases
            .push(Path::new(env!("CARGO_MANIFEST_DIR")).join("synthetic"));
    }
    if a.write_baseline && a.baseline.is_none() {
        bail!("--write-baseline needs --baseline <file>");
    }
    Ok(a)
}

fn main() -> Result<()> {
    let a = args()?;
    let mut cases = Vec::new();
    for d in &a.cases {
        cases.extend(discover("synthetic", d, None)?);
    }
    for d in &a.real {
        cases.extend(discover("real", d, a.sources.as_deref())?);
    }
    let (results, private) = run(&cases)?;

    let old: Option<Results> = match &a.baseline {
        Some(p) if !a.write_baseline => Some(
            serde_json::from_str(
                &std::fs::read_to_string(p).with_context(|| format!("reading {}", p.display()))?,
            )
            .with_context(|| format!("parsing {}", p.display()))?,
        ),
        _ => None,
    };
    let table = markdown(&results, old.as_ref());
    println!("{table}");
    if let Some(summary) = std::env::var_os("GITHUB_STEP_SUMMARY") {
        let mut f = std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(summary)?;
        writeln!(f, "{table}")?;
    }

    let json = serde_json::to_string_pretty(&results)? + "\n";
    if let Some(out) = &a.out {
        std::fs::write(out, &json)?;
    }
    if let Some(out) = &a.private_out {
        // Names and per-file detail of real repositories: never commit or
        // upload this file anywhere public.
        let detail: Vec<_> = private
            .iter()
            .map(|(id, r)| {
                serde_json::json!({
                    "id": id,
                    "unlabeled": r.unlabeled,
                    "missed": r.missed,
                    "gaps": r.gaps,
                })
            })
            .collect();
        std::fs::write(out, serde_json::to_string_pretty(&detail)? + "\n")?;
    }
    if a.write_baseline {
        let p = a.baseline.as_ref().expect("checked");
        std::fs::write(p, &json)?;
        eprintln!("baseline written to {}", p.display());
        return Ok(());
    }
    if let Some(old) = &old {
        let regs = regressions(old, &results);
        if !regs.is_empty() {
            for r in &regs {
                eprintln!(
                    "regression: {} {} fell from {:.1} to {}",
                    r.rule,
                    r.metric,
                    r.before,
                    r.after.map_or("unmeasurable".into(), |v| format!("{v:.1}"))
                );
            }
            std::process::exit(1);
        }
        eprintln!("no rule dropped more than 2 points against the baseline");
    }
    Ok(())
}
