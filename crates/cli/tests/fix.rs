// SPDX-License-Identifier: AGPL-3.0-only
//! `lockpick fix` patch by patch, line endings, and `lockpick undo` (C8).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn examples() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let dest = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &dest);
        } else {
            std::fs::copy(e.path(), dest).unwrap();
        }
    }
}

fn lockpick(args: &[&str], stdin: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_lockpick"))
        .args(args)
        .env("NO_COLOR", "1")
        .env("LOCKPICK_NO_HISTORY", "1")
        .env("LOCKPICK_LANG", "en")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run lockpick");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn out(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

/// Every file under `dir` (but `.lockpick`), with its bytes.
fn snapshot(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut all = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let e = e.unwrap();
            if e.file_name() == ".lockpick" {
                continue;
            }
            if e.file_type().unwrap().is_dir() {
                stack.push(e.path());
            } else {
                all.push((e.path(), std::fs::read(e.path()).unwrap()));
            }
        }
    }
    all.sort();
    all
}

fn project() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    copy_dir(&examples().join("next-supabase-vulnerable"), tmp.path());
    tmp
}

#[test]
fn quit_or_end_of_input_writes_nothing() {
    let tmp = project();
    let p = tmp.path().to_str().unwrap();
    let before = snapshot(tmp.path());
    for answers in ["q\n", "n\nq\n", "", "y\ny\nq\n"] {
        let o = lockpick(&["fix", p, "--patch"], answers);
        assert_eq!(o.status.code(), Some(0), "{answers:?}: {}", out(&o));
        assert!(
            out(&o).contains("Nothing was written."),
            "{answers:?}: {}",
            out(&o)
        );
        assert_eq!(snapshot(tmp.path()), before, "{answers:?} wrote something");
        assert!(!tmp.path().join(".lockpick/backups").exists());
    }
}

#[test]
fn takes_only_the_patches_answered_yes() {
    let tmp = project();
    let p = tmp.path().to_str().unwrap();
    // Unknown answers ask again; `d` skips the rest.
    let o = lockpick(&["fix", p, "--patch"], "y\nwhat\nn\nd\n");
    let text = out(&o);
    assert!(text.contains("[1/"), "{text}");
    assert!(text.contains("take it and all after"), "{text}");
    assert!(text.contains("Wrote 1 file."), "{text}");
    // Some findings of the rule taken are fixed by patches not taken.
    assert_eq!(o.status.code(), Some(1), "{text}");

    let o = lockpick(&["fix", p, "--patch"], "a\n");
    let text = out(&o);
    assert!(text.contains("Wrote "), "{text}");
    let backups = std::fs::read_dir(tmp.path().join(".lockpick/backups"))
        .unwrap()
        .count();
    assert_eq!(backups, 2);
}

#[test]
fn keeps_crlf_and_bom_and_undo_restores_byte_for_byte() {
    let tmp = project();
    let p = tmp.path().to_str().unwrap();
    // Windows-style files: a BOM and CRLF line endings.
    for rel in [".env", "app/api/webhooks/stripe/route.ts"] {
        let f = tmp.path().join(rel);
        let text = std::fs::read_to_string(&f).unwrap().replace('\n', "\r\n");
        std::fs::write(&f, format!("\u{feff}{text}")).unwrap();
    }
    let before = snapshot(tmp.path());

    let o = lockpick(&["fix", p, "--yes"], "");
    assert!(out(&o).contains("Wrote "), "{}", out(&o));
    for rel in [".env", "app/api/webhooks/stripe/route.ts"] {
        let after = std::fs::read(tmp.path().join(rel)).unwrap();
        assert_ne!(
            Some(&after),
            before
                .iter()
                .find(|(f, _)| f.ends_with(rel))
                .map(|(_, b)| b),
            "{rel} was not fixed"
        );
        assert!(
            after.starts_with("\u{feff}".as_bytes()),
            "{rel} lost its BOM"
        );
        let text = String::from_utf8(after).unwrap();
        assert_eq!(
            text.matches('\n').count(),
            text.matches("\r\n").count(),
            "{rel} has LF lines mixed in: {text:?}"
        );
    }

    let o = lockpick(&["undo", p], "");
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
    assert!(out(&o).contains("put back"), "{}", out(&o));
    assert_eq!(snapshot(tmp.path()), before, "undo is not byte for byte");
}

#[test]
fn undo_refuses_when_a_fixed_file_was_edited() {
    let tmp = project();
    let p = tmp.path().to_str().unwrap();
    let o = lockpick(&["fix", p, "--yes"], "");
    assert!(out(&o).contains("Wrote "), "{}", out(&o));
    std::fs::write(tmp.path().join(".env"), "EDITED=1\n").unwrap();
    let o = lockpick(&["undo", p], "");
    assert_eq!(o.status.code(), Some(2), "{}", out(&o));
    assert_eq!(
        std::fs::read_to_string(tmp.path().join(".env")).unwrap(),
        "EDITED=1\n"
    );
}

/// `lockpick fix --all` run from inside the project, with color off.
fn fix_all(dir: &Path, args: &[&str], stdin: &str, lang: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_lockpick"))
        .args(["fix", ".", "--all"])
        .args(args)
        .current_dir(dir)
        .env("NO_COLOR", "1")
        .env("LOCKPICK_NO_HISTORY", "1")
        .env("LOCKPICK_LANG", lang)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run lockpick");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn score(dir: &Path) -> (String, u64) {
    let o = Command::new(env!("CARGO_BIN_EXE_lockpick"))
        .args(["scan", ".", "--json", "--fail-on", "none"])
        .current_dir(dir)
        .env("LOCKPICK_NO_HISTORY", "1")
        .output()
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    (
        v["score"]["grade"].as_str().unwrap().to_string(),
        v["score"]["overall"].as_u64().unwrap(),
    )
}

/// CL6: the dry run shows the grade it leads to and writes nothing; the
/// grade predicted is the grade the project gets once `--yes` writes it.
#[test]
fn fix_all_predicts_the_grade_it_writes() {
    let tmp = project();
    let (g0, s0) = score(tmp.path());
    let files = snapshot(tmp.path());
    let o = fix_all(tmp.path(), &["--dry-run"], "", "en");
    let text = out(&o);
    assert!(o.status.success(), "{text}");
    assert_eq!(snapshot(tmp.path()), files, "a dry run writes nothing");
    let line = text
        .lines()
        .find(|l| l.trim_start().starts_with("Grade"))
        .unwrap_or_else(|| panic!("{text}"))
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(line.starts_with(&format!("Grade {g0} {s0} → ")), "{line}");
    assert!(text.contains("lockpick fix . --all"), "{text}");

    let o = fix_all(tmp.path(), &["--yes"], "", "en");
    assert!(o.status.success(), "{}", out(&o));
    let (g1, s1) = score(tmp.path());
    assert!(
        line.contains(&format!("→ {g1} {s1} ")),
        "{line} vs {g1} {s1}"
    );
    assert!(s1 > s0, "{s0} -> {s1}");
}

/// CL6: without a terminal, `--all` asks for --yes (or --patch) instead of
/// writing; with --patch, `a` takes every file, `q` writes nothing.
#[test]
fn fix_all_needs_a_confirmation() {
    let tmp = project();
    let files = snapshot(tmp.path());
    let o = fix_all(tmp.path(), &[], "", "pt");
    assert_eq!(o.status.code(), Some(2), "{}", out(&o));
    assert_eq!(snapshot(tmp.path()), files);
    assert!(out(&o).contains("Nota"), "{}", out(&o));

    let o = fix_all(tmp.path(), &["--patch"], "q\n", "en");
    assert!(o.status.success(), "{}", out(&o));
    assert_eq!(snapshot(tmp.path()), files);

    let o = fix_all(tmp.path(), &["--patch"], "a\n", "en");
    assert!(o.status.success(), "{}", out(&o));
    assert_ne!(snapshot(tmp.path()), files);
}
