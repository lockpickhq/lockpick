// SPDX-License-Identifier: AGPL-3.0-only
//! End-to-end tests of the `lockpick` binary.

use std::path::PathBuf;
use std::process::{Command, Output};

fn examples() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

fn lockpick(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_lockpick"))
        .args(args)
        .env("NO_COLOR", "1")
        .env("LOCKPICK_NO_HISTORY", "1")
        // English unless --lang says otherwise (Windows would follow the system).
        .env("LOCKPICK_LANG", "en")
        .output()
        .expect("run lockpick")
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn exit_codes_for_ci() {
    let vuln = examples().join("next-supabase-vulnerable");
    let safe = examples().join("next-supabase-safe");
    assert_eq!(
        lockpick(&["scan", vuln.to_str().unwrap()]).status.code(),
        Some(1)
    );
    assert_eq!(
        lockpick(&["scan", safe.to_str().unwrap()]).status.code(),
        Some(0)
    );
    assert_eq!(
        lockpick(&["scan", vuln.to_str().unwrap(), "--fail-on", "none"])
            .status
            .code(),
        Some(0)
    );
    assert_eq!(lockpick(&["scan", "does/not/exist"]).status.code(), Some(2));
}

#[test]
fn terminal_report_in_both_languages() {
    let vuln = examples().join("vite-firebase-vulnerable");
    let en = stdout(&lockpick(&["scan", vuln.to_str().unwrap(), "--lang", "en"]));
    assert!(en.contains("■ CRITICAL"), "{en}");
    assert!(en.contains("firestore.rules:5"));
    assert!(en.contains("nothing leaves this machine"));
    assert!(en.contains("lockpick fix"));
    assert!(!en.contains('\u{1b}'), "NO_COLOR must strip colors");

    let pt = stdout(&lockpick(&["scan", vuln.to_str().unwrap(), "--lang", "pt"]));
    assert!(pt.contains("■ CRÍTICA"), "{pt}");
    assert!(pt.contains("nada sai desta máquina"));
}

#[test]
fn json_and_sarif() {
    let vuln = examples().join("next-supabase-vulnerable");
    let json: serde_json::Value =
        serde_json::from_slice(&lockpick(&["scan", vuln.to_str().unwrap(), "--json"]).stdout)
            .unwrap();
    assert!(json["summary"]["by_severity"]["critical"].as_u64().unwrap() > 0);
    let f = &json["findings"][0];
    for key in [
        "rule_id",
        "severity",
        "file",
        "line",
        "snippet",
        "fix",
        "fingerprint",
    ] {
        assert!(!f[key].is_null(), "missing {key}");
    }

    let sarif: serde_json::Value =
        serde_json::from_slice(&lockpick(&["scan", vuln.to_str().unwrap(), "--sarif"]).stdout)
            .unwrap();
    assert_eq!(sarif["version"], "2.1.0");
    let run = &sarif["runs"][0];
    assert_eq!(run["tool"]["driver"]["name"], "Lockpick");
    let result = &run["results"][0];
    let idx = result["ruleIndex"].as_u64().unwrap() as usize;
    assert_eq!(run["tool"]["driver"]["rules"][idx]["id"], result["ruleId"]);
    assert!(
        result["locations"][0]["physicalLocation"]["region"]["startLine"]
            .as_u64()
            .unwrap()
            >= 1
    );
}

#[test]
fn fix_dry_run_writes_nothing() {
    let vuln = examples().join("next-supabase-vulnerable");
    let route = vuln.join("app/api/webhooks/stripe/route.ts");
    let before = std::fs::read_to_string(&route).unwrap();
    let out = stdout(&lockpick(&["fix", vuln.to_str().unwrap(), "--dry-run"]));
    assert!(out.contains("constructEvent"), "{out}");
    assert!(out.contains("Fixed and verified."), "{out}");
    assert_eq!(std::fs::read_to_string(&route).unwrap(), before);
    let migrations = std::fs::read_dir(vuln.join("supabase/migrations"))
        .unwrap()
        .count();
    assert_eq!(migrations, 1, "dry run must not create files");
}

#[test]
fn rules_and_explain() {
    let out = stdout(&lockpick(&["rules"]));
    assert!(out.contains("LP-SUPA-001"));
    let out = stdout(&lockpick(&["explain", "lp-supa-001", "--lang", "pt"]));
    assert!(out.contains("Row Level Security"), "{out}");
    assert_eq!(lockpick(&["explain", "LP-NOPE-999"]).status.code(), Some(2));
}

const OPEN_TABLE: &str = "create table public.orders (\n  id bigint primary key,\n  user_id uuid not null references auth.users\n);\n";

fn rls_project(dir: &std::path::Path) -> PathBuf {
    let mig = dir.join("supabase/migrations");
    std::fs::create_dir_all(&mig).unwrap();
    std::fs::write(mig.join("20240101000000_init.sql"), OPEN_TABLE).unwrap();
    mig
}

/// M3: `lockpick fix` never writes without a confirmation, keeps a backup,
/// and `--undo` puts the files back.
#[test]
fn fix_asks_first_backs_up_and_undoes() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let mig = rls_project(dir);
    let p = dir.to_str().unwrap();
    let count = || std::fs::read_dir(&mig).unwrap().count();

    // No terminal (stdin is closed here) and no --yes: refuse, write nothing.
    let o = lockpick(&["fix", p]);
    assert_eq!(o.status.code(), Some(2), "{}", stdout(&o));
    assert!(stderr(&o).contains("--yes"), "{}", stderr(&o));
    assert!(stderr(&o).contains("LP-E008"), "{}", stderr(&o));
    assert_eq!(count(), 1);
    assert!(!dir.join(".lockpick").exists());

    let o = lockpick(&["fix", p, "--yes"]);
    assert_eq!(o.status.code(), Some(0), "{}", stdout(&o));
    assert!(stdout(&o).contains("lockpick undo"), "{}", stdout(&o));
    assert_eq!(count(), 2);
    assert_eq!(
        std::fs::read_dir(dir.join(".lockpick/backups"))
            .unwrap()
            .count(),
        1
    );

    let o = lockpick(&["fix", p, "--undo"]);
    assert_eq!(o.status.code(), Some(0), "{}", stdout(&o));
    assert_eq!(count(), 1);
    let o = lockpick(&["fix", p, "--undo"]);
    assert!(
        stdout(&o).contains("No `lockpick fix` to undo"),
        "{}",
        stdout(&o)
    );
}

/// M2: escape sequences inside scanned files never reach the terminal.
#[test]
fn terminal_output_neutralises_escape_sequences() {
    let tmp = tempfile::tempdir().unwrap();
    let mig = tmp.path().join("supabase/migrations");
    std::fs::create_dir_all(&mig).unwrap();
    // OSC 52 (write the clipboard), a cursor-up + erase-line, and a bidi override.
    let hostile = "create table public.orders ( -- \u{1b}]52;c;ZXZpbA==\u{7}\u{1b}[1A\u{1b}[2K\u{202e}\n  id bigint primary key,\n  user_id uuid\n);\n";
    std::fs::write(mig.join("20240101000000_init.sql"), hostile).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_lockpick"))
        .args(["scan", tmp.path().to_str().unwrap()])
        .env_remove("NO_COLOR")
        .env("CLICOLOR_FORCE", "1")
        .env("LOCKPICK_NO_HISTORY", "1")
        .env_remove("LOCKPICK_LANG")
        .output()
        .unwrap();
    let out = stdout(&o);
    assert!(out.contains("LP-SUPA-001"), "{out}");
    assert!(
        out.contains('\u{1b}'),
        "colors are on, so the test means something"
    );
    for bad in ["\u{1b}]52", "\u{7}", "\u{1b}[1A", "\u{1b}[2K", "\u{202e}"] {
        assert!(!out.contains(bad), "{bad:?} reached the terminal");
    }
    assert!(out.contains("\u{fffd}]52;c;"), "{out}");
}

/// CL1: outside a terminal, `lockpick` alone does not wait for a key: it
/// prints the usage and exits 2, as before the start screen.
#[test]
fn no_command_outside_a_terminal_prints_the_usage() {
    let o = lockpick(&[]);
    assert_eq!(o.status.code(), Some(2), "{}", stderr(&o));
    assert!(stdout(&o).is_empty());
    let err = stderr(&o);
    assert!(err.contains("Usage"), "{err}");
    assert!(err.contains("start screen"), "{err}");
}

#[test]
fn ask_answers_from_the_rule_offline() {
    let o = lockpick(&["ask", "LP-SUPA-001", "how", "do", "I", "fix", "it"]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let out = stdout(&o);
    assert!(out.contains("How do I fix it?"), "{out}");
    assert!(out.contains("lockpick fix --rule LP-SUPA-001"), "{out}");
    assert!(!out.contains("How would someone attack it?"), "{out}");
    // Flags after the question still count.
    let pt = stdout(&lockpick(&[
        "ask",
        "LP-CFG-004",
        "falso",
        "positivo",
        "--lang",
        "pt",
    ]));
    assert!(pt.contains("E se for um falso positivo?"), "{pt}");
    assert!(pt.contains("[[exceptions]]"), "{pt}");
    // No question: every answer.
    let all = stdout(&lockpick(&["ask", "LP-SUPA-001"]));
    assert!(all.contains("How would someone attack it?") && all.contains("How do I fix it?"));
    assert_eq!(lockpick(&["ask", "LP-NOPE-001"]).status.code(), Some(2));
}

#[test]
fn completions_for_every_shell() {
    for shell in ["bash", "zsh", "fish", "powershell", "elvish"] {
        let o = lockpick(&["completions", shell]);
        assert_eq!(o.status.code(), Some(0), "{shell}: {}", stderr(&o));
        let out = stdout(&o);
        assert!(out.contains("lockpick"), "{shell}");
        assert!(
            out.contains("min-confidence"),
            "{shell}: scan flags are listed"
        );
    }
    assert_eq!(lockpick(&["completions", "tcsh"]).status.code(), Some(2));
}

#[test]
fn min_confidence_drops_unsure_findings_everywhere() {
    let vuln = examples().join("next-supabase-vulnerable");
    let count = |extra: &[&str]| -> usize {
        let mut args = vec![
            "scan",
            vuln.to_str().unwrap(),
            "--json",
            "--fail-on",
            "none",
        ];
        args.extend_from_slice(extra);
        let v: serde_json::Value = serde_json::from_slice(&lockpick(&args).stdout).unwrap();
        v["findings"].as_array().unwrap().len()
    };
    let all = count(&[]);
    let sure = count(&["--min-confidence", "high"]);
    assert!(sure < all, "{sure} < {all}");
    assert_eq!(count(&["--min-confidence", "low"]), all);
    assert_eq!(
        lockpick(&[
            "scan",
            vuln.to_str().unwrap(),
            "--min-confidence",
            "certain"
        ])
        .status
        .code(),
        Some(2)
    );
}

#[test]
fn fix_interactive_is_patch() {
    let help = stdout(&lockpick(&["fix", "--help"]));
    assert!(help.contains("--interactive"), "{help}");
    let o = lockpick(&["fix", "--interactive", "--yes", "."]);
    assert_eq!(o.status.code(), Some(2), "same conflicts as --patch");
}

#[test]
fn incremental_scan_gives_the_same_report_and_cache_clear_empties_it() {
    let cache = tempfile::tempdir().unwrap();
    let dir = cache.path().to_str().unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_lockpick"))
            .args(args)
            .env("NO_COLOR", "1")
            .env("LOCKPICK_NO_HISTORY", "1")
            .env("LOCKPICK_LANG", "en")
            .env("LOCKPICK_CACHE_DIR", dir)
            .output()
            .expect("run lockpick")
    };
    let project = examples().join("next-supabase-vulnerable");
    let p = project.to_str().unwrap();
    let fingerprints = |o: &Output| {
        let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
        let mut f: Vec<String> = v["findings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["fingerprint"].as_str().unwrap().to_string())
            .collect();
        f.sort();
        f
    };
    let plain = run(&["scan", p, "--json", "--fail-on", "none"]);
    let first = run(&["scan", p, "--json", "--fail-on", "none", "--incremental"]);
    let second = run(&["scan", p, "--json", "--fail-on", "none", "--incremental"]);
    assert!(!fingerprints(&plain).is_empty());
    assert_eq!(fingerprints(&plain), fingerprints(&first));
    assert_eq!(fingerprints(&plain), fingerprints(&second));
    assert!(
        std::fs::read_dir(cache.path()).unwrap().count() > 0,
        "nothing cached"
    );

    let path = run(&["cache", "path"]);
    assert_eq!(stdout(&path).trim(), dir);
    let clear = run(&["cache", "clear"]);
    assert!(clear.status.success(), "{}", stderr(&clear));
    assert!(stdout(&clear).contains("removed"), "{}", stdout(&clear));
    assert_eq!(std::fs::read_dir(cache.path()).unwrap().count(), 0);
}
