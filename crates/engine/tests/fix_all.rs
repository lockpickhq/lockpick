// SPDX-License-Identifier: AGPL-3.0-only
//! "Fix everything" (MT7): the plan for the vulnerable example has no
//! conflict, and the score it predicts is the score the project gets once
//! the plan is written.

use lockpick_engine::fix::{self, ApplyOptions, Selection};
use lockpick_engine::{scan, Report, ScanOptions};
use std::path::{Path, PathBuf};

fn example(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name)
}

fn copy_example(name: &str) -> tempfile::TempDir {
    fn copy(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for e in std::fs::read_dir(from).unwrap() {
            let e = e.unwrap();
            let target = to.join(e.file_name());
            if e.file_type().unwrap().is_dir() {
                copy(&e.path(), &target);
            } else {
                std::fs::copy(e.path(), target).unwrap();
            }
        }
    }
    let dir = tempfile::tempdir().unwrap();
    copy(&example(name), dir.path());
    dir
}

fn opts() -> ScanOptions {
    ScanOptions::default()
}

#[test]
fn the_predicted_score_is_the_real_one() {
    for name in ["next-supabase-vulnerable", "vite-firebase-vulnerable"] {
        let dir = copy_example(name);
        let before = scan(dir.path(), &opts()).unwrap();
        let all = fix::plan_all(dir.path(), &before, &opts(), &|_| {}).unwrap();
        assert_eq!(all.plan.conflicts, vec![], "{name}");
        assert!(all.ready(), "{name}: {all:#?}");
        assert!(all.introduced.is_empty() && all.still_open.is_empty());
        assert_eq!(all.before, before.scorecard());
        // The overall score is capped by the worst category, which may be
        // one with no automatic fix: compare category by category.
        assert!(all.predicted.overall >= all.before.overall, "{name}");
        let pairs = all.before.categories.iter().zip(&all.predicted.categories);
        assert!(pairs.clone().all(|(b, p)| p.tenths >= b.tenths), "{name}");
        assert!(pairs.clone().any(|(b, p)| p.tenths > b.tenths), "{name}");
        // Every finding is either closed or left for the user.
        assert_eq!(
            all.closed.len() + all.manual.len(),
            before.findings.len(),
            "{name}"
        );

        // Written as the desktop writes it: one transaction, approved token.
        let token = all.plan.token();
        let o = ApplyOptions {
            expected_token: Some(token),
            ..Default::default()
        };
        all.plan.apply_tx(dir.path(), &o, &|_| {}).unwrap();
        let real = scan(dir.path(), &opts()).unwrap();
        assert_eq!(real.scorecard(), all.predicted, "{name}");
        let fps = |r: &Report| -> Vec<String> {
            r.findings.iter().map(|f| f.fingerprint.clone()).collect()
        };
        assert_eq!(fps(&real), fps(&all.after), "{name}");

        // Nothing left to fix automatically.
        let again = fix::plan_all(dir.path(), &real, &opts(), &|_| {}).unwrap();
        assert!(again.plan.is_empty(), "{name}");
        assert!(!again.ready());
        assert_eq!(again.predicted, again.before);
    }
}

/// Rejecting findings is a new selection, planned and predicted on its own.
#[test]
fn a_rejected_finding_stays_out_of_the_plan_and_the_prediction() {
    let dir = copy_example("next-supabase-vulnerable");
    let before = scan(dir.path(), &opts()).unwrap();
    let all = fix::plan_all(dir.path(), &before, &opts(), &|_| {}).unwrap();
    let rls = before
        .findings
        .iter()
        .find(|f| f.rule_id == "LP-SUPA-001")
        .unwrap();
    assert!(all.closed.contains(&rls.fingerprint));
    let sel = Selection {
        rules: Vec::new(),
        fingerprints: all
            .plan
            .targeted
            .iter()
            .filter(|fp| **fp != rls.fingerprint)
            .cloned()
            .collect(),
    };
    let part = fix::plan_all_selection(dir.path(), &before, &sel, &opts(), &|_| {}).unwrap();
    assert!(part.ready());
    assert!(part.manual.contains(&rls.fingerprint));
    assert!(!part.plan.targeted.contains(&rls.fingerprint));
    // The table stays open: the data score predicted is lower.
    let data = |c: &lockpick_engine::model::Scorecard| {
        c.category(lockpick_engine::model::Category::Data)
            .unwrap()
            .tenths
    };
    assert!(data(&part.predicted) < data(&all.predicted));
    part.plan.apply(dir.path()).unwrap();
    let real = scan(dir.path(), &opts()).unwrap();
    assert_eq!(real.scorecard(), part.predicted);
}

/// The caller's filter (`lockpick.toml` ignores) applies to the re-scan,
/// so an ignored finding is neither predicted nor counted as new.
#[test]
fn the_prediction_goes_through_the_callers_filter() {
    let dir = copy_example("next-supabase-vulnerable");
    let refine = |r: &mut Report| r.findings.retain(|f| f.rule_id != "LP-CFG-001");
    let mut before = scan(dir.path(), &opts()).unwrap();
    refine(&mut before);
    let all = fix::plan_all(dir.path(), &before, &opts(), &refine).unwrap();
    assert!(all.ready(), "{:?}", all.introduced);
    assert!(!all.after.findings.iter().any(|f| f.rule_id == "LP-CFG-001"));
    let unfiltered = fix::plan_all(dir.path(), &before, &opts(), &|_| {}).unwrap();
    assert!(!unfiltered.introduced.is_empty());
    assert!(!unfiltered.ready());
}
