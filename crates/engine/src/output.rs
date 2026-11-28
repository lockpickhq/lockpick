// SPDX-License-Identifier: AGPL-3.0-only
//! Machine-readable reports: Lockpick JSON and SARIF 2.1.0.

use crate::i18n::Lang;
use crate::model::{Report, Severity};
use crate::rule::RuleSet;
use serde_json::{json, Value};

/// Full title of a finding: rule title plus the finding's own message.
pub fn finding_title(rules: &RuleSet, f: &crate::Finding, lang: Lang) -> String {
    let base = rules
        .get(&f.rule_id)
        .map(|r| r.rule.title.get(lang).to_string())
        .unwrap_or_else(|| f.rule_id.clone());
    match &f.message {
        Some(m) => format!("{base}: {}", m.get(lang)),
        None => base,
    }
}

/// Stable JSON for scripts and integrations, texts in `lang`.
pub fn to_json(report: &Report, rules: &RuleSet, lang: Lang) -> Value {
    let findings: Vec<Value> = report
        .findings
        .iter()
        .map(|f| {
            let rule = rules.get(&f.rule_id);
            json!({
                "rule_id": f.rule_id,
                "severity": f.severity,
                "confidence": rule.map(|r| r.rule.confidence),
                "category": rule.map(|r| r.rule.category.clone()),
                "title": finding_title(rules, f, lang),
                "file": f.file,
                "line": f.line,
                "column": f.column,
                "snippet": f.snippet,
                "evidence": f.evidence.as_ref().map(|e| e.get(lang).to_string()),
                "client_exposed": f.client_exposed,
                "explain": rule.map(|r| r.rule.explain.get(lang).trim().to_string()),
                "attack": rule.map(|r| r.rule.attack.get(lang).trim().to_string()),
                "fix": rule.map(|r| r.rule.fix.get(lang).trim().to_string()),
                "autofix": rule.and_then(|r| r.rule.autofix.clone()),
                "fingerprint": f.fingerprint,
            })
        })
        .collect();
    let summary: serde_json::Map<String, Value> = Severity::ALL_DESC
        .iter()
        .map(|s| (s.as_str().to_string(), json!(report.count(*s))))
        .collect();
    json!({
        "tool": "lockpick",
        "version": crate::VERSION,
        "root": report.root,
        "files_scanned": report.files_scanned,
        "rules_run": report.rules_run,
        "duration_ms": report.duration_ms,
        "summary": summary,
        "findings": findings,
    })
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
                "partialFingerprints": { "lockpick/v1": f.fingerprint },
                "properties": { "security-severity": f.severity.score() },
            })
        })
        .collect();
    json!({
        "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
        "version": "2.1.0",
        "runs": [{
            "tool": {
                "driver": {
                    "name": "Lockpick",
                    "version": crate::VERSION,
                    "informationUri": "https://github.com/lockpickhq/lockpick",
                    "rules": sarif_rules,
                }
            },
            "results": results,
        }]
    })
}
