// SPDX-License-Identifier: AGPL-3.0-only
//! Every report ever published as a fixture must keep reading, and pass
//! [`Report::check`]. Add fixtures; never edit or delete one.

use lockpick_report_schema::{Report, Status, StepKind, SCHEMA_ID};
use std::path::Path;

fn fixtures() -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut out: Vec<(String, String)> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .map(|p| {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            (name, std::fs::read_to_string(&p).unwrap())
        })
        .collect();
    out.sort();
    out
}

#[test]
fn every_fixture_reads_and_checks() {
    let all = fixtures();
    assert!(all.len() >= 5);
    for (name, text) in all {
        let r: Report = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
        r.check().unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(r.schema, SCHEMA_ID);
        assert_eq!(r.root, ".", "{name}: fixtures must not hold a real path");
        // Nothing is lost reading and writing a v1 report back.
        let back = serde_json::to_value(&r).unwrap();
        let orig: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(back, orig, "{name}");
    }
}

#[test]
fn a_newer_v1_report_still_reads() {
    let (_, text) = fixtures()
        .into_iter()
        .find(|(n, _)| n == "next-supabase-vulnerable.json")
        .unwrap();
    let mut v: serde_json::Value = serde_json::from_str(&text).unwrap();
    v["future_field"] = serde_json::json!({ "x": 1 });
    v["findings"][0]["category"] = "quantum".into();
    v["findings"][0]["new_detail"] = "y".into();
    v["skipped"] = serde_json::json!([{ "path": "a", "reason": "cosmic-ray" }]);
    v["summary"]["by_severity"]["new_level"] = 0.into();
    v["stats"]["files_skipped"] = 1.into();
    let r: Report = serde_json::from_value(v).unwrap();
    r.check().unwrap();
    assert_eq!(r.status, Status::Ok);
}

#[test]
fn check_catches_counts_that_disagree() {
    let (_, text) = fixtures()
        .into_iter()
        .find(|(n, _)| n == "next-supabase-vulnerable.json")
        .unwrap();
    let good: Report = serde_json::from_str(&text).unwrap();
    let mut r = good.clone();
    r.summary.findings += 1;
    assert!(r.check().is_err());
    let mut r = good.clone();
    r.summary.by_severity.critical += 1;
    r.summary.by_severity.high -= 1;
    assert!(r.check().is_err());
    let mut r = good.clone();
    r.groups.pop();
    assert!(r.check().is_err());
    let mut r = good;
    r.status = Status::Empty;
    assert!(r.check().is_err());
}

/// MT3: `findings[].path` (0.3) is additive. A report with it reads and
/// checks; without it (every report before 0.3) it reads as empty; an
/// unknown step kind or field still reads.
#[test]
fn attack_path_is_additive() {
    let (_, text) = fixtures()
        .into_iter()
        .find(|(n, _)| n == "attack-path.json")
        .unwrap();
    let r: Report = serde_json::from_str(&text).unwrap();
    r.check().unwrap();
    let rls = r
        .findings
        .iter()
        .find(|f| f.rule_id == "LP-SUPA-001")
        .unwrap();
    let kinds: Vec<StepKind> = rls.path.iter().map(|s| s.kind).collect();
    assert_eq!(
        kinds,
        [StepKind::Entry, StepKind::Weakness, StepKind::Impact]
    );
    assert_eq!(
        rls.path[1].finding.as_deref(),
        Some(rls.fingerprint.as_str())
    );
    assert!(r.findings.iter().any(|f| f.path.is_empty()));

    // The same report as an older reader wrote it: no `path` anywhere.
    let mut v: serde_json::Value = serde_json::from_str(&text).unwrap();
    for f in v["findings"].as_array_mut().unwrap() {
        f.as_object_mut().unwrap().remove("path");
    }
    let old: Report = serde_json::from_value(v.clone()).unwrap();
    old.check().unwrap();
    assert!(old.findings.iter().all(|f| f.path.is_empty()));
    assert_eq!(serde_json::to_value(&old).unwrap(), v);

    // A newer step still reads.
    let mut v: serde_json::Value = serde_json::from_str(&text).unwrap();
    let i = r
        .findings
        .iter()
        .position(|f| f.rule_id == "LP-SUPA-001")
        .unwrap();
    v["findings"][i]["path"][0]["kind"] = "pivot".into();
    v["findings"][i]["path"][0]["new_detail"] = 1.into();
    let newer: Report = serde_json::from_value(v).unwrap();
    assert_eq!(newer.findings[i].path[0].kind, StepKind::Other);

    // A step on line 0 is refused.
    let mut bad = r.clone();
    bad.findings[i].path[1].line = Some(0);
    assert!(bad.check().is_err());
}
