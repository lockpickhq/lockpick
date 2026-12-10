// SPDX-License-Identifier: AGPL-3.0-only
//! The false-positive corpus (`tests/corpus/clean`): small, realistic
//! projects with no real vulnerability, most of them reduced from findings
//! that turned out wrong on real apps. Every one must scan clean.

use lockpick_engine::{scan, testing, ScanOptions};
use std::path::{Path, PathBuf};

fn corpus() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/clean")
}

/// Copies a case to a temporary folder, expanding fixture placeholders.
fn materialize(src: &Path, dst: &Path) {
    for entry in std::fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let to = dst.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            std::fs::create_dir_all(&to).unwrap();
            materialize(&entry.path(), &to);
        } else {
            let text = std::fs::read_to_string(entry.path()).unwrap();
            std::fs::write(&to, testing::expand(&text)).unwrap();
        }
    }
}

#[test]
fn clean_corpus_has_no_findings() {
    let mut cases: Vec<PathBuf> = std::fs::read_dir(corpus())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_dir())
        .collect();
    cases.sort();
    assert!(cases.len() >= 5, "corpus is missing: {cases:?}");
    let mut failures = Vec::new();
    for case in &cases {
        let tmp = tempfile::tempdir().unwrap();
        materialize(case, tmp.path());
        let report = scan(tmp.path(), &ScanOptions::default()).unwrap();
        let name = case.file_name().unwrap().to_string_lossy();
        assert!(report.files_scanned >= 4, "{name}: nothing was scanned");
        for f in &report.findings {
            failures.push(format!("{name}: {} {}:{}", f.rule_id, f.file, f.line));
        }
    }
    assert!(
        failures.is_empty(),
        "false positives:\n{}",
        failures.join("\n")
    );
}
