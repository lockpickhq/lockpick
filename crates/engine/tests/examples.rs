// SPDX-License-Identifier: AGPL-3.0-only
//! The example apps: vulnerable ones must trigger exactly the expected
//! rules, fixed ones must be clean (zero false positives), and the automatic
//! fixes must close what they claim to close.

use lockpick_engine::{fix, scan, Report, ScanOptions};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Instant;

fn example(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name)
}

fn opts() -> ScanOptions {
    // Same result with or without git; without keeps the test hermetic.
    ScanOptions::default()
}

fn rule_ids(r: &Report) -> BTreeSet<String> {
    r.findings.iter().map(|f| f.rule_id.clone()).collect()
}

fn set(ids: &[&str]) -> BTreeSet<String> {
    ids.iter().map(|s| s.to_string()).collect()
}

#[test]
fn safe_examples_have_no_findings() {
    for name in ["next-supabase-safe", "vite-firebase-safe"] {
        let r = scan(&example(name), &opts()).unwrap();
        let found: Vec<String> = r
            .findings
            .iter()
            .map(|f| format!("{} {}:{}", f.rule_id, f.file, f.line))
            .collect();
        assert!(found.is_empty(), "{name}: false positives {found:#?}");
    }
}

#[test]
fn next_supabase_vulnerable() {
    let r = scan(&example("next-supabase-vulnerable"), &opts()).unwrap();
    assert_eq!(
        rule_ids(&r),
        set(&[
            "LP-API-001",
            "LP-API-002",
            "LP-CFG-001",
            "LP-CFG-002",
            "LP-CFG-003",
            "LP-DEP-001",
            "LP-SEC-001",
            "LP-SEC-002",
            "LP-SEC-008",
            "LP-SEC-009",
            "LP-SEC-010",
            "LP-STRIPE-001",
            "LP-SUPA-001",
            "LP-SUPA-002",
            "LP-SUPA-003",
            "LP-SUPA-004",
        ])
    );
    // The proof for the open table names the table and the shipped anon key.
    let rls = r
        .findings
        .iter()
        .find(|f| f.rule_id == "LP-SUPA-001")
        .unwrap();
    assert_eq!(rls.meta["table"], "orders");
    let proof = &rls.evidence.as_ref().unwrap().en;
    assert!(proof.contains("lib/supabase.ts:5"), "{proof}");
    assert!(proof.contains("https://lkpkdemoexample00000.supabase.co/rest/v1/orders?select=*"));
    // Secrets are never printed in full.
    for f in &r.findings {
        for l in &f.snippet {
            assert!(
                !l.text
                    .contains("TG9ja3BpY2tEZW1vRmFrZVNpZ25hdHVyZU5vdFJlYWw"),
                "{}: {}",
                f.rule_id,
                l.text
            );
        }
    }
}

/// DK2: every critical finding of the example the desktop app ships has an
/// attacker's path, with the hole at the finding itself.
#[test]
fn every_critical_of_the_example_has_a_path() {
    use lockpick_engine::attack_path::{self, StepKind};
    let r = scan(&example("next-supabase-vulnerable"), &opts()).unwrap();
    let rules = lockpick_engine::builtin_rules();
    let mut seen = 0;
    for f in r
        .findings
        .iter()
        .filter(|f| f.severity == lockpick_engine::Severity::Critical)
    {
        let steps = attack_path::of(f, rules.get(&f.rule_id).map(|c| &c.rule));
        let at = format!("{} {}:{}", f.rule_id, f.file, f.line);
        assert!(steps.len() >= 3, "{at}: no path");
        assert_eq!(steps[0].kind, StepKind::Entry, "{at}");
        assert_eq!(steps.last().unwrap().kind, StepKind::Impact, "{at}");
        assert!(steps.iter().any(|s| s.kind == StepKind::Weakness && s.file.as_deref() == Some(f.file.as_str())), "{at}: the hole is not the finding");
        seen += 1;
    }
    assert!(seen >= 5, "only {seen} critical findings");
}

#[test]
fn vite_firebase_vulnerable() {
    let r = scan(&example("vite-firebase-vulnerable"), &opts()).unwrap();
    assert_eq!(
        rule_ids(&r),
        set(&[
            "LP-AI-002",
            "LP-CFG-001",
            "LP-CFG-003",
            "LP-DEP-001",
            "LP-FB-001",
            "LP-FB-002",
            "LP-FB-003",
            "LP-SEC-004",
            "LP-SEC-010",
        ])
    );
    // The OpenAI key in a VITE_ variable comes with what it can cost.
    let ai = r
        .findings
        .iter()
        .find(|f| f.rule_id == "LP-AI-002")
        .unwrap();
    assert!(ai.evidence.as_ref().unwrap().en.contains("US$ 144 an hour"));
    assert_eq!(ai.meta["cost_usd_per_day"], "3456");
    // The key inside the built bundle is reported as shipped to browsers.
    let bundle = r
        .findings
        .iter()
        .find(|f| f.rule_id == "LP-SEC-004" && f.file.starts_with("dist/"))
        .expect("key in dist/ bundle");
    assert!(bundle.client_exposed);
}

/// Copies an example to a temp folder so fixes can be applied for real.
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

#[test]
fn fixes_close_what_they_claim() {
    for (name, expected) in [
        (
            "next-supabase-vulnerable",
            &["LP-SEC-002", "LP-SEC-009", "LP-STRIPE-001", "LP-SUPA-001"][..],
        ),
        ("vite-firebase-vulnerable", &["LP-AI-002"][..]),
    ] {
        let dir = copy_example(name);
        let before = scan(dir.path(), &opts()).unwrap();
        let plan = fix::plan(dir.path(), &before, &[]).unwrap();
        let touched: BTreeSet<String> = plan
            .patches
            .iter()
            .flat_map(|p| p.rules.iter().cloned())
            .collect();
        assert_eq!(touched, set(expected), "{name}");

        // S2: the diffs a screen gets hold none of the keys the plan moves
        // (a key found by a rule is in the plan's list).
        for p in &plan.patches {
            let shown = p.diff_masked(&plan.secrets);
            for s in &plan.secrets {
                assert!(
                    !shown.contains(s.as_str()),
                    "{name}: {} shows a secret",
                    p.file
                );
            }
        }
        if name == "next-supabase-vulnerable" {
            assert!(!plan.secrets.is_empty(), "{name}: no secret listed");
        }

        // Proof without writing: overlay re-scan.
        let v = fix::verify(dir.path(), &before, &plan, &opts()).unwrap();
        for (rule, b, a) in &v.per_rule {
            assert!(*b > 0 && *a == 0, "{name}: {rule} went {b} -> {a}");
        }

        // Same result after writing to disk.
        plan.apply(dir.path()).unwrap();
        let after = scan(dir.path(), &opts()).unwrap();
        for rule in expected {
            assert!(
                !after.findings.iter().any(|f| &f.rule_id == rule),
                "{name}: {rule} still open on disk"
            );
        }
        assert_eq!(after.findings.len(), v.after.findings.len());

        // Running fix again has nothing left to do for these rules.
        let only: Vec<String> = expected.iter().map(|s| s.to_string()).collect();
        let again = fix::plan(dir.path(), &after, &only).unwrap();
        assert!(
            again.is_empty(),
            "{name}: second run still patches {:?}",
            again.patches.iter().map(|p| &p.file).collect::<Vec<_>>()
        );
    }
}

#[test]
fn fixed_webhook_still_parses() {
    let dir = copy_example("next-supabase-vulnerable");
    let before = scan(dir.path(), &opts()).unwrap();
    let plan = fix::plan(dir.path(), &before, &["LP-STRIPE-001".into()]).unwrap();
    let route = plan
        .patches
        .iter()
        .find(|p| p.file == "app/api/webhooks/stripe/route.ts")
        .unwrap();
    let tree =
        lockpick_engine::lang::parse(lockpick_engine::lang::Grammar::TypeScript, &route.after)
            .unwrap();
    assert!(!tree.root_node().has_error(), "{}", route.after);
}

/// A "medium" project: ~2,000 source files plus a 1 MB bundle.
/// Run with `cargo test --release -p lockpick-engine -- --ignored`.
#[test]
#[ignore]
fn medium_project_under_five_seconds() {
    let dir = copy_example("next-supabase-vulnerable");
    let padding = "// padding line to make files realistic\n".repeat(60);
    for i in 0..2000 {
        let sub = dir.path().join(format!("app/feature{}/", i % 50));
        std::fs::create_dir_all(&sub).unwrap();
        let body = format!(
            "\"use client\";\nimport {{ useState }} from \"react\";\n\nexport default function C{i}() {{\n  const [n, setN] = useState(0);\n  return <button onClick={{() => setN(n + 1)}}>{{n}}</button>;\n}}\n{padding}"
        );
        std::fs::write(sub.join(format!("component{i}.tsx")), body).unwrap();
    }
    std::fs::create_dir_all(dir.path().join(".next/static/chunks")).unwrap();
    std::fs::write(
        dir.path().join(".next/static/chunks/main.js"),
        "var a=1;".repeat(130_000),
    )
    .unwrap();
    let t = Instant::now();
    let r = scan(dir.path(), &opts()).unwrap();
    let elapsed = t.elapsed();
    eprintln!("scanned {} files in {elapsed:?}", r.files_scanned);
    assert!(r.files_scanned > 2000);
    assert!(elapsed.as_secs_f64() < 5.0, "took {elapsed:?}");
}
