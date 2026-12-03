// SPDX-License-Identifier: AGPL-3.0-only
//! `lockpick ci` (C5) and `lockpick init` (C3), end to end.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn examples() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

fn lockpick(args: &[&str], cwd: &Path, env: &[(&str, &str)]) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_lockpick"));
    c.args(args)
        .current_dir(cwd)
        .env("NO_COLOR", "1")
        .env("LOCKPICK_NO_HISTORY", "1")
        .env("LOCKPICK_LANG", "en");
    for k in [
        "CI",
        "GITHUB_ACTIONS",
        "GITHUB_BASE_REF",
        "GITHUB_STEP_SUMMARY",
        "GITHUB_TOKEN",
        "GITLAB_CI",
        "CI_MERGE_REQUEST_TARGET_BRANCH_NAME",
    ] {
        c.env_remove(k);
    }
    for (k, v) in env {
        c.env(k, v);
    }
    c.output().expect("run lockpick")
}

fn has_git() -> bool {
    Command::new("git").arg("--version").output().is_ok()
}

fn git(dir: &Path, args: &[&str]) {
    let o = Command::new("git")
        .current_dir(dir)
        .args(args)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@t")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@t")
        .output()
        .unwrap();
    assert!(
        o.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&o.stderr)
    );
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

/// A repository whose `main` already has many findings, and a branch
/// `feature` that adds one leaked secret (and moves old code around).
fn repo_with_one_new_secret() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let r = tmp.path();
    copy_dir(&examples().join("next-supabase-vulnerable"), r);
    git(r, &["init", "-q", "-b", "main"]);
    git(r, &["add", "-A"]);
    git(r, &["commit", "-qm", "old findings"]);
    git(r, &["checkout", "-qb", "feature"]);
    std::fs::create_dir_all(r.join("lib")).unwrap();
    // A made-up key, assembled so this file holds no key-shaped literal.
    let key = ["sk", "live", "51Hx9QpZ2kL7mN3vB8cX4dR6tY1wE0aSq"].join("_");
    std::fs::write(
        r.join("lib/pay.ts"),
        format!("export const stripe = \"{key}\";\n"),
    )
    .unwrap();
    git(r, &["add", "-A"]);
    git(r, &["commit", "-qm", "add payments"]);
    tmp
}

fn json(path: &Path) -> serde_json::Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn a_pull_request_fails_only_for_the_secret_it_adds() {
    if !has_git() {
        return;
    }
    let tmp = repo_with_one_new_secret();
    let r = tmp.path();
    let out = tempfile::tempdir().unwrap();
    let new_json = out.path().join("new.json");
    let summary = out.path().join("summary.md");
    let o = lockpick(
        &["ci", "--diff", "main", "--json", new_json.to_str().unwrap()],
        r,
        &[("GITHUB_STEP_SUMMARY", summary.to_str().unwrap())],
    );
    let stdout = String::from_utf8_lossy(&o.stdout);
    assert_eq!(
        o.status.code(),
        Some(1),
        "{stdout}{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let doc = json(&new_json);
    let findings = doc["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0]["file"], "lib/pay.ts");
    assert!(stdout.contains("1 new problem since main"), "{stdout}");

    // The full scan has many more; they are the baseline's.
    let all = lockpick(&["scan", ".", "--json", "--fail-on", "none"], r, &[]);
    let all: serde_json::Value = serde_json::from_slice(&all.stdout).unwrap();
    assert!(all["findings"].as_array().unwrap().len() >= 10);

    let md = std::fs::read_to_string(&summary).unwrap();
    assert!(md.starts_with("<!-- lockpick:ci -->"), "{md}");
    assert!(md.contains("1 new security problem"), "{md}");
    assert!(md.contains("lib/pay.ts"), "{md}");
}

#[test]
fn a_baseline_file_or_ref_works_like_diff() {
    if !has_git() {
        return;
    }
    let tmp = repo_with_one_new_secret();
    let r = tmp.path();
    let out = tempfile::tempdir().unwrap();
    let base = out.path().join("baseline.json");

    // Written on main, used on the branch.
    git(r, &["checkout", "-q", "main"]);
    let o = lockpick(
        &[
            "ci",
            "--write-baseline",
            base.to_str().unwrap(),
            "--fail-on",
            "none",
        ],
        r,
        &[],
    );
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(json(&base)["schema"], "lockpick.baseline.v1");
    git(r, &["checkout", "-q", "feature"]);
    let o = lockpick(&["ci", "--baseline", base.to_str().unwrap()], r, &[]);
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stdout).contains("1 new problem"));

    let o = lockpick(
        &["ci", "--baseline", "main", "--fail-on", "critical"],
        r,
        &[],
    );
    let s = String::from_utf8_lossy(&o.stdout);
    assert!(s.contains("1 new problem since main"), "{s}");

    // Nothing new on main itself.
    git(r, &["checkout", "-q", "main"]);
    let o = lockpick(&["ci", "--baseline", base.to_str().unwrap()], r, &[]);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stdout)
    );
}

#[test]
fn the_pull_request_target_is_the_default_baseline() {
    if !has_git() {
        return;
    }
    let tmp = repo_with_one_new_secret();
    let r = tmp.path();
    // A local "origin/main", as actions/checkout with fetch-depth: 0 leaves it.
    git(r, &["update-ref", "refs/remotes/origin/main", "main"]);
    let env = [("GITHUB_ACTIONS", "true"), ("GITHUB_BASE_REF", "main")];
    let o = lockpick(&["ci"], r, &env);
    let s = String::from_utf8_lossy(&o.stdout);
    assert!(s.contains("1 new problem since origin/main"), "{s}");

    // A shallow checkout without the base: every finding counts, said once.
    let env = [("GITHUB_ACTIONS", "true"), ("GITHUB_BASE_REF", "release")];
    let o = lockpick(&["ci"], r, &env);
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(
        err.contains("origin/release is not in this checkout"),
        "{err}"
    );
}

#[test]
fn a_missing_baseline_is_a_coded_error() {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::write(tmp.path().join("package.json"), "{}").unwrap();
    let o = lockpick(
        &["ci", "--baseline", "no-such-ref-or-file"],
        tmp.path(),
        &[],
    );
    assert_eq!(o.status.code(), Some(2));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("LP-E016"), "{err}");
    let o = lockpick(&["ci", "--diff", "--output=x"], tmp.path(), &[]);
    assert_eq!(o.status.code(), Some(2));
}

#[test]
fn init_writes_the_right_config_and_is_idempotent() {
    type Case<'a> = (&'a str, &'a [(&'a str, &'a str)], &'a str);
    let cases: [Case; 4] = [
        ("next", &[], "Next.js, Supabase"),
        ("vite", &[], "Vite"),
        (
            "expo",
            &[(
                "package.json",
                r#"{"dependencies":{"expo":"51","@supabase/supabase-js":"2"}}"#,
            )],
            "Expo, Supabase",
        ),
        (
            "worker",
            &[("wrangler.toml", "name = \"w\"\n")],
            "Cloudflare",
        ),
    ];
    for (name, files, want) in cases {
        let tmp = tempfile::tempdir().unwrap();
        let r = tmp.path();
        match name {
            "next" => copy_dir(&examples().join("next-supabase-vulnerable"), r),
            "vite" => copy_dir(&examples().join("vite-firebase-vulnerable"), r),
            _ => {
                for (rel, text) in files {
                    std::fs::write(r.join(rel), text).unwrap();
                }
            }
        }
        let o = lockpick(&["init", "--yes"], r, &[]);
        assert_eq!(
            o.status.code(),
            Some(0),
            "{name}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        let toml = std::fs::read_to_string(r.join("lockpick.toml")).unwrap();
        assert!(
            toml.contains(&format!("Detected: {want}")),
            "{name}: {toml}"
        );
        assert!(r.join(".lockpickignore").is_file());
        assert!(r.join(".github/workflows/lockpick.yml").is_file());
        // The config it wrote loads.
        let o = lockpick(&["scan", ".", "--fail-on", "none"], r, &[]);
        assert_eq!(
            o.status.code(),
            Some(0),
            "{name}: {}",
            String::from_utf8_lossy(&o.stderr)
        );

        let before: Vec<Vec<u8>> = [
            "lockpick.toml",
            ".lockpickignore",
            ".github/workflows/lockpick.yml",
        ]
        .iter()
        .map(|f| std::fs::read(r.join(f)).unwrap())
        .collect();
        let o = lockpick(&["init", "--yes"], r, &[]);
        assert_eq!(o.status.code(), Some(0));
        assert!(String::from_utf8_lossy(&o.stdout).contains("already there"));
        let after: Vec<Vec<u8>> = [
            "lockpick.toml",
            ".lockpickignore",
            ".github/workflows/lockpick.yml",
        ]
        .iter()
        .map(|f| std::fs::read(r.join(f)).unwrap())
        .collect();
        assert_eq!(before, after, "{name}: init is not idempotent");
    }
}

#[test]
fn staged_checks_only_what_is_about_to_be_committed() {
    if !has_git() {
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let r = tmp.path();
    copy_dir(&examples().join("next-supabase-vulnerable"), r);
    git(r, &["init", "-q", "-b", "main"]);
    git(r, &["add", "-A"]);
    git(r, &["commit", "-qm", "old findings"]);

    // Nothing staged: the old findings do not block.
    let o = lockpick(&["ci", "--staged"], r, &[]);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stdout)
    );

    let key = ["sk", "live", "51Hx9QpZ2kL7mN3vB8cX4dR6tY1wE0aSq"].join("_");
    std::fs::create_dir_all(r.join("lib")).unwrap();
    std::fs::write(
        r.join("lib/pay.ts"),
        format!("export const stripe = \"{key}\";\n"),
    )
    .unwrap();
    git(r, &["add", "lib/pay.ts"]);
    let o = lockpick(&["ci", "--staged"], r, &[]);
    let stdout = String::from_utf8_lossy(&o.stdout);
    assert_eq!(o.status.code(), Some(1), "{stdout}");
    assert!(stdout.contains("lib/pay.ts"), "{stdout}");
    assert!(stdout.contains("<lockpick-fix version=\"1\">"), "{stdout}");
    assert!(!stdout.contains(&key), "secret printed:\n{stdout}");
    // `lockpick hook run` is the same check.
    let o = lockpick(&["hook", "run"], r, &[]);
    assert_eq!(o.status.code(), Some(1));

    // lockpick.toml applies: an ignored path lets the commit through.
    std::fs::write(r.join("lockpick.toml"), "[paths]\nignore = [\"lib/**\"]\n").unwrap();
    let o = lockpick(&["ci", "--staged"], r, &[]);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );

    // --staged is its own mode.
    let o = lockpick(&["ci", "--staged", "--baseline", "main"], r, &[]);
    assert_eq!(o.status.code(), Some(2));
}

#[test]
fn init_installs_the_hook_when_asked() {
    if !has_git() {
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let r = tmp.path();
    copy_dir(&examples().join("next-supabase-safe"), r);
    git(r, &["init", "-q", "-b", "main"]);
    let o = lockpick(&["init", "--yes", "--hook"], r, &[]);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let hook = std::fs::read_to_string(r.join(".git/hooks/pre-commit")).unwrap();
    assert!(hook.contains("lockpick hook run"), "{hook}");
    // Again: idempotent.
    let o = lockpick(&["init", "--yes", "--hook"], r, &[]);
    assert_eq!(o.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&o.stdout).contains("already runs lockpick"));
    // --yes alone never touches git's hooks.
    let o = lockpick(&["hook", "uninstall"], r, &[]);
    assert_eq!(o.status.code(), Some(0));
    assert!(!r.join(".git/hooks/pre-commit").exists());
    let o = lockpick(&["init", "--yes"], r, &[]);
    assert_eq!(o.status.code(), Some(0));
    assert!(!r.join(".git/hooks/pre-commit").exists());
}
