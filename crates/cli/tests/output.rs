// SPDX-License-Identifier: AGPL-3.0-only
//! The terminal report (C1) and the JSON contract.
//!
//! Snapshots render frozen reports (`tests/fixtures/reports/*.json`, made by
//! `lockpick scan --json` on the examples) with `lockpick show`, so a change
//! to a rule does not move them; only a change to how the CLI draws does.
//! `LOCKPICK_BLESS=1 cargo test -p lockpick-cli --test output` rewrites
//! both the fixtures (from a fresh scan) and the snapshots; review the diff.
//! `LOCKPICK_BLESS=snapshots` keeps the fixtures and rewrites only the
//! snapshots (a change to how the CLI draws, without a rule change mixed in).

use lockpick_report_schema as schema;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const EXAMPLES: [&str; 4] = [
    "next-supabase-vulnerable",
    "next-supabase-safe",
    "vite-firebase-vulnerable",
    "vite-firebase-safe",
];

fn here() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn bless() -> bool {
    std::env::var_os("LOCKPICK_BLESS").is_some()
}

fn run(args: &[&str], color: bool, cwd: &Path) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_lockpick"));
    c.args(args)
        .current_dir(cwd)
        .env("LOCKPICK_NO_HISTORY", "1")
        .env("LOCKPICK_HYPERLINKS", "0")
        .env_remove("LOCKPICK_LANG")
        .env_remove("LOCKPICK_THEME")
        .env_remove("COLORFGBG")
        .env_remove("COLORTERM")
        .env_remove("WT_SESSION")
        .env_remove("LOCKPICK_TRUECOLOR")
        .env_remove("LOCKPICK_ASCII")
        .env_remove("COLUMNS")
        .env_remove("CI");
    if color {
        c.env_remove("NO_COLOR").env("CLICOLOR_FORCE", "1");
    } else {
        c.env("NO_COLOR", "1").env_remove("CLICOLOR_FORCE");
    }
    c.output().expect("run lockpick")
}

fn text(o: &Output) -> String {
    String::from_utf8(o.stdout.clone())
        .expect("utf-8 output")
        .replace("\r\n", "\n")
}

/// A scan of an example as a frozen fixture: root ".", no timing.
fn fresh_report(example: &str, lang: &str) -> String {
    let examples = here().join("../../examples");
    let o = run(
        &["scan", example, "--json", "--lang", lang],
        false,
        &examples,
    );
    let mut v: serde_json::Value = serde_json::from_slice(&o.stdout).expect("json");
    v["root"] = ".".into();
    v["stats"]["duration_ms"] = 0.into();
    serde_json::to_string_pretty(&v).unwrap() + "\n"
}

fn fixture(example: &str, lang: &str) -> PathBuf {
    here().join(format!("tests/fixtures/reports/{example}.{lang}.json"))
}

/// Only the snapshot test rewrites fixtures, so blessing never races.
fn fixture_blessed(example: &str, lang: &str) -> PathBuf {
    let path = fixture(example, lang);
    if bless() && std::env::var_os("LOCKPICK_BLESS").is_some_and(|v| v != "snapshots") {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, fresh_report(example, lang)).unwrap();
    }
    path
}

fn check_snapshot(name: &str, got: &str) {
    let path = here().join("tests/snapshots").join(name);
    if bless() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, got).unwrap();
        return;
    }
    let want = std::fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("missing snapshot {name}: run with LOCKPICK_BLESS=1"))
        .replace("\r\n", "\n");
    if want != got {
        let diff: Vec<String> = want
            .lines()
            .zip(got.lines())
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .take(5)
            .map(|(i, (a, b))| format!("line {}:\n  want {a:?}\n  got  {b:?}", i + 1))
            .collect();
        panic!(
            "{name} changed ({} -> {} lines). First differences:\n{}\nIf intended: LOCKPICK_BLESS=1",
            want.lines().count(),
            got.lines().count(),
            diff.join("\n")
        );
    }
}

#[test]
fn snapshots_of_the_examples() {
    for example in EXAMPLES {
        for lang in ["en", "pt"] {
            let f = fixture_blessed(example, lang);
            let f = f.to_str().unwrap();
            for (color, kind) in [(false, "plain"), (true, "color")] {
                let o = run(&["show", f], color, &here());
                assert!(
                    o.status.success(),
                    "{example} {lang}: {}",
                    String::from_utf8_lossy(&o.stderr)
                );
                let out = text(&o);
                assert_eq!(out.contains('\u{1b}'), color, "{example} {lang} {kind}");
                check_snapshot(&format!("{example}.{lang}.{kind}.txt"), &out);
            }
            let verbose = text(&run(&["show", f, "--verbose"], false, &here()));
            check_snapshot(&format!("{example}.{lang}.verbose.txt"), &verbose);
        }
    }
}

/// CL3: the score cards at 80 and 120 columns, with and without color.
/// Every card fits its width, and the worst problem of a category is a
/// word, not only a color.
#[test]
fn score_cards_at_80_and_120_columns() {
    let example = "next-supabase-vulnerable";
    for lang in ["en", "pt"] {
        let f = fixture(example, lang);
        for cols in [80, 120] {
            for (color, kind) in [(false, "plain"), (true, "color")] {
                let mut c = Command::new(env!("CARGO_BIN_EXE_lockpick"));
                c.args(["show", f.to_str().unwrap()])
                    .env("LOCKPICK_NO_HISTORY", "1")
                    .env("LOCKPICK_HYPERLINKS", "0")
                    .env("COLUMNS", cols.to_string())
                    .env_remove("COLORTERM")
                    .env_remove("WT_SESSION")
                    .env_remove("LOCKPICK_TRUECOLOR")
                    .env_remove("LOCKPICK_LANG")
                    .env_remove("CI");
                if color {
                    c.env_remove("NO_COLOR").env("CLICOLOR_FORCE", "1");
                } else {
                    c.env("NO_COLOR", "1").env_remove("CLICOLOR_FORCE");
                }
                let out = text(&c.output().expect("run lockpick"));
                let start = out
                    .find(
                        "

  ",
                    )
                    .unwrap();
                let cards: String = out
                    .lines()
                    .skip_while(|l| !l.contains('█') && !l.contains('░'))
                    .take_while(|l| !l.is_empty())
                    .map(|l| {
                        format!(
                            "{l}
"
                        )
                    })
                    .collect();
                assert!(start > 0 && !cards.is_empty(), "{out}");
                if !color {
                    for l in cards.lines() {
                        assert!(l.chars().count() <= cols, "{cols}: {l:?}");
                        let word = [
                            "critical",
                            "high",
                            "medium",
                            "low",
                            "crítica",
                            "alta",
                            "média",
                            "baixa",
                            "nothing found",
                            "nada encontrado",
                        ];
                        assert!(word.iter().any(|w| l.contains(w)), "{l:?}");
                    }
                }
                check_snapshot(&format!("{example}.{lang}.cards-{cols}.{kind}.txt"), &cards);
            }
        }
    }
}

/// C1: the vulnerable example fits on one screen-and-a-bit, and every place
/// is still listed. (84: the score cards of CL3 take one line per category.)
#[test]
fn the_vulnerable_example_fits_in_84_lines() {
    for example in ["next-supabase-vulnerable", "vite-firebase-vulnerable"] {
        for lang in ["en", "pt"] {
            let f = fixture(example, lang);
            let out = text(&run(&["show", f.to_str().unwrap()], false, &here()));
            let n = out.lines().count();
            assert!(n <= 84, "{example} {lang}: {n} lines\n{out}");
        }
    }
}

/// C1: one count everywhere. The headline, the footer and the JSON agree.
#[test]
fn one_count_everywhere() {
    let f = fixture("next-supabase-vulnerable", "en");
    let doc: schema::Report = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
    let out = text(&run(&["show", f.to_str().unwrap()], false, &here()));
    let s = &doc.summary;
    let head = format!("{} problems in {} places", s.groups, s.findings);
    assert!(out.contains(&head), "{head}\n{out}");
    let blocks = out
        .lines()
        .filter(|l| {
            l.starts_with("  ■ ")
                || l.starts_with("  ◆ ")
                || l.starts_with("  ▲ ")
                || l.starts_with("  ● ")
                || l.starts_with("  ○ ")
        })
        .count();
    assert_eq!(blocks as u64, s.groups, "{out}");
    let footer = out.lines().find(|l| l.contains("Found")).unwrap();
    assert!(
        footer.contains(&format!("{} critical", s.by_severity.critical)),
        "{footer}"
    );
    assert!(
        out.contains(&format!("fixes {} places", s.fixable)),
        "{out}"
    );
}

/// The `--json` output is `lockpick.report.v1` and nothing else: it reads
/// with the published types, passes their checks, and re-serializes to the
/// same document (no field the schema does not know).
#[test]
fn json_is_report_v1() {
    let examples = here().join("../../examples");
    for example in EXAMPLES {
        for lang in ["en", "pt"] {
            let o = run(
                &[
                    "scan",
                    example,
                    "--json",
                    "--lang",
                    lang,
                    "--fail-on",
                    "none",
                ],
                false,
                &examples,
            );
            assert!(o.status.success(), "{example}");
            let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
            let doc: schema::Report = serde_json::from_value(v.clone()).unwrap();
            doc.check().unwrap();
            assert_eq!(doc.schema, schema::SCHEMA_ID);
            assert_eq!(doc.lang, lang);
            assert_eq!(
                serde_json::to_value(&doc).unwrap(),
                v,
                "{example}: fields outside v1"
            );
        }
    }
}

/// Older v1 reports, frozen by the report crate, still print.
#[test]
fn older_v1_reports_still_show() {
    let dir = here().join("../report-schema/tests/fixtures");
    for entry in std::fs::read_dir(dir).unwrap() {
        let p = entry.unwrap().path();
        let o = run(&["show", p.to_str().unwrap()], false, &here());
        assert!(
            o.status.success(),
            "{}: {}",
            p.display(),
            String::from_utf8_lossy(&o.stderr)
        );
    }
}

#[test]
fn hyperlinks_only_when_asked_and_safe() {
    let examples = here().join("../../examples");
    let mut c = Command::new(env!("CARGO_BIN_EXE_lockpick"));
    let o = c
        .args(["scan", "next-supabase-vulnerable", "--fail-on", "none"])
        .current_dir(&examples)
        .env("LOCKPICK_NO_HISTORY", "1")
        .env("LOCKPICK_HYPERLINKS", "1")
        .env("LOCKPICK_EDITOR", "vscode")
        .env("CLICOLOR_FORCE", "1")
        .env_remove("NO_COLOR")
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(out.contains("\u{1b}]8;;vscode://file/"), "{out}");
    // Without the opt-in (and with no terminal), no link sequences at all.
    let plain = text(&run(
        &["scan", "next-supabase-vulnerable", "--fail-on", "none"],
        true,
        &examples,
    ));
    assert!(!plain.contains("\u{1b}]8;"), "{plain}");
}

/// Deltas: the second scan of a folder shows what moved since the first.
#[test]
fn second_scan_shows_what_moved() {
    let tmp = tempfile::tempdir().unwrap();
    let state = tmp.path().join("state");
    let proj = tmp.path().join("app");
    let mig = proj.join("supabase/migrations");
    std::fs::create_dir_all(&mig).unwrap();
    let open = "create table public.orders (id bigint primary key, user_id uuid);\n";
    std::fs::write(
        mig.join("1_init.sql"),
        format!("{open}create table public.notes (id bigint primary key);\n"),
    )
    .unwrap();
    let scan = || {
        Command::new(env!("CARGO_BIN_EXE_lockpick"))
            .args([
                "scan",
                proj.to_str().unwrap(),
                "--fail-on",
                "none",
                "--lang",
                "en",
            ])
            .env("NO_COLOR", "1")
            .env("LOCKPICK_STATE_DIR", &state)
            .env_remove("LOCKPICK_NO_HISTORY")
            .env_remove("CI")
            .output()
            .unwrap()
    };
    let first = text(&scan());
    assert!(!first.contains('▲'), "{first}");
    std::fs::write(mig.join("1_init.sql"), open).unwrap();
    let second = text(&scan());
    assert!(second.contains('▲'), "{second}");
}

/// CL4: the shared theme. ASCII shapes keep the words; 16 colors use the
/// basic codes only; light and dark pick different colors.
#[test]
fn theme_ascii_and_palettes() {
    let f = fixture("next-supabase-vulnerable", "en");
    let f = f.to_str().unwrap();
    let with = |vars: &[(&str, &str)], color: bool| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_lockpick"));
        c.args(["show", f])
            .env("LOCKPICK_NO_HISTORY", "1")
            .env_remove("LOCKPICK_THEME")
            .env_remove("COLORFGBG")
            .env_remove("COLORTERM")
            .env_remove("WT_SESSION")
            .env_remove("LOCKPICK_TRUECOLOR")
            .env_remove("LOCKPICK_ASCII");
        if color {
            c.env_remove("NO_COLOR").env("CLICOLOR_FORCE", "1");
        } else {
            c.env("NO_COLOR", "1");
        }
        for (k, v) in vars {
            c.env(k, v);
        }
        text(&c.output().unwrap())
    };
    let ascii = with(&[("LOCKPICK_ASCII", "1")], false);
    assert!(ascii.contains("  # CRITICAL"), "{ascii}");
    assert!(!ascii.contains('■') && !ascii.contains('█'), "{ascii}");
    let basic = with(&[("LOCKPICK_THEME", "16")], true);
    assert!(
        basic.contains('\u{1b}') && !basic.contains("38;5;"),
        "{basic}"
    );
    let dark = with(&[("LOCKPICK_THEME", "dark")], true);
    let light = with(&[("LOCKPICK_THEME", "light")], true);
    assert!(dark.contains("38;5;203") && light.contains("38;5;160"));
    // Tokens v3: a truecolor terminal gets the app's own hex (#ff7a70 on
    // dark, #b0261b on light); 16 colors never get 24-bit codes.
    let dark24 = with(
        &[("LOCKPICK_THEME", "dark"), ("COLORTERM", "truecolor")],
        true,
    );
    let light24 = with(&[("LOCKPICK_THEME", "light"), ("COLORTERM", "24bit")], true);
    assert!(
        dark24.contains("38;2;255;122;112") && !dark24.contains("38;5;"),
        "{dark24}"
    );
    assert!(light24.contains("38;2;176;38;27"), "{light24}");
    let basic24 = with(
        &[("LOCKPICK_THEME", "16"), ("COLORTERM", "truecolor")],
        true,
    );
    assert!(!basic24.contains("38;2;"), "{basic24}");
    let off = with(
        &[("COLORTERM", "truecolor"), ("LOCKPICK_TRUECOLOR", "0")],
        true,
    );
    assert!(!off.contains("38;2;"), "{off}");
}

/// CL8: `lockpick explain` for every rule, pt and en, without color (and
/// one with color). A new or edited rule needs
/// `LOCKPICK_BLESS=1 cargo test -p lockpick-cli --test output explain_every_rule`.
#[test]
fn explain_every_rule() {
    let o = run(&["rules", "--json"], false, &here());
    let rules: Vec<serde_json::Value> = serde_json::from_slice(&o.stdout).unwrap();
    assert!(!rules.is_empty());
    for r in &rules {
        let id = r["id"].as_str().unwrap();
        for lang in ["en", "pt"] {
            let o = run(&["explain", id, "--lang", lang], false, &here());
            assert!(o.status.success(), "{id}");
            let out = text(&o);
            assert!(
                out.contains(&format!("https://getlockpick.com/rules/{id}")),
                "{out}"
            );
            check_snapshot(&format!("explain/{id}.{lang}.txt"), &out);
        }
    }
    for lang in ["en", "pt"] {
        let o = run(&["explain", "LP-SUPA-001", "--lang", lang], true, &here());
        check_snapshot(&format!("explain/LP-SUPA-001.{lang}.color.txt"), &text(&o));
    }
}

/// CL9: `lockpick news`, pt and en, with and without color. Piped, no
/// command prints the "new in" line.
#[test]
fn news() {
    for lang in ["en", "pt"] {
        for (color, kind) in [(false, "plain"), (true, "color")] {
            let o = run(&["news", "--lang", lang], color, &here());
            assert!(o.status.success());
            check_snapshot(&format!("news.{lang}.{kind}.txt"), &text(&o));
        }
    }
    let tmp = tempfile::tempdir().unwrap();
    std::fs::write(tmp.path().join("last-version"), "0.2.0").unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_lockpick"))
        .args(["rules"])
        .env("LOCKPICK_CONFIG_DIR", tmp.path())
        .env_remove("CI")
        .output()
        .unwrap();
    assert!(!String::from_utf8_lossy(&o.stderr).contains("lockpick news"));
}

/// CL2: the steps are for a person at a terminal. Piped, in CI or with
/// --json, stderr carries no step line and nothing that rewrites itself.
#[test]
fn no_steps_when_stderr_is_not_a_terminal() {
    let examples = here().join("../../examples");
    for args in [
        &["scan", "next-supabase-vulnerable", "--fail-on", "none"][..],
        &[
            "scan",
            "next-supabase-vulnerable",
            "--json",
            "--fail-on",
            "none",
        ][..],
    ] {
        let o = run(args, true, &examples);
        assert!(o.status.success(), "{args:?}");
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(
            !err.contains('\r') && !err.contains('✓'),
            "{args:?}: {err:?}"
        );
    }
}
