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
        .env_remove("LOCKPICK_LANG")
        .output()
        .expect("run lockpick")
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
    assert!(en.contains("◆ CRITICAL"), "{en}");
    assert!(en.contains("firestore.rules:5"));
    assert!(en.contains("nothing leaves this machine"));
    assert!(en.contains("lockpick fix"));
    assert!(!en.contains('\u{1b}'), "NO_COLOR must strip colors");

    let pt = stdout(&lockpick(&["scan", vuln.to_str().unwrap(), "--lang", "pt"]));
    assert!(pt.contains("◆ CRÍTICA"), "{pt}");
    assert!(pt.contains("nada sai desta máquina"));
}

#[test]
fn json_and_sarif() {
    let vuln = examples().join("next-supabase-vulnerable");
    let json: serde_json::Value =
        serde_json::from_slice(&lockpick(&["scan", vuln.to_str().unwrap(), "--json"]).stdout)
            .unwrap();
    assert!(json["summary"]["critical"].as_u64().unwrap() > 0);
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
