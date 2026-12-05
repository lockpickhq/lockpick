// SPDX-License-Identifier: AGPL-3.0-only
//! The pre-commit hook against real git repositories.

use lockpick_engine::{fix, scan, Lang, ScanOptions};
use lockpick_mcp::hook::{self, Manager, RunOptions};
use std::path::Path;
use std::process::Command;

const SERVICE_ROLE: &str = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJpc3MiOiJzdXBhYmFzZSIsInJlZiI6ImxrcGtkZW1vZXhhbXBsZTAwMDAwIiwicm9sZSI6InNlcnZpY2Vfcm9sZSIsImlhdCI6MTcxNDU2MDAwMCwiZXhwIjoyMDMwMTQwMDAwfQ.TG9ja3BpY2tEZW1vRmFrZVNpZ25hdHVyZU5vdFJlYWw";

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .current_dir(dir)
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.com",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.autocrlf=false",
        ])
        .args(args)
        .output()
        .expect("git on PATH");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    git(dir.path(), &["init", "-q"]);
    std::fs::write(
        dir.path().join("package.json"),
        r#"{ "name": "demo", "dependencies": { "next": "15.0.0", "@supabase/supabase-js": "2.45.0" } }"#,
    )
    .unwrap();
    std::fs::write(dir.path().join("README.md"), "demo\n").unwrap();
    git(dir.path(), &["add", "."]);
    git(dir.path(), &["commit", "-q", "-m", "init"]);
    dir
}

fn opts() -> RunOptions {
    RunOptions {
        lang: Lang::En,
        ..Default::default()
    }
}

#[test]
fn nothing_staged_passes() {
    let dir = repo();
    let out = hook::run(dir.path(), &opts()).unwrap();
    assert!(!out.blocked());
    assert_eq!(out.staged, 0);
    assert_eq!(out.exit_code(), 0);
}

#[test]
fn blocks_a_staged_service_role_key_and_the_returned_fix_unblocks() {
    let dir = repo();
    let env = format!("NEXT_PUBLIC_SUPABASE_URL=https://lkpkdemoexample00000.supabase.co\nNEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY={SERVICE_ROLE}\n");
    std::fs::write(dir.path().join(".env"), env).unwrap();
    std::fs::create_dir(dir.path().join("lib")).unwrap();
    std::fs::write(
        dir.path().join("lib/admin.ts"),
        "import { createClient } from '@supabase/supabase-js'\nexport const admin = createClient(process.env.NEXT_PUBLIC_SUPABASE_URL!, process.env.NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY!)\n",
    )
    .unwrap();
    git(dir.path(), &["add", "."]);

    let out = hook::run(dir.path(), &opts()).unwrap();
    assert!(out.blocked(), "{}", out.render());
    assert_eq!(out.exit_code(), 1);
    let text = out.render();
    assert!(
        text.contains("<lockpick-fix version=\"1\">") && text.contains("</lockpick-fix>"),
        "{text}"
    );
    assert!(
        !text.contains("TG9ja3BpY2tEZW1vRmFrZVNpZ25hdHVyZU5vdFJlYWw"),
        "secret in hook output:\n{text}"
    );
    let fx = out.fix.as_ref().expect("a verified patch");
    assert!(text.contains("apply: lockpick fix --rule "), "{text}");

    // What the agent does with the block: apply the rule's fix, stage it.
    let report = scan(dir.path(), &ScanOptions::new()).unwrap();
    let plan = fix::plan(dir.path(), &report, &fx.rules).unwrap();
    plan.apply(dir.path()).unwrap();
    let mut add = vec!["add", "--"];
    add.extend(fx.files.iter().map(String::as_str));
    git(dir.path(), &add);

    let again = hook::run(dir.path(), &opts()).unwrap();
    let blocking: Vec<_> = again
        .findings
        .iter()
        .filter(|f| fx.rules.contains(&f.rule_id))
        .collect();
    assert!(blocking.is_empty(), "{}", again.render());
}

#[test]
fn only_staged_content_counts() {
    let dir = repo();
    // A hole on disk that is not staged does not block...
    std::fs::write(
        dir.path().join(".env"),
        format!("NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY={SERVICE_ROLE}\n"),
    )
    .unwrap();
    std::fs::write(dir.path().join("notes.md"), "hello\n").unwrap();
    git(dir.path(), &["add", "notes.md"]);
    let out = hook::run(dir.path(), &opts()).unwrap();
    assert!(!out.blocked(), "{}", out.render());

    // ...and the staged version is what is checked, not the file on disk.
    git(dir.path(), &["add", ".env"]);
    std::fs::write(dir.path().join(".env"), "SAFE=1\n").unwrap();
    let out = hook::run(dir.path(), &opts()).unwrap();
    assert!(out.blocked(), "{}", out.render());
    assert!(out.unstaged_changes);
    assert!(out.fix.is_none());
}

#[test]
fn install_is_idempotent_and_uninstall_removes_only_ours() {
    let dir = repo();
    let first = hook::install(dir.path()).unwrap();
    assert_eq!(first.manager, Manager::Git);
    assert!(!first.already);
    let path = first.path.unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("lockpick hook run"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o111 != 0);
    }
    assert!(hook::install(dir.path()).unwrap().already);
    let gone = hook::uninstall(dir.path()).unwrap();
    assert_eq!(gone.paths.len(), 1);
    assert!(!path.exists());

    // A hook someone else wrote is never overwritten or removed.
    std::fs::write(&path, "#!/bin/sh\nnpm test\n").unwrap();
    assert!(hook::install(dir.path()).is_err());
    assert!(hook::uninstall(dir.path()).unwrap().paths.is_empty());
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "#!/bin/sh\nnpm test\n"
    );
}

#[test]
fn husky_gets_a_marked_block() {
    let dir = repo();
    std::fs::create_dir(dir.path().join(".husky")).unwrap();
    std::fs::write(dir.path().join(".husky/pre-commit"), "npm test\n").unwrap();
    let out = hook::install(dir.path()).unwrap();
    assert_eq!(out.manager, Manager::Husky);
    let text = std::fs::read_to_string(dir.path().join(".husky/pre-commit")).unwrap();
    assert!(text.starts_with("npm test\n") && text.contains("lockpick hook run || exit 1"));
    assert!(hook::install(dir.path()).unwrap().already);
    hook::uninstall(dir.path()).unwrap();
    assert_eq!(
        std::fs::read_to_string(dir.path().join(".husky/pre-commit")).unwrap(),
        "npm test\n"
    );
}

#[test]
fn lefthook_gets_a_snippet_and_no_edit() {
    let dir = repo();
    std::fs::write(dir.path().join("lefthook.yml"), "pre-push: {}\n").unwrap();
    let out = hook::install(dir.path()).unwrap();
    assert_eq!(out.manager, Manager::Lefthook);
    assert!(out.snippet.unwrap().contains("lockpick hook run"));
    assert_eq!(
        std::fs::read_to_string(dir.path().join("lefthook.yml")).unwrap(),
        "pre-push: {}\n"
    );
}
