// SPDX-License-Identifier: AGPL-3.0-only
//! What the screens show: an engine report joined with its rules, in both
//! languages, so switching language never needs a new scan.

use lockpick_engine::attack_path::{self, StepKind};
use lockpick_engine::fix::prompt::{ai_prompt, Retest};
use lockpick_engine::model::{ScanStats, Scorecard, Skipped};
use lockpick_engine::publish::{can_publish, PublishCheck};
use lockpick_engine::{Confidence, Finding, Report, RuleSet, Severity, SnippetLine, L};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScanKind {
    /// A plain scan started by the user.
    Scan,
    /// The re-check right after a fix was written.
    Fix,
    /// The re-check right after a fix was undone.
    Undo,
    /// A re-scan the folder watcher started after files changed (D19).
    Watch,
}

#[derive(Debug, Serialize)]
pub struct FindingView {
    pub fingerprint: String,
    pub rule_id: String,
    pub severity: Severity,
    pub confidence: Confidence,
    /// Score category (`data`, `secrets`, ...), the same ids as the scorecard.
    pub category: &'static str,
    /// Technologies the rule is about (`supabase`, `nextjs`, ...).
    pub stack: Vec<String>,
    pub title: L,
    pub message: Option<L>,
    pub file: String,
    pub line: usize,
    pub column: usize,
    pub snippet: Vec<SnippetLine>,
    pub evidence: Option<L>,
    pub explain: L,
    /// The explanation at each level (plain, dev, audit).
    pub levels: Levels,
    pub cwe: Vec<String>,
    pub owasp: Vec<String>,
    pub attack: L,
    pub fix: L,
    pub client_exposed: bool,
    pub autofix: bool,
    pub references: Vec<String>,
    /// The attacker's path to it (DK2): the steps the rule attached while
    /// scanning, or the ones its rule file declares. Empty when it has none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub path: Vec<PathStepView>,
    /// A leaked secret (DK10): the leaked key assistant applies.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub leak: Option<LeakHint>,
    /// "Ask your AI to fix it" (N1): the text to paste into an AI tool, for
    /// a problem with no automatic fix.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ai_prompt: Option<L>,
}

#[derive(Debug, Serialize)]
pub struct LeakHint {
    /// The provider, when the rule or the variable's name says it;
    /// `leak_check` reads the value and can tell the rest.
    pub provider: Option<String>,
}

/// One step of [`FindingView::path`], in both languages.
#[derive(Debug, Serialize)]
pub struct PathStepView {
    pub kind: StepKind,
    pub text: L,
    pub file: Option<String>,
    pub line: Option<usize>,
    /// Fingerprint of the finding this step is (only the finding's own step).
    pub finding: Option<String>,
}

#[derive(Debug, Default, Serialize)]
pub struct Levels {
    pub plain: L,
    pub dev: L,
    pub audit: L,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Ok,
    /// The folder has nothing to scan: no score.
    Empty,
}

#[derive(Debug, Serialize)]
pub struct CategoryView {
    pub id: &'static str,
    pub score: u32,
    pub tenths: u32,
    pub grade: &'static str,
    pub findings: usize,
    pub worst: Option<Severity>,
}

#[derive(Debug, Serialize)]
pub struct ScorecardView {
    pub overall: Option<u32>,
    pub grade: Option<&'static str>,
    pub categories: Vec<CategoryView>,
}

impl From<Scorecard> for ScorecardView {
    fn from(s: Scorecard) -> Self {
        ScorecardView {
            overall: s.overall,
            grade: s.grade,
            categories: s
                .categories
                .into_iter()
                .map(|c| CategoryView {
                    id: c.category.as_str(),
                    score: c.score,
                    tenths: c.tenths,
                    grade: c.grade,
                    findings: c.findings,
                    worst: c.worst,
                })
                .collect(),
        }
    }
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
    pub status: Status,
    pub scorecard: ScorecardView,
    pub skipped: Vec<Skipped>,
    /// "Can I publish?" (N5), read from this scan.
    pub publish: PublishCheck,
    /// What this scan says about the problems of the one before it (N1:
    /// "Check again" after the AI's change). Only a scan the user ran has it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub retest: Vec<Retest>,
}

fn trimmed(l: &L) -> L {
    L::new(l.en.trim(), l.pt.trim())
}

fn finding(rules: &RuleSet, r: &Report, f: &Finding) -> FindingView {
    let rule = rules.get(&f.rule_id).map(|r| &r.rule);
    let text =
        |pick: fn(&lockpick_engine::Rule) -> &L| rule.map(|r| trimmed(pick(r))).unwrap_or_default();
    FindingView {
        fingerprint: f.fingerprint.clone(),
        rule_id: f.rule_id.clone(),
        severity: f.severity,
        confidence: rule.map(|r| r.confidence).unwrap_or_default(),
        category: r.category_of(&f.rule_id).as_str(),
        stack: rule.map(|r| r.stack.clone()).unwrap_or_default(),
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
        levels: Levels {
            plain: text(|r| &r.explanation.plain),
            dev: text(|r| &r.explanation.dev),
            audit: text(|r| &r.explanation.audit),
        },
        cwe: rule.map(|r| r.cwe.clone()).unwrap_or_default(),
        owasp: rule.map(|r| r.owasp.clone()).unwrap_or_default(),
        attack: text(|r| &r.attack),
        fix: text(|r| &r.fix),
        client_exposed: f.client_exposed,
        autofix: rule.is_some_and(|r| r.autofix.is_some()),
        references: rule.map(|r| r.references.clone()).unwrap_or_default(),
        ai_prompt: rule
            .is_some_and(|r| r.autofix.is_none())
            .then(|| ai_prompt(f, rule)),
        leak: crate::leak::is_leak(&f.rule_id).then(|| LeakHint {
            provider: crate::leak::provider_for(f, None).map(|p| p.id.clone()),
        }),
        path: attack_path::of(f, rule)
            .into_iter()
            .map(|s| {
                // Only the finding's own step is linked: another finding on
                // the same line may be unrelated (as in the report's `path`).
                let own = s.file.as_deref() == Some(f.file.as_str()) && s.line == Some(f.line);
                PathStepView {
                    kind: s.kind,
                    text: s.text,
                    finding: own.then(|| f.fingerprint.clone()),
                    file: s.file,
                    line: s.line,
                }
            })
            .collect(),
    }
}

pub struct Meta<'a> {
    pub scan_id: &'a str,
    pub project_id: &'a str,
    pub project_name: &'a str,
    pub scanned_at: u64,
    pub kind: ScanKind,
}

/// A rule having a fixer does not mean this finding gets one (a key that is
/// already in `.env` only gets a note). `planned` is what the fix planner
/// would write, so every "automatic fix" the screens show and count is one
/// that "Fix all" really makes; the others get the text for the user's AI.
pub fn only_planned(view: &mut ReportView, rules: &RuleSet, r: &Report, planned: &[String]) {
    let planned: BTreeSet<&str> = planned.iter().map(String::as_str).collect();
    for v in &mut view.findings {
        if !v.autofix || planned.contains(v.fingerprint.as_str()) {
            continue;
        }
        v.autofix = false;
        let rule = rules.get(&v.rule_id).map(|r| &r.rule);
        v.ai_prompt = r
            .findings
            .iter()
            .find(|f| f.fingerprint == v.fingerprint && f.rule_id == v.rule_id)
            .map(|f| ai_prompt(f, rule));
    }
}

pub fn report(rules: &RuleSet, r: &Report, m: Meta) -> ReportView {
    let (score, grade) = r.score();
    let mut findings: Vec<FindingView> = r.findings.iter().map(|f| finding(rules, r, f)).collect();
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
        status: if r.is_project() {
            Status::Ok
        } else {
            Status::Empty
        },
        scorecard: r.scorecard().into(),
        skipped: r.skipped.clone(),
        publish: can_publish(r),
        retest: Vec::new(),
    }
}
