// SPDX-License-Identifier: AGPL-3.0-only
//! Regression tests for the fixers (v0.1.1 audit, A2, M1, M3): each one
//! replays the attack against a hostile project folder.

use lockpick_engine::project::{LoadOptions, Project};
use lockpick_engine::{fix, safe_fs, scan, ScanOptions};
use std::path::Path;

const OPEN_TABLE: &str = "create table public.orders (\n  id bigint primary key,\n  user_id uuid not null references auth.users,\n  total integer\n);\n";

/// A project whose newest migration makes the RLS fixer's file name
/// predictable (`<latest + 1>_lockpick_enable_rls.sql`).
fn rls_project(dir: &Path) -> String {
    let mig = dir.join("supabase/migrations");
    std::fs::create_dir_all(&mig).unwrap();
    std::fs::write(mig.join("99999999999999_init.sql"), OPEN_TABLE).unwrap();
    "supabase/migrations/100000000000000_lockpick_enable_rls.sql".to_string()
}

fn plan_rls(dir: &Path) -> fix::FixPlan {
    let before = scan(dir, &ScanOptions::new()).unwrap();
    fix::plan(dir, &before, &["LP-SUPA-001".to_string()]).unwrap()
}

#[cfg(unix)]
fn symlink_file(target: &Path, link: &Path) -> bool {
    std::os::unix::fs::symlink(target, link).is_ok()
}

#[cfg(windows)]
fn symlink_file(target: &Path, link: &Path) -> bool {
    // Needs Developer Mode or admin rights on Windows.
    std::os::windows::fs::symlink_file(target, link).is_ok()
}

#[cfg(unix)]
fn link_dir(target: &Path, link: &Path) -> bool {
    std::os::unix::fs::symlink(target, link).is_ok()
}

#[cfg(windows)]
fn link_dir(target: &Path, link: &Path) -> bool {
    // A junction: no special rights needed, so it is what an attacker would ship.
    std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .output()
        .is_ok_and(|o| o.status.success())
}

/// A2: a symlink planted where the fixer writes must not redirect the write.
#[test]
fn a2_fix_does_not_follow_a_planted_symlink() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("app");
    let victim = tmp.path().join("victim-bashrc");
    std::fs::write(&victim, "# my shell profile\n").unwrap();
    let target = rls_project(&dir);
    if !symlink_file(&victim, &dir.join(&target)) {
        eprintln!("cannot create symlinks here: skipping");
        return;
    }
    let plan = plan_rls(&dir);
    assert!(
        plan.patches.iter().any(|p| p.file == target),
        "the attack needs the fixer to pick the planted name"
    );
    let err = plan.apply(&dir).unwrap_err();
    assert!(format!("{err:#}").contains("symlink"), "{err:#}");
    assert!(plan.apply_with_backup(&dir).is_err());
    assert_eq!(
        std::fs::read_to_string(&victim).unwrap(),
        "# my shell profile\n"
    );
}

/// A2: a symlink or junction in a parent folder must not redirect the write.
#[test]
fn a2_fix_does_not_write_through_a_linked_folder() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("app");
    let outside = tmp.path().join("outside");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    if !link_dir(&outside, &dir.join("linked")) {
        eprintln!("cannot create links here: skipping");
        return;
    }
    assert!(safe_fs::write(&dir, "linked/.bashrc", "evil").is_err());
    assert!(safe_fs::write(&dir, "linked/new/x.sql", "evil").is_err());
    assert!(safe_fs::read(&dir, "linked/x").is_err());
    assert!(safe_fs::write(&dir, "../outside/x", "evil").is_err());
    assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 0);
}

/// A2: a hard link is replaced, not written through (temp file + rename).
#[test]
fn a2_write_replaces_hard_links_instead_of_writing_through() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("app");
    std::fs::create_dir_all(&dir).unwrap();
    let victim = tmp.path().join("victim");
    std::fs::write(&victim, "keep").unwrap();
    if std::fs::hard_link(&victim, dir.join(".env.example")).is_err() {
        return;
    }
    safe_fs::write(&dir, ".env.example", "A=\n").unwrap();
    assert_eq!(std::fs::read_to_string(&victim).unwrap(), "keep");
    assert_eq!(
        std::fs::read_to_string(dir.join(".env.example")).unwrap(),
        "A=\n"
    );
}

/// M1: hostile table names never reach the generated SQL.
#[test]
fn m1_rls_migration_rejects_hostile_identifiers() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("app");
    rls_project(&dir);
    let before = scan(&dir, &ScanOptions::new()).unwrap();
    let fp = before
        .findings
        .iter()
        .find(|f| f.rule_id == "LP-SUPA-001")
        .expect("open table found")
        .fingerprint
        .clone();
    for (key, value) in [
        ("table", "orders\"; drop table users; --"),
        ("table", "orders\n); drop table users; --"),
        ("owner_column", "user_id\n); drop table users; --"),
        ("schema", "public\r\ndrop table users"),
    ] {
        let mut b = before.clone();
        b.findings
            .iter_mut()
            .find(|x| x.fingerprint == fp)
            .unwrap()
            .meta
            .insert(key.to_string(), value.to_string());
        let plan = fix::plan(&dir, &b, &["LP-SUPA-001".to_string()]).unwrap();
        for p in &plan.patches {
            assert!(!p.after.contains("drop table"), "{key}: {}", p.after);
        }
        assert!(plan.patches.is_empty(), "{key}: no migration for it");
        assert!(!plan.notes.is_empty(), "{key}: tells the user why");
    }
    // A normal name still gets its migration, with only quoted identifiers.
    let plan = fix::plan(&dir, &before, &["LP-SUPA-001".to_string()]).unwrap();
    let sql = &plan.patches[0].after;
    assert!(sql.contains("alter table public.orders enable row level security;"));
    assert!(sql.contains("create policy \"orders_owner_select\" on public.orders"));
}

/// M3: `apply_with_backup` keeps the backup out of git, and `undo` restores it.
#[test]
fn m3_backup_and_undo() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("app");
    let target = rls_project(&dir);
    let plan = plan_rls(&dir);
    let id = plan.apply_with_backup(&dir).unwrap();
    assert!(dir.join(&target).exists());
    assert_eq!(
        std::fs::read_to_string(dir.join(".lockpick/.gitignore")).unwrap(),
        "*\n"
    );
    assert!(dir.join(format!("{}/{id}.json", fix::BACKUP_DIR)).exists());
    // Backups are never scanned (they hold the original files, secrets included).
    let p = Project::load(&dir, &LoadOptions::default()).unwrap();
    assert!(p.files.iter().all(|f| !f.rel.starts_with(".lockpick/")));

    let (undone, files) = fix::undo(&dir).unwrap().unwrap();
    assert_eq!(undone, id);
    assert_eq!(files, vec![target.clone()]);
    assert!(!dir.join(&target).exists());
    assert!(fix::undo(&dir).unwrap().is_none());

    // Undo refuses to overwrite edits made after the fix.
    let plan = plan_rls(&dir);
    plan.apply_with_backup(&dir).unwrap();
    std::fs::write(dir.join(&target), "-- edited by hand\n").unwrap();
    assert!(fix::undo(&dir).is_err());
    assert_eq!(
        std::fs::read_to_string(dir.join(&target)).unwrap(),
        "-- edited by hand\n"
    );
}

/// A plan made from an older version of a file is refused.
#[test]
fn apply_refuses_a_stale_plan() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("app");
    let target = rls_project(&dir);
    let plan = plan_rls(&dir);
    std::fs::write(dir.join(&target), "-- someone else\n").unwrap();
    assert!(plan.apply(&dir).is_err());
    assert_eq!(
        std::fs::read_to_string(dir.join(&target)).unwrap(),
        "-- someone else\n"
    );
}

/// Fixers keep the original file's CRLF line endings and BOM.
#[test]
fn fix_keeps_crlf_and_bom() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let route = "app/api/webhooks/stripe/route.ts";
    std::fs::create_dir_all(dir.join("app/api/webhooks/stripe")).unwrap();
    std::fs::write(
        dir.join("package.json"),
        "{\"dependencies\":{\"stripe\":\"14.10.0\"}}\n",
    )
    .unwrap();
    std::fs::write(dir.join(".env.example"), "STRIPE_SECRET_KEY=\r\n").unwrap();
    let src = "\u{feff}import { NextResponse } from \"next/server\";\r\n\r\nexport async function POST(req: Request) {\r\n  const event = await req.json();\r\n  if (event.type === \"checkout.session.completed\") {}\r\n  return NextResponse.json({ ok: true });\r\n}\r\n";
    std::fs::write(dir.join(route), src).unwrap();

    let before = scan(dir, &ScanOptions::new()).unwrap();
    let plan = fix::plan(dir, &before, &["LP-STRIPE-001".to_string()]).unwrap();
    assert_eq!(plan.patches.len(), 2, "route + .env.example");
    plan.apply(dir).unwrap();
    for rel in [route, ".env.example"] {
        let text = std::fs::read_to_string(dir.join(rel)).unwrap();
        let bare_lf = text.replace("\r\n", "").contains('\n');
        assert!(!bare_lf, "{rel} has LF lines mixed with CRLF:\n{text:?}");
    }
    let text = std::fs::read_to_string(dir.join(route)).unwrap();
    assert!(text.starts_with('\u{feff}'));
    assert_eq!(text.matches('\u{feff}').count(), 1);
    assert!(text.contains("constructEvent"));
    assert_eq!(
        std::fs::read_to_string(dir.join(".env.example")).unwrap(),
        "STRIPE_SECRET_KEY=\r\nSTRIPE_WEBHOOK_SECRET=\r\n"
    );
}
