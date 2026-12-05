// SPDX-License-Identifier: AGPL-3.0-only
//! `--format html|md|pdf`: the report as a document, from a scan and from a
//! saved report, with an agency's branding.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn examples() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

fn logo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../report/assets/lockup.svg")
}

fn lockpick(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_lockpick"))
        .args(args)
        .env("NO_COLOR", "1")
        .env("LOCKPICK_NO_HISTORY", "1")
        .env("LOCKPICK_LANG", "en")
        .output()
        .expect("run lockpick")
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

const BRAND: [&str; 8] = [
    "--agency",
    "Estúdio Exemplo",
    "--client",
    "Padaria Aurora",
    "--accent",
    "#0f6e66",
    "--date",
    "2026-03-04",
];

/// A saved `--json` report of the vulnerable example.
fn saved(dir: &Path) -> PathBuf {
    let json = dir.join("laudo.json");
    let vuln = examples().join("next-supabase-vulnerable");
    let o = lockpick(&[
        "scan",
        s(&vuln),
        "--json",
        "-o",
        s(&json),
        "--fail-on",
        "none",
    ]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    json
}

#[test]
fn scan_writes_branded_html_and_keeps_the_exit_code() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("laudo.html");
    let vuln = examples().join("next-supabase-vulnerable");
    let logo = logo();
    let mut args = vec![
        "scan",
        s(&vuln),
        "--format",
        "html",
        "-o",
        s(&out),
        "--logo",
        s(&logo),
    ];
    args.extend(BRAND);
    let o = lockpick(&args);
    // Findings at or above --fail-on still fail CI, and the file is written.
    assert_eq!(
        o.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let html = std::fs::read_to_string(&out).unwrap();
    assert!(html.starts_with("<!doctype html>"));
    assert!(!html.contains("<script"));
    assert!(html.contains("Estúdio Exemplo"));
    assert!(html.contains("Padaria Aurora"));
    assert!(html.contains("LP-SUPA-001"));
    assert!(html.contains("data:image/svg+xml"), "the logo is embedded");
    assert!(o.stdout.is_empty(), "nothing on stdout with -o");
}

#[test]
fn scan_prints_markdown_to_stdout() {
    let vuln = examples().join("next-supabase-vulnerable");
    let o = lockpick(&[
        "scan",
        s(&vuln),
        "--format",
        "md",
        "--fail-on",
        "none",
        "--date",
        "2026-03-04",
    ]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let md = String::from_utf8(o.stdout).unwrap();
    assert!(md.starts_with('#'), "{md}");
    assert!(md.contains("LP-SUPA-001"));
}

#[test]
fn report_renders_a_saved_report_in_every_format() {
    let dir = tempfile::tempdir().unwrap();
    let json = saved(dir.path());
    for (format, check) in [
        ("html", b"<!doctype html>".as_slice()),
        ("md", b"#".as_slice()),
        #[cfg(feature = "pdf")]
        ("pdf", b"%PDF-".as_slice()),
    ] {
        let out = dir.path().join(format!("laudo.{format}"));
        let mut args = vec!["report", s(&json), "--format", format, "-o", s(&out)];
        args.extend(BRAND);
        let o = lockpick(&args);
        assert!(
            o.status.success(),
            "{format}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        let first = std::fs::read(&out).unwrap();
        assert!(first.starts_with(check), "{format}");
        // Same report, same options: same bytes.
        assert!(lockpick(&args).status.success());
        assert_eq!(
            first,
            std::fs::read(&out).unwrap(),
            "{format} is not deterministic"
        );
    }
}

#[test]
fn report_defaults_to_html_on_stdout() {
    let dir = tempfile::tempdir().unwrap();
    let json = saved(dir.path());
    let o = lockpick(&["report", s(&json)]);
    assert!(o.status.success());
    assert!(o.stdout.starts_with(b"<!doctype html>"));
}

#[test]
fn json_v1_is_untouched_and_formats_do_not_mix() {
    let vuln = examples().join("next-supabase-vulnerable");
    let o = lockpick(&["scan", s(&vuln), "--json", "--fail-on", "none"]);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["schema"], "lockpick.report.v1");
    for bad in [
        vec!["scan", s(&vuln), "--json", "--format", "html"],
        vec!["scan", s(&vuln), "--sarif", "--format", "md"],
        // A PDF never goes to the terminal.
        vec!["scan", s(&vuln), "--format", "pdf"],
        // Branding needs an agency to sign it.
        vec!["scan", s(&vuln), "--format", "html", "--client", "X"],
    ] {
        let o = lockpick(&bad);
        assert_eq!(o.status.code(), Some(2), "{bad:?}");
        assert!(o.stdout.is_empty(), "{bad:?}");
    }
}

#[test]
fn refused_branding_is_an_actionable_error() {
    let dir = tempfile::tempdir().unwrap();
    let json = saved(dir.path());
    let not_a_logo = dir.path().join("logo.png");
    std::fs::write(&not_a_logo, b"hello").unwrap();
    for extra in [
        vec!["--agency", "A", "--accent", "teal"],
        vec!["--agency", "A", "--logo", s(&not_a_logo)],
        vec!["--date", "4/3/2026"],
    ] {
        let mut args = vec!["report", s(&json)];
        args.extend(extra.iter().copied());
        let o = lockpick(&args);
        assert_eq!(o.status.code(), Some(2), "{extra:?}");
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(err.contains("LP-E014"), "{extra:?}: {err}");
    }
}
