// SPDX-License-Identifier: AGPL-3.0-only
//! "Can I publish?" (N5) on the example apps: the vulnerable ones get a no
//! with what is missing, the fixed ones a yes.

use lockpick_engine::publish::{can_publish, CheckId, CheckStatus};
use lockpick_engine::{scan, ScanOptions};
use std::path::{Path, PathBuf};

fn example(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name)
}

fn status(name: &str) -> (bool, Vec<(CheckId, CheckStatus)>) {
    let r = scan(&example(name), &ScanOptions::default()).unwrap();
    let c = can_publish(&r);
    for i in &c.items {
        // Every failing item says what is missing and points at the findings.
        assert_eq!(
            i.status == CheckStatus::Fail,
            i.missing.is_some(),
            "{name} {i:?}"
        );
        assert_eq!(
            i.status == CheckStatus::Fail,
            !i.findings.is_empty(),
            "{name} {i:?}"
        );
        for fp in &i.findings {
            assert!(r.findings.iter().any(|f| &f.fingerprint == fp));
        }
        if let Some(m) = &i.missing {
            assert!(!m.en.contains("{n}") && !m.pt.contains("{n}"), "{m:?}");
        }
    }
    (c.ready, c.items.iter().map(|i| (i.id, i.status)).collect())
}

#[test]
fn the_vulnerable_next_app_cannot_go() {
    let (ready, items) = status("next-supabase-vulnerable");
    assert!(!ready);
    assert_eq!(
        items,
        vec![
            (CheckId::NoCritical, CheckStatus::Fail),
            (CheckId::NoBrowserSecret, CheckStatus::Fail),
            (CheckId::EnvNotPublic, CheckStatus::Fail),
            (CheckId::DatabaseLocked, CheckStatus::Fail),
        ]
    );
}

#[test]
fn the_fixed_next_app_can_go() {
    let (ready, items) = status("next-supabase-safe");
    assert!(ready, "{items:?}");
    assert!(
        items.iter().all(|(_, s)| *s == CheckStatus::Pass),
        "{items:?}"
    );
}

#[test]
fn the_firebase_apps() {
    let (ready, items) = status("vite-firebase-vulnerable");
    assert!(!ready);
    assert!(items.contains(&(CheckId::NoCritical, CheckStatus::Fail)));
    assert!(items.contains(&(CheckId::DatabaseLocked, CheckStatus::Fail)));

    let (ready, items) = status("vite-firebase-safe");
    assert!(ready, "{items:?}");
    // Closed Firestore rules: the database item applies, and passes.
    assert!(items.contains(&(CheckId::DatabaseLocked, CheckStatus::Pass)));
}

#[test]
fn an_empty_folder_is_not_a_yes() {
    let dir = tempfile::tempdir().unwrap();
    let r = scan(dir.path(), &ScanOptions::default()).unwrap();
    let c = can_publish(&r);
    assert!(!c.ready);
    assert!(c
        .items
        .iter()
        .all(|i| i.status == CheckStatus::NotApplicable));
    assert_eq!(c.notes.len(), 1);
}
