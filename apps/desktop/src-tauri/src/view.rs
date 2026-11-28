// SPDX-License-Identifier: AGPL-3.0-only
//! What the screens show: an engine report joined with its rules, in both
//! languages, so switching language never needs a new scan.

use lockpick_engine::model::ScanStats;
use lockpick_engine::{Confidence, Finding, Report, RuleSet, Severity, SnippetLine, L};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScanKind {
    /// A plain scan started by the user.
    Scan,
    /// The re-check right after a fix was written.
    Fix,
    /// The re-check right after a fix was undone.
    Undo,
}

#[derive(Debug, Serialize)]
pub struct FindingView {
    pub fingerprint: String,
    pub rule_id: String,
    pub severity: Severity,
    pub confidence: Confidence,
    pub category: String,
    pub title: L,
    pub message: Option<L>,
    pub file: String,
    pub line: usize,
    pub column: usize,
    pub snippet: Vec<SnippetLine>,
    pub evidence: Option<L>,
    pub explain: L,
    pub attack: L,
    pub fix: L,
    pub client_exposed: bool,
    pub autofix: bool,
    pub references: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct ReportView {
    pub scan_id: String,
    pub project_id: String,
    pub project_name: String,
    pub root: String,
    pub scanned_at: u64,
    pub kind: ScanKind,
    pub score: u32,
    pub grade: &'static str,
    pub counts: BTreeMap<&'static str, usize>,
    pub files_scanned: usize,
    pub rules_run: usize,
    pub duration_ms: u64,
    pub stats: ScanStats,
    pub findings: Vec<FindingView>,
    pub engine_version: &'static str,
}

fn trimmed(l: &L) -> L {
    L::new(l.en.trim(), l.pt.trim())
}

fn finding(rules: &RuleSet, f: &Finding) -> FindingView {
    let rule = rules.get(&f.rule_id).map(|r| &r.rule);
    let text =
        |pick: fn(&lockpick_engine::Rule) -> &L| rule.map(|r| trimmed(pick(r))).unwrap_or_default();
    FindingView {
        fingerprint: f.fingerprint.clone(),
        rule_id: f.rule_id.clone(),
        severity: f.severity,
        confidence: rule.map(|r| r.confidence).unwrap_or_default(),
        category: rule.map(|r| r.category.clone()).unwrap_or_default(),
        title: rule
            .map(|r| r.title.clone())
            .unwrap_or_else(|| L::new(&f.rule_id, &f.rule_id)),
        message: f.message.clone(),
        file: f.file.clone(),
        line: f.line,
        column: f.column,
        snippet: f.snippet.clone(),
        evidence: f.evidence.as_ref().map(trimmed),
        explain: text(|r| &r.explain),
        attack: text(|r| &r.attack),
        fix: text(|r| &r.fix),
        client_exposed: f.client_exposed,
        autofix: rule.is_some_and(|r| r.autofix.is_some()),
        references: rule.map(|r| r.references.clone()).unwrap_or_default(),
    }
}

pub struct Meta<'a> {
    pub scan_id: &'a str,
    pub project_id: &'a str,
    pub project_name: &'a str,
    pub scanned_at: u64,
    pub kind: ScanKind,
}

pub fn report(rules: &RuleSet, r: &Report, m: Meta) -> ReportView {
    let (score, grade) = r.score();
    let mut findings: Vec<FindingView> = r.findings.iter().map(|f| finding(rules, f)).collect();
    findings.sort_by(|a, b| {
        b.severity
            .cmp(&a.severity)
            .then_with(|| a.rule_id.cmp(&b.rule_id))
            .then_with(|| a.file.cmp(&b.file))
            .then_with(|| a.line.cmp(&b.line))
    });
    ReportView {
        scan_id: m.scan_id.to_string(),
        project_id: m.project_id.to_string(),
        project_name: m.project_name.to_string(),
        root: r.root.clone(),
        scanned_at: m.scanned_at,
        kind: m.kind,
        score,
        grade,
        counts: Severity::ALL_DESC
            .iter()
            .map(|s| (s.as_str(), r.count(*s)))
            .collect(),
        files_scanned: r.files_scanned,
        rules_run: r.rules_run,
        duration_ms: r.duration_ms as u64,
        stats: r.stats.clone(),
        findings,
        engine_version: lockpick_engine::VERSION,
    }
}
