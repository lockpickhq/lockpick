// SPDX-License-Identifier: AGPL-3.0-only
//! `lockpick ui` without a terminal: keys go to the app, frames are drawn
//! into a buffer, and the fix flow runs on a copy of the vulnerable example.

use lockpick_engine::{builtin_rules, scan, Lang, ScanOptions};
use lockpick_tui::{render_to_text, App, Job, Options, Pane};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::path::{Path, PathBuf};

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

fn project() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let examples = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    copy_dir(&examples.join("next-supabase-vulnerable"), tmp.path());
    tmp
}

fn app(root: &Path, lang: Lang, color: bool) -> App<'static> {
    let root = root.to_path_buf();
    let report = scan(&root, &ScanOptions::new()).unwrap();
    let again = root.clone();
    App::new(Options {
        root,
        lang,
        color,
        report,
        rescan: Box::new(move || scan(&again, &ScanOptions::new())),
    })
}

fn key(c: KeyCode) -> KeyEvent {
    KeyEvent::new(c, KeyModifiers::NONE)
}

/// Presses a key and runs the job it asks for, like the event loop does.
fn press(app: &mut App<'_>, c: KeyCode) {
    if let Some(job) = app.key(key(c)) {
        app.busy(job);
        app.run(job);
    }
}

fn has_autofix(app: &App<'_>) -> bool {
    app.selected()
        .and_then(|f| builtin_rules().get(&f.rule_id))
        .is_some_and(|r| r.rule.autofix.is_some())
}

/// Moves down to the first finding whose fix previews (some findings of a
/// fixable rule have no patch, e.g. a key already in .env), and leaves the
/// preview open.
fn to_preview(app: &mut App<'_>) {
    for _ in 0..app.findings().len() {
        if has_autofix(app) {
            press(app, KeyCode::Char('f'));
            if app.previewing() {
                return;
            }
        }
        press(app, KeyCode::Char('n'));
    }
    panic!("no finding of the example previews a fix");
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

#[test]
fn three_panels_with_words_not_only_colors() {
    let tmp = project();
    let a = app(tmp.path(), Lang::En, false);
    assert!(!a.findings().is_empty());
    let screen = render_to_text(&a, 120, 30);
    assert!(screen.contains("* 1 Findings"), "{screen}");
    assert!(screen.contains(" 2 Detail "), "{screen}");
    assert!(screen.contains(" 3 Fix "), "{screen}");
    // Severity is a word, and the selection is marked with text.
    assert!(
        screen.contains("> ■ CRITICAL") || screen.contains("> ◆ HIGH"),
        "{screen}"
    );
    assert!(screen.contains("? help"), "{screen}");
    // The status line says where the cursor is.
    assert!(a.status().starts_with("1 of "), "{}", a.status());

    // Narrow terminals stack the panels instead of cutting them.
    let narrow = render_to_text(&a, 60, 40);
    assert!(
        narrow.contains("1 Findings") && narrow.contains("3 Fix"),
        "{narrow}"
    );
}

#[test]
fn portuguese_words() {
    let tmp = project();
    let a = app(tmp.path(), Lang::Pt, false);
    let screen = render_to_text(&a, 120, 30);
    assert!(
        screen.contains("Achados") && screen.contains("Detalhe"),
        "{screen}"
    );
    assert!(a.status().starts_with("1 de "), "{}", a.status());
}

#[test]
fn vim_keys_move_and_switch_panels() {
    let tmp = project();
    let mut a = app(tmp.path(), Lang::En, true);
    let n = a.findings().len();
    press(&mut a, KeyCode::Char('j'));
    assert!(a.status().starts_with("2 of "), "{}", a.status());
    press(&mut a, KeyCode::Char('G'));
    assert!(
        a.status().starts_with(&format!("{n} of {n}")),
        "{}",
        a.status()
    );
    press(&mut a, KeyCode::Char('g'));
    assert!(a.status().starts_with("1 of "));
    press(&mut a, KeyCode::Tab);
    assert_eq!(a.focus(), Pane::Detail);
    press(&mut a, KeyCode::Char('l'));
    assert_eq!(a.focus(), Pane::Diff);
    press(&mut a, KeyCode::Char('l'));
    assert_eq!(a.focus(), Pane::List);
    press(&mut a, KeyCode::Char('h'));
    assert_eq!(a.focus(), Pane::Diff);
    press(&mut a, KeyCode::Char('1'));
    press(&mut a, KeyCode::Enter);
    assert_eq!(a.focus(), Pane::Detail);
    // `j` scrolls the detail now; `n` still moves to the next finding.
    press(&mut a, KeyCode::Char('j'));
    assert!(a.status().contains("Detail"), "{}", a.status());
    press(&mut a, KeyCode::Char('n'));
    assert!(a.status().starts_with("2 of "), "{}", a.status());

    press(&mut a, KeyCode::Char('?'));
    assert!(render_to_text(&a, 120, 30).contains("undo the last fix"));
    press(&mut a, KeyCode::Char('x'));
    assert!(!render_to_text(&a, 120, 30).contains("undo the last fix"));
    assert!(!a.done());
    a.key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
    assert!(a.done(), "Ctrl-C quits");
}

#[test]
fn preview_then_cancel_writes_nothing() {
    let tmp = project();
    let before = snapshot(tmp.path());
    let mut a = app(tmp.path(), Lang::En, false);
    to_preview(&mut a);
    assert_eq!(a.key(key(KeyCode::Char('f'))), Some(Job::Preview));
    a.run(Job::Preview);
    assert!(a.previewing(), "{}", a.status());
    assert_eq!(a.focus(), Pane::Diff);
    assert!(a.status().contains("Apply? y yes, n no."), "{}", a.status());
    let screen = render_to_text(&a, 140, 50);
    assert!(screen.contains("+++ b/"), "{screen}");
    assert!(screen.contains("Re-scan with this fix closes"), "{screen}");
    press(&mut a, KeyCode::Char('n'));
    assert!(!a.previewing());
    assert!(a.status().contains("nothing was written"), "{}", a.status());
    assert_eq!(snapshot(tmp.path()), before);
    assert!(!tmp.path().join(".lockpick").exists());
}

#[test]
fn fix_rescans_moves_on_and_undo_puts_it_back() {
    let tmp = project();
    let before = snapshot(tmp.path());
    let mut a = app(tmp.path(), Lang::En, true);
    to_preview(&mut a);
    let fixed = a.selected().unwrap().fingerprint.clone();
    let n = a.findings().len();
    press(&mut a, KeyCode::Char('y'));
    assert!(!a.previewing());
    assert!(
        a.status().starts_with("Fixed (u undoes)."),
        "{}",
        a.status()
    );
    assert!(a.status().contains(" left (-"), "{}", a.status());
    assert!(a.status().contains("Backup "), "{}", a.status());
    assert_ne!(snapshot(tmp.path()), before, "the fix wrote nothing");
    assert!(a.findings().len() < n);
    assert!(a.findings().iter().all(|f| f.fingerprint != fixed));
    // The cursor is on the finding that took the fixed one's place.
    assert_eq!(a.focus(), Pane::List);
    assert!(a.selected().is_some());

    press(&mut a, KeyCode::Char('u'));
    assert!(a.status().starts_with("Undid fix"), "{}", a.status());
    assert_eq!(snapshot(tmp.path()), before, "undo restores byte for byte");
    assert_eq!(a.findings().len(), n);
    press(&mut a, KeyCode::Char('u'));
    assert!(a.status().starts_with("Nothing to undo"), "{}", a.status());
    assert_eq!(a.outcome().fixes, 0);
}

#[test]
fn a_file_edited_during_the_preview_is_not_overwritten() {
    let tmp = project();
    let mut a = app(tmp.path(), Lang::En, false);
    to_preview(&mut a);
    let file = tmp.path().join(&a.selected().unwrap().file);
    std::fs::write(&file, "edited meanwhile\n").unwrap();
    press(&mut a, KeyCode::Char('y'));
    assert!(
        a.status().starts_with("Nothing was written"),
        "{}",
        a.status()
    );
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "edited meanwhile\n"
    );
}

/// CL7: the category sidebar on a wide screen, `c` / `C` narrow the list to
/// one category and back, announced on the status line.
#[test]
fn categories_sidebar_and_filter() {
    let tmp = project();
    let mut a = app(tmp.path(), Lang::En, false);
    let all = a.findings().len();
    let screen = render_to_text(&a, 140, 30);
    assert!(screen.contains(" Categories "), "{screen}");
    assert!(screen.contains("> All"), "{screen}");
    assert!(!render_to_text(&a, 100, 30).contains(" Categories "));

    press(&mut a, KeyCode::Char('c'));
    let c = a.filter().expect("a category");
    assert!(a.status().starts_with("Category: "), "{}", a.status());
    let some = a.findings().len();
    assert!(some > 0 && some < all, "{some} of {all}");
    let screen = render_to_text(&a, 140, 30);
    assert!(
        screen.contains(&format!("> {}", c.label().get(Lang::En))),
        "{screen}"
    );
    press(&mut a, KeyCode::Char('C'));
    assert_eq!(a.filter(), None);
    assert_eq!(a.findings().len(), all);
    assert!(a.status().starts_with("All categories"), "{}", a.status());
}

/// CL7: the attacker's path of a finding, in words, in the detail panel.
#[test]
fn attack_path_in_the_detail() {
    let tmp = project();
    let mut a = app(tmp.path(), Lang::Pt, false);
    let with_path = a
        .findings()
        .iter()
        .position(|f| !lockpick_engine::attack_path::get(f).is_empty())
        .expect("the example has an attack path");
    for _ in 0..with_path {
        press(&mut a, KeyCode::Char('n'));
    }
    let screen = render_to_text(&a, 160, 60);
    assert!(screen.contains("Caminho do invasor"), "{screen}");
    assert!(screen.contains("1. entrada"), "{screen}");
    assert!(screen.contains("brecha"), "{screen}");
}

/// CL7: `F` previews every fix with the grade it leads to; `n` writes
/// nothing, `y` writes it all and scans again.
#[test]
fn fix_everything_with_capital_f() {
    let tmp = project();
    let before = snapshot(tmp.path());
    let mut a = app(tmp.path(), Lang::En, false);
    let n = a.findings().len();
    assert_eq!(a.key(key(KeyCode::Char('F'))), Some(Job::PreviewAll));
    press(&mut a, KeyCode::Char('F'));
    assert!(a.previewing(), "{}", a.status());
    assert!(a.status().starts_with("Fix everything:"), "{}", a.status());
    assert!(a.status().contains(" → "), "{}", a.status());
    let screen = render_to_text(&a, 120, 40);
    assert!(screen.contains("Fix everything: grade"), "{screen}");
    press(&mut a, KeyCode::Char('n'));
    assert_eq!(snapshot(tmp.path()), before);

    press(&mut a, KeyCode::Char('F'));
    press(&mut a, KeyCode::Char('y'));
    assert!(!a.previewing());
    assert!(a.findings().len() < n, "{}", a.status());
    assert_ne!(snapshot(tmp.path()), before);
    assert_eq!(a.outcome().fixes, 1);
}
