// SPDX-License-Identifier: AGPL-3.0-only
//! Runs the test cases declared inside every rule file.
//!
//! - each `positive` case must produce at least one finding of its rule;
//! - each `negative` case must produce none.

use lockpick_engine::{builtin_rules, scan, testing, ScanOptions};
use std::fs;

fn write_case(files: &std::collections::BTreeMap<String, String>) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (rel, content) in files {
        let path = dir.path().join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, testing::expand(content)).unwrap();
    }
    dir
}

#[test]
fn every_rule_has_tests_and_translations() {
    let rules = builtin_rules();
    assert!(
        rules.rules.len() >= 20,
        "expected ~20 rules, got {}",
        rules.rules.len()
    );
    for r in &rules.rules {
        assert!(
            !r.rule.tests.positive.is_empty(),
            "{} has no positive test case",
            r.rule.id
        );
        assert!(
            !r.rule.tests.negative.is_empty(),
            "{} has no negative test case",
            r.rule.id
        );
    }
}

#[test]
fn rule_test_cases() {
    let mut failures = Vec::new();
    for r in &builtin_rules().rules {
        let id = &r.rule.id;
        let opts = ScanOptions {
            only_rules: vec![id.clone()],
            ..ScanOptions::new()
        };
        for (i, case) in r.rule.tests.positive.iter().enumerate() {
            let dir = write_case(&case.files);
            let report = scan(dir.path(), &opts).unwrap();
            if !report.findings.iter().any(|f| &f.rule_id == id) {
                failures.push(format!(
                    "{id}: positive case #{i} {:?} produced no finding",
                    case.name.as_deref().unwrap_or("")
                ));
            }
        }
        for (i, case) in r.rule.tests.negative.iter().enumerate() {
            let dir = write_case(&case.files);
            let report = scan(dir.path(), &opts).unwrap();
            let hits: Vec<String> = report
                .findings
                .iter()
                .filter(|f| &f.rule_id == id)
                .map(|f| format!("{}:{}", f.file, f.line))
                .collect();
            if !hits.is_empty() {
                failures.push(format!(
                    "{id}: negative case #{i} {:?} produced findings at {hits:?}",
                    case.name.as_deref().unwrap_or("")
                ));
            }
        }
    }
    assert!(failures.is_empty(), "\n{}\n", failures.join("\n"));
}
