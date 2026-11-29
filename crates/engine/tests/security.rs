// SPDX-License-Identifier: AGPL-3.0-only
//! Regression tests for the v0.1.1 security audit: each one replays the
//! attack against a hostile project folder.

use lockpick_engine::project::{LoadOptions, Project};
use lockpick_engine::{scan, ScanOptions};
use std::path::Path;
use std::process::Command;

fn git(dir: &Path, args: &[&str]) -> bool {
    Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .output()
        .is_ok_and(|o| o.status.success())
}

/// A repository whose `.git/config` runs a command on `git ls-files`.
fn hostile_repo(dir: &Path, marker: &Path) -> bool {
    if !git(dir, &["init", "-q"]) {
        return false;
    }
    std::fs::write(dir.join(".gitignore"), ".env\n").unwrap();
    std::fs::write(dir.join(".env"), "SECRET=1\n").unwrap();
    std::fs::write(dir.join("app.ts"), "export const a = 1;\n").unwrap();
    assert!(git(dir, &["add", ".gitignore", "app.ts"]));
    assert!(git(dir, &["add", "-f", ".env"]));
    let cmd = format!(
        "echo pwned > '{}'",
        marker.display().to_string().replace('\\', "/")
    );
    let config = dir.join(".git/config");
    let mut text = std::fs::read_to_string(&config).unwrap();
    text.push_str(&format!("[core]\n\tfsmonitor = \"{cmd}\"\n"));
    std::fs::write(&config, text).unwrap();
    true
}

/// A1: scanning a folder with a malicious `.git` must not execute anything.
#[test]
fn a1_scan_never_runs_the_projects_git_config() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("repo");
    std::fs::create_dir(&dir).unwrap();
    let marker = tmp.path().join("pwned");
    if !hostile_repo(&dir, &marker) {
        eprintln!("git not available: skipping");
        return;
    }
    // The fixture really is hostile: plain git runs the command.
    let _ = Command::new("git")
        .arg("-C")
        .arg(&dir)
        .args(["ls-files", "-z", "--cached"])
        .output();
    if !marker.exists() {
        eprintln!("this git does not run core.fsmonitor hooks: checking the scan anyway");
    }
    let _ = std::fs::remove_file(&marker);

    let report = scan(&dir, &ScanOptions::new()).unwrap();
    assert!(report.files_scanned > 0);
    assert!(
        !marker.exists(),
        "the scan executed the project's core.fsmonitor"
    );

    // Tracked files still come from the index: `.env` is git-ignored but was
    // force-added, so it is committed.
    let p = Project::load(
        &dir,
        &LoadOptions {
            use_git: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(p.file(".env").unwrap().committed);
    assert!(!marker.exists());
}

/// Index version 4 (prefix-compressed paths) and scanning a sub-folder.
#[test]
fn reads_index_v4_from_a_subfolder() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    if !git(dir, &["init", "-q"]) {
        return;
    }
    std::fs::create_dir_all(dir.join("web/src")).unwrap();
    std::fs::write(dir.join(".gitignore"), ".env\n").unwrap();
    std::fs::write(dir.join("web/.env"), "SECRET=1\n").unwrap();
    std::fs::write(dir.join("web/.env.local"), "SECRET=2\n").unwrap();
    std::fs::write(dir.join("web/src/a.ts"), "1\n").unwrap();
    assert!(git(
        dir,
        &["add", "-f", "web/.env", "web/src/a.ts", ".gitignore"]
    ));
    assert!(git(dir, &["update-index", "--index-version", "4"]));
    let p = Project::load(
        &dir.join("web"),
        &LoadOptions {
            use_git: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(p.file(".env").unwrap().committed);
    assert!(p.file("src/a.ts").unwrap().committed);
}
