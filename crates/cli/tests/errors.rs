// SPDX-License-Identifier: AGPL-3.0-only
//! Every error the binary can reach prints its code, a next step and the
//! docs link, in the chosen language, and exits 2 (C12, C13). Codes that
//! only the fixer reaches are covered by the unit tests in `errors.rs`.

use std::path::Path;
use std::process::{Command, Output};

fn lockpick(args: &[&str], cwd: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_lockpick"))
        .args(args)
        .current_dir(cwd)
        .env("NO_COLOR", "1")
        .env("LOCKPICK_NO_HISTORY", "1")
        .env_remove("LOCKPICK_LANG")
        .env_remove("LANG")
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .output()
        .expect("run lockpick")
}

/// Runs and checks the common shape; returns stderr.
fn expect_error(args: &[&str], cwd: &Path, code: &str) -> String {
    let o = lockpick(args, cwd);
    let err = String::from_utf8_lossy(&o.stderr).into_owned();
    assert_eq!(o.status.code(), Some(2), "{args:?}\n{err}");
    assert!(err.contains(code), "{args:?}: want {code}\n{err}");
    assert!(
        err.contains(&format!(
            "https://getlockpick.com/docs/errors#{}",
            code.to_lowercase()
        )),
        "{err}"
    );
    err
}

#[test]
fn lp_e001_folder_not_found_in_both_languages() {
    let tmp = tempfile::tempdir().unwrap();
    let en = expect_error(
        &["scan", "does-not-exist", "--lang", "en"],
        tmp.path(),
        "LP-E001",
    );
    assert!(en.contains("There is no folder at does-not-exist."), "{en}");
    assert!(en.contains("cd my-app"), "{en}");
    let pt = expect_error(
        &["scan", "does-not-exist", "--lang", "pt"],
        tmp.path(),
        "LP-E001",
    );
    assert!(pt.contains("Não existe pasta em does-not-exist."), "{pt}");
    // No operating-system text (Windows writes it in its own language).
    for o in ["os error", "O sistema", "cannot find", "No such file"] {
        assert!(!pt.contains(o), "{o:?} leaked: {pt}");
    }
}

#[test]
fn lp_e002_not_a_folder() {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::write(tmp.path().join("route.ts"), "x").unwrap();
    let err = expect_error(&["scan", "route.ts", "--lang", "en"], tmp.path(), "LP-E002");
    assert!(err.contains("lockpick scan ."), "{err}");
}

#[test]
fn lp_e004_unknown_rule_suggests_the_closest() {
    let tmp = tempfile::tempdir().unwrap();
    let err = expect_error(
        &["explain", "LP-SUPA-01", "--lang", "en"],
        tmp.path(),
        "LP-E004",
    );
    assert!(err.contains("Did you mean LP-SUPA-001?"), "{err}");
    let err = expect_error(
        &["scan", ".", "--rule", "supa-001", "--lang", "pt"],
        tmp.path(),
        "LP-E004",
    );
    assert!(err.contains("Você quis dizer LP-SUPA-001?"), "{err}");
}

#[test]
fn lp_e005_unknown_language() {
    let tmp = tempfile::tempdir().unwrap();
    expect_error(&["rules", "--lang", "klingon"], tmp.path(), "LP-E005");
}

#[test]
fn lp_e006_empty_folder_has_no_score() {
    let tmp = tempfile::tempdir().unwrap();
    let err = expect_error(&["scan", ".", "--lang", "en"], tmp.path(), "LP-E006");
    assert!(err.contains("--allow-empty"), "{err}");
    let o = lockpick(&["scan", ".", "--lang", "en"], tmp.path());
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(
        !out.contains("100/100"),
        "an empty folder never gets A+: {out}"
    );

    // Run from a subfolder of an app: the hint points at the app.
    let app = tmp.path().join("my-app");
    std::fs::create_dir_all(app.join("public/assets")).unwrap();
    std::fs::write(app.join("package.json"), "{}").unwrap();
    std::fs::create_dir_all(tmp.path().join("empty")).unwrap();
    let err = expect_error(&["scan", "empty", "--lang", "en"], tmp.path(), "LP-E006");
    assert!(!err.contains("inside an app"), "{err}");
    let err = expect_error(
        &["scan", ".", "--lang", "en"],
        &app.join("public/assets"),
        "LP-E006",
    );
    assert!(err.contains("lockpick scan ../.."), "{err}");

    // --allow-empty: exit 0, no grade; --json still writes the report.
    let o = lockpick(
        &["scan", "empty", "--allow-empty", "--lang", "en"],
        tmp.path(),
    );
    assert_eq!(o.status.code(), Some(0));
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(out.contains("Nothing to scan here"), "{out}");
    let o = lockpick(&["scan", "empty", "--json"], tmp.path());
    assert_eq!(o.status.code(), Some(2));
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["status"], "empty");
    assert!(v["score"].is_null());
}

#[test]
fn lp_e007_cannot_write_output() {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::write(tmp.path().join("package.json"), "{}").unwrap();
    expect_error(
        &[
            "scan",
            ".",
            "--json",
            "-o",
            "no/such/dir/out.json",
            "--lang",
            "en",
        ],
        tmp.path(),
        "LP-E007",
    );
}

#[test]
fn lp_e013_cannot_read_report() {
    let tmp = tempfile::tempdir().unwrap();
    expect_error(&["show", "missing.json"], tmp.path(), "LP-E013");
    std::fs::write(tmp.path().join("bad.json"), "{\"schema\":\"other\"}").unwrap();
    expect_error(&["show", "bad.json"], tmp.path(), "LP-E013");
}

#[test]
fn lp_e018_ui_needs_a_terminal() {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::write(tmp.path().join("package.json"), "{\"name\":\"app\"}").unwrap();
    // Output captured: not a terminal, so nothing is drawn and nothing waits for keys.
    for args in [
        &["ui", ".", "--lang", "en"][..],
        &["scan", "-i", "--lang", "en"],
    ] {
        let err = expect_error(args, tmp.path(), "LP-E018");
        assert!(err.contains("lockpick fix --patch"), "{err}");
    }
    let o = lockpick(&["scan", "-i", "--json"], tmp.path());
    assert_eq!(o.status.code(), Some(2), "-i and --json do not go together");
}
