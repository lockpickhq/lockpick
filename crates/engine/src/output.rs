// SPDX-License-Identifier: AGPL-3.0-only
//! Machine-readable reports: the Lockpick report (`lockpick.report.v1`) and
//! SARIF 2.1.0.

use crate::i18n::Lang;
use crate::model::{Category, Confidence, Finding, Report, Severity, SkipReason};
use crate::rule::RuleSet;
use lockpick_report_schema as schema;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

/// Full title of a finding: rule title plus the finding's own message.
pub fn finding_title(rules: &RuleSet, f: &Finding, lang: Lang) -> String {
    let base = rules
        .get(&f.rule_id)
        .map(|r| r.rule.title.get(lang).to_string())
        .unwrap_or_else(|| f.rule_id.clone());
    match &f.message {
        Some(m) => format!("{base}: {}", m.get(lang)),
        None => base,
    }
}

/// Digest of a rule set for `tool.rules`: the build-time digest for the
/// bundled rules, else the same kind of hash over the rules given.
fn rules_digest(rules: &RuleSet) -> String {
    if std::ptr::eq(rules, crate::rule::builtin_rules()) {
        return crate::rule::builtin_rules_digest().to_string();
    }
    let specs: Vec<&crate::Rule> = rules.rules.iter().map(|r| &r.rule).collect();
    let json = serde_json::to_string(&specs).unwrap_or_default();
    Sha256::digest(json.as_bytes())[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn sev(s: Severity) -> schema::Severity {
    match s {
        Severity::Info => schema::Severity::Info,
        Severity::Low => schema::Severity::Low,
        Severity::Medium => schema::Severity::Medium,
        Severity::High => schema::Severity::High,
        Severity::Critical => schema::Severity::Critical,
    }
}

fn cat(c: Category) -> schema::Category {
    match c {
        Category::Data => schema::Category::Data,
        Category::Secrets => schema::Category::Secrets,
        Category::Auth => schema::Category::Auth,
        Category::Payments => schema::Category::Payments,
        Category::Dependencies => schema::Category::Dependencies,
        Category::Config => schema::Category::Config,
        Category::AiCost => schema::Category::AiCost,
        Category::Privacy => schema::Category::Privacy,
        Category::Other => schema::Category::Other,
    }
}

fn skip_reason(r: SkipReason) -> schema::SkipReason {
    match r {
        SkipReason::TooLarge => schema::SkipReason::TooLarge,
        SkipReason::NotUtf8Name => schema::SkipReason::NotUtf8Name,
        SkipReason::Unreadable => schema::SkipReason::Unreadable,
        SkipReason::PathTooLong => schema::SkipReason::PathTooLong,
        SkipReason::WalkError => schema::SkipReason::WalkError,
        SkipReason::Other => schema::SkipReason::Other,
    }
}

/// The report in the published format, `lockpick.report.v1` (ADR 0001),
/// texts in `lang`. Deterministic: the same scan gives the same document,
/// apart from `stats.duration_ms`.
pub fn to_report(report: &Report, rules: &RuleSet, lang: Lang) -> schema::Report {
    let mut ordered: Vec<&Finding> = report.findings.iter().collect();
    ordered.sort_by(|a, b| {
        b.severity
            .cmp(&a.severity)
            .then_with(|| a.rule_id.cmp(&b.rule_id))
            .then_with(|| a.file.cmp(&b.file))
            .then_with(|| a.line.cmp(&b.line))
            .then_with(|| a.column.cmp(&b.column))
    });
    let text = |l: &crate::L| l.get(lang).trim().to_string();
    let findings: Vec<schema::Finding> = ordered
        .iter()
        .map(|f| {
            let rule = rules.get(&f.rule_id).map(|r| &r.rule);
            schema::Finding {
                fingerprint: f.fingerprint.clone(),
                rule_id: f.rule_id.clone(),
                severity: sev(f.severity),
                confidence: match f.confidence {
                    Confidence::Low => schema::Confidence::Low,
                    Confidence::Medium => schema::Confidence::Medium,
                    Confidence::High => schema::Confidence::High,
                },
                category: cat(report.category_of(&f.rule_id)),
                title: finding_title(rules, f, lang),
                file: f.file.clone(),
                line: f.line as u64,
                column: f.column as u64,
                snippet: f
                    .snippet
                    .iter()
                    .map(|s| schema::SnippetLine {
                        line: s.line as u64,
                        text: s.text.clone(),
                        highlight: s.highlight,
                    })
                    .collect(),
                evidence: f.evidence.as_ref().map(|e| e.get(lang).to_string()),
                client_exposed: f.client_exposed,
                explain: rule.map(|r| text(&r.explain)).unwrap_or_default(),
                attack: rule.map(|r| text(&r.attack)).unwrap_or_default(),
                fix: rule.map(|r| text(&r.fix)).unwrap_or_default(),
                autofix: rule.and_then(|r| r.autofix.clone()),
                references: rule.map(|r| r.references.clone()).unwrap_or_default(),
                path: crate::attack_path::of(f, rule)
                    .into_iter()
                    .map(|s| {
                        let here = s.file.as_deref().zip(s.line);
                        schema::PathStep {
                            kind: match s.kind {
                                crate::attack_path::StepKind::Entry => schema::StepKind::Entry,
                                crate::attack_path::StepKind::Weakness => {
                                    schema::StepKind::Weakness
                                }
                                crate::attack_path::StepKind::Impact => schema::StepKind::Impact,
                            },
                            title: text(&s.text),
                            // Only the finding's own step is linked: another
                            // finding on the same line may be unrelated.
                            finding: (here == Some((f.file.as_str(), f.line)))
                                .then(|| f.fingerprint.clone()),
                            file: s.file,
                            line: s.line.map(|l| l as u64),
                        }
                    })
                    .collect(),
                why: f.why.iter().map(text).collect(),
            }
        })
        .collect();
    let groups: Vec<schema::Group> = report
        .groups()
        .iter()
        .map(|g| schema::Group {
            rule_id: g.rule_id.to_string(),
            severity: sev(g.severity),
            category: cat(report.category_of(g.rule_id)),
            title: rules
                .get(g.rule_id)
                .map(|r| r.rule.title.get(lang).to_string())
                .unwrap_or_else(|| g.rule_id.to_string()),
            count: g.findings.len() as u64,
            fingerprints: g.findings.iter().map(|f| f.fingerprint.clone()).collect(),
        })
        .collect();
    let by = |s| report.count(s) as u64;
    let summary = schema::Summary {
        findings: findings.len() as u64,
        groups: groups.len() as u64,
        by_severity: schema::BySeverity {
            critical: by(Severity::Critical),
            high: by(Severity::High),
            medium: by(Severity::Medium),
            low: by(Severity::Low),
            info: by(Severity::Info),
        },
        fixable: findings.iter().filter(|f| f.autofix.is_some()).count() as u64,
        hidden: report.hidden_count() as u64,
    };
    let card = report.scorecard();
    let score = match (card.overall, card.grade) {
        (Some(overall), Some(grade)) => Some(schema::Score {
            overall,
            grade: grade.to_string(),
            categories: card
                .categories
                .iter()
                .map(|c| schema::CategoryScore {
                    id: cat(c.category),
                    score: c.score,
                    tenths: c.tenths,
                    grade: c.grade.to_string(),
                    findings: c.findings as u64,
                    worst: c.worst.map(sev),
                })
                .collect(),
        }),
        _ => None,
    };
    // Reports saved before v0.2 carry no project info: they were projects.
    let project = report.project.clone().unwrap_or(crate::model::ProjectInfo {
        detected: true,
        markers: Vec::new(),
    });
    let s = &report.stats;
    schema::Report {
        schema: schema::SCHEMA_ID.to_string(),
        tool: schema::Tool {
            name: "lockpick".to_string(),
            version: crate::VERSION.to_string(),
            rules: rules_digest(rules),
        },
        lang: lang.to_string(),
        root: report.root.replace('\\', "/"),
        status: if report.is_project() {
            schema::Status::Ok
        } else {
            schema::Status::Empty
        },
        project: schema::Project {
            detected: project.detected,
            markers: project.markers,
        },
        stats: schema::Stats {
            files_scanned: report.files_scanned as u64,
            files_skipped: report.skipped.len() as u64,
            rules_run: report.rules_run as u64,
            duration_ms: u64::try_from(report.duration_ms).unwrap_or(u64::MAX),
            sql_files: s.sql_files as u64,
            tables: s.tables as u64,
            packages: s.packages as u64,
            secret_rules: s.secret_rules as u64,
            code_rules: s.code_rules as u64,
        },
        advisories: report.advisory_db.as_ref().map(|a| schema::Advisories {
            date: a.date.clone(),
            count: a.advisories as u64,
            source: match a.source {
                crate::model::DbSource::Bundled => schema::AdvisorySource::Bundled,
                crate::model::DbSource::Downloaded => schema::AdvisorySource::Downloaded,
            },
        }),
        skipped: report
            .skipped
            .iter()
            .map(|k| schema::Skipped {
                path: k.path.clone(),
                reason: skip_reason(k.reason),
            })
            .collect(),
        notices: report
            .notices
            .iter()
            .map(|n| schema::Notice {
                code: n.code.clone(),
                message: n.text(lang).to_string(),
            })
            .collect(),
        hidden: report
            .hidden
            .iter()
            .map(|h| schema::Hidden {
                kind: match h.kind {
                    crate::model::HiddenKind::Exception => schema::HiddenKind::Exception,
                    crate::model::HiddenKind::Ignore => schema::HiddenKind::Ignore,
                },
                rule_id: h.rule_id.clone(),
                path: h.path.clone(),
                fingerprint: h.fingerprint.clone(),
                reason: h.reason.clone(),
                expires: h.expires.clone(),
                count: h.count as u64,
                worst: h.worst.map(sev),
                critical: h.critical as u64,
            })
            .collect(),
        score,
        summary,
        groups,
        findings,
    }
}

/// [`to_report`] as JSON, for `--format json` and integrations.
pub fn to_json(report: &Report, rules: &RuleSet, lang: Lang) -> Value {
    serde_json::to_value(to_report(report, rules, lang)).expect("the report serializes")
}

fn level(s: Severity) -> &'static str {
    match s {
        Severity::Critical | Severity::High => "error",
        Severity::Medium => "warning",
        Severity::Low | Severity::Info => "note",
    }
}

/// SARIF 2.1.0, accepted by GitHub code scanning and most CI dashboards.
pub fn to_sarif(report: &Report, rules: &RuleSet, lang: Lang) -> Value {
    let used: std::collections::BTreeSet<&str> =
        report.findings.iter().map(|f| f.rule_id.as_str()).collect();
    let rule_list: Vec<&crate::CompiledRule> = rules
        .rules
        .iter()
        .filter(|r| used.contains(r.rule.id.as_str()))
        .collect();
    let sarif_rules: Vec<Value> = rule_list
        .iter()
        .map(|r| {
            let r = &r.rule;
            json!({
                "id": r.id,
                "name": r.name,
                "shortDescription": { "text": r.title.get(lang) },
                "fullDescription": { "text": r.explain.get(lang).trim() },
                "help": {
                    "text": r.fix.get(lang).trim(),
                    "markdown": r.fix.get(lang).trim(),
                },
                "helpUri": format!("https://github.com/lockpickhq/lockpick/blob/main/crates/engine/rules/{}.yaml", r.id),
                "defaultConfiguration": { "level": level(r.severity) },
                "properties": {
                    "security-severity": r.severity.score(),
                    "tags": ["security", r.category.as_str()],
                    "precision": match r.confidence {
                        crate::Confidence::High => "high",
                        crate::Confidence::Medium => "medium",
                        crate::Confidence::Low => "low",
                    },
                },
            })
        })
        .collect();
    let results: Vec<Value> = report
        .findings
        .iter()
        .map(|f| {
            let idx = rule_list.iter().position(|r| r.rule.id == f.rule_id);
            let mut msg = finding_title(rules, f, lang);
            if let Some(e) = &f.evidence {
                msg.push_str("\n\n");
                msg.push_str(e.get(lang));
            }
            json!({
                "ruleId": f.rule_id,
                "ruleIndex": idx,
                "level": level(f.severity),
                "message": { "text": msg },
                "locations": [{
                    "physicalLocation": {
                        "artifactLocation": { "uri": f.file },
                        "region": { "startLine": f.line, "startColumn": f.column },
                    }
                }],
                "partialFingerprints": { "lockpick/v2": f.fingerprint },
                "properties": {
                    "security-severity": f.severity.score(),
                    "confidence": f.confidence.as_str(),
                    "why": f.why.iter().map(|l| l.get(lang).trim()).collect::<Vec<_>>(),
                },
            })
        })
        .collect();
    let mut run = json!({
        "tool": {
            "driver": {
                "name": "Lockpick",
                "version": crate::VERSION,
                "informationUri": "https://github.com/lockpickhq/lockpick",
                "rules": sarif_rules,
            }
        },
        "results": results,
    });
    // What lockpick.toml hid: never silent, in SARIF either.
    let hidden = report.hidden_count();
    if !report.hidden.is_empty() {
        let text = match lang {
            Lang::En => format!(
                "{hidden} finding(s) hidden by the project's settings (lockpick.toml exceptions and [paths] ignore)."
            ),
            Lang::Pt => format!(
                "{hidden} achado(s) ocultado(s) pela configuração do projeto (exceções e [paths] ignore do lockpick.toml)."
            ),
        };
        run["invocations"] = json!([{
            "executionSuccessful": true,
            "toolConfigurationNotifications": [{
                "level": if hidden > 0 { "warning" } else { "note" },
                "message": { "text": text },
            }],
        }]);
        run["properties"] = json!({
            "hiddenCount": hidden,
            "hidden": report.hidden,
        });
    }
    // A check that did not run, a history cut short: never silent either.
    if !report.notices.is_empty() {
        if run.get("invocations").is_none() {
            run["invocations"] = json!([{ "executionSuccessful": true }]);
        }
        run["invocations"][0]["toolExecutionNotifications"] = report
            .notices
            .iter()
            .map(|n| {
                json!({
                    "level": "warning",
                    "descriptor": { "id": n.code },
                    "message": { "text": n.text(lang) },
                })
            })
            .collect();
    }
    json!({
        "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
        "version": "2.1.0",
        "runs": [run]
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::{scan, ScanOptions};
    use std::path::{Path, PathBuf};

    fn example(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples")
            .join(name)
    }

    fn report_of(dir: &Path, lang: Lang) -> schema::Report {
        let r = scan(dir, &ScanOptions::default()).unwrap();
        let mut out = to_report(&r, crate::rule::builtin_rules(), lang);
        out.redact_root();
        out.stats.duration_ms = 0;
        out
    }

    /// Writes a compatibility fixture of the schema crate, only when it does
    /// not exist yet: a fixture is frozen once added (old reports must keep
    /// reading as they were).
    fn bless(name: &str, r: &schema::Report) {
        if std::env::var_os("LOCKPICK_BLESS").is_none() {
            return;
        }
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../report-schema/tests/fixtures")
            .join(format!("{name}.json"));
        if !path.exists() {
            let text = serde_json::to_string_pretty(r).unwrap() + "\n";
            std::fs::write(path, text).unwrap();
        }
    }

    /// `LOCKPICK_BLESS=1 cargo test -p lockpick-engine output::` writes the
    /// compatibility fixtures of the schema crate that are missing, from the
    /// example apps.
    #[test]
    fn report_v1_is_consistent_and_deterministic() {
        for (name, lang) in [
            ("next-supabase-vulnerable", Lang::Pt),
            ("vite-firebase-vulnerable", Lang::En),
            ("next-supabase-safe", Lang::En),
        ] {
            let a = report_of(&example(name), lang);
            a.check().unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(a.status, schema::Status::Ok);
            assert!(a.score.is_some());
            let b = report_of(&example(name), lang);
            assert_eq!(
                serde_json::to_string(&a).unwrap(),
                serde_json::to_string(&b).unwrap(),
                "{name}: same scan, different report"
            );
            for f in &a.findings {
                assert_eq!(f.fingerprint.len(), 32);
                assert!(!f.explain.is_empty() && !f.title.is_empty());
            }
            bless(name, &a);
        }
        let vuln = report_of(&example("next-supabase-vulnerable"), Lang::En);
        assert!(vuln.summary.by_severity.critical > 0);
        assert!(vuln.summary.fixable > 0);
        assert!(vuln.summary.groups < vuln.summary.findings);
        let v = serde_json::to_value(&vuln).unwrap();
        assert_eq!(v["schema"], "lockpick.report.v1");
        assert_eq!(v["tool"]["rules"], crate::rule::builtin_rules_digest());
    }

    #[test]
    fn empty_folder_has_no_score() {
        let tmp = tempfile::tempdir().unwrap();
        let r = report_of(tmp.path(), Lang::En);
        r.check().unwrap();
        assert_eq!(r.status, schema::Status::Empty);
        assert_eq!(r.score, None);
        let v = serde_json::to_value(&r).unwrap();
        assert!(v["score"].is_null());
        bless("empty-folder", &r);
    }

    /// MT3: the rules that link findings fill `path`. The vulnerable example
    /// reads its anon key from a `NEXT_PUBLIC_` variable in `lib/supabase.ts`
    /// (bundled into the browser), so every path starts there.
    #[test]
    fn linked_findings_carry_the_attack_path() {
        let r = report_of(&example("next-supabase-vulnerable"), Lang::En);
        r.check().unwrap();
        let rls = r
            .findings
            .iter()
            .find(|f| f.rule_id == "LP-SUPA-001")
            .unwrap();
        let kinds: Vec<schema::StepKind> = rls.path.iter().map(|s| s.kind).collect();
        assert_eq!(
            kinds,
            [
                schema::StepKind::Entry,
                schema::StepKind::Weakness,
                schema::StepKind::Impact
            ]
        );
        let entry = &rls.path[0];
        assert_eq!(
            (entry.file.as_deref(), entry.line),
            (Some("lib/supabase.ts"), Some(5))
        );
        assert_eq!(entry.finding, None);
        let hole = &rls.path[1];
        assert_eq!(hole.file.as_deref(), Some(rls.file.as_str()));
        assert_eq!(hole.line, Some(rls.line));
        assert_eq!(hole.finding.as_deref(), Some(rls.fingerprint.as_str()));
        assert!(hole.title.contains("public.orders"), "{}", hole.title);
        assert!(rls.path[2].title.contains("/rest/v1/orders"));
        for rule in ["LP-SUPA-002", "LP-SUPA-004"] {
            let linked: Vec<_> = r.findings.iter().filter(|f| f.rule_id == rule).collect();
            assert!(!linked.is_empty(), "{rule}");
            for f in linked {
                assert_eq!(f.path.len(), 3, "{rule}");
                assert_eq!(f.path[1].finding.as_deref(), Some(f.fingerprint.as_str()));
            }
        }
        // A rule with a path in its file gets it around the finding (DK2);
        // a rule with neither leaves it out of the JSON.
        let v = serde_json::to_value(&r).unwrap();
        let of = |id: &str| {
            v["findings"]
                .as_array()
                .unwrap()
                .iter()
                .find(|f| f["rule_id"] == id)
                .unwrap()
                .clone()
        };
        let stripe = of("LP-STRIPE-001");
        assert_eq!(stripe["path"].as_array().map(Vec::len), Some(4));
        assert_eq!(stripe["path"][2]["finding"], stripe["fingerprint"]);
        assert!(of("LP-CFG-001").get("path").is_none());
        // The texts follow the report language; the steps are the same.
        let pt = report_of(&example("next-supabase-vulnerable"), Lang::Pt);
        let rls_pt = pt
            .findings
            .iter()
            .find(|f| f.rule_id == "LP-SUPA-001")
            .unwrap();
        assert!(rls_pt.path[1]
            .title
            .contains("Row Level Security desligado"));
        assert_eq!(rls_pt.path[0].line, entry.line);
        bless("attack-path", &r);
    }

    #[test]
    fn sarif_uses_the_stable_fingerprint() {
        let r = scan(
            &example("next-supabase-vulnerable"),
            &ScanOptions::default(),
        )
        .unwrap();
        let s = to_sarif(&r, crate::rule::builtin_rules(), Lang::En);
        let fp = &s["runs"][0]["results"][0]["partialFingerprints"]["lockpick/v2"];
        assert_eq!(fp.as_str().map(str::len), Some(32));
    }
}
