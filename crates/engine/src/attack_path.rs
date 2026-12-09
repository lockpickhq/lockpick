// SPDX-License-Identifier: AGPL-3.0-only
//! The attacker's path to a finding (MT3): where they start, what lets them
//! through, what they get. Rules that link findings (the anon key in the
//! bundle, then a table without RLS, then every row read) attach the steps;
//! the report carries them as `findings[].path`.
//!
//! The steps travel in the finding's `meta`, under [`META_KEY`], so the
//! [`Finding`] type (built by hand in other crates) keeps its shape. The key
//! is not an identity key: it never changes a fingerprint.

use crate::i18n::L;
use crate::model::Finding;
use crate::rule_spec::Rule;
use serde::{Deserialize, Serialize};

/// The `meta` key that holds the steps, as JSON.
pub const META_KEY: &str = "attack_path";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StepKind {
    Entry,
    Weakness,
    Impact,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    pub kind: StepKind,
    pub text: L,
    /// Relative path with `/` separators.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// 1-based, with `file`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
}

impl Step {
    pub fn new(kind: StepKind, text: L) -> Self {
        Step {
            kind,
            text,
            file: None,
            line: None,
        }
    }

    pub fn at(mut self, file: &str, line: usize) -> Self {
        self.file = Some(file.to_string());
        self.line = Some(line);
        self
    }
}

/// Attaches `steps` to `f`, replacing any path it had.
pub fn set(f: &mut Finding, steps: &[Step]) {
    if steps.is_empty() {
        f.meta.remove(META_KEY);
        return;
    }
    let json = serde_json::to_string(steps).expect("steps serialize");
    f.meta.insert(META_KEY.to_string(), json);
}

/// The steps of `f`; empty when it has none (or they do not read).
pub fn get(f: &Finding) -> Vec<Step> {
    f.meta
        .get(META_KEY)
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default()
}

/// The path of `f`: the one its rule attached while scanning, else the one
/// its rule declares (`path` in the rule file) around the finding itself.
/// Read at output time, so a report saved before the rule had a path shows
/// it once read again.
pub fn of(f: &Finding, rule: Option<&Rule>) -> Vec<Step> {
    let own = get(f);
    if !own.is_empty() {
        return own;
    }
    let (Some(rule), Some(p)) = (rule, rule.and_then(|r| r.path.as_ref())) else {
        return Vec::new();
    };
    // The rule's title, not the finding's message: a message can list dozens
    // of advisories, and the finding itself has it.
    let hole = Step::new(StepKind::Weakness, rule.title.clone());
    let hole = if f.line > 0 {
        hole.at(&f.file, f.line)
    } else {
        Step {
            file: Some(f.file.clone()),
            ..hole
        }
    };
    p.entry
        .iter()
        .map(|t| Step::new(StepKind::Entry, t.clone()))
        .chain([hole])
        .chain(
            p.impact
                .iter()
                .map(|t| Step::new(StepKind::Impact, t.clone())),
        )
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_round_trip_through_meta() {
        let mut f = Finding {
            rule_id: "LP-SUPA-001".into(),
            severity: crate::Severity::Critical,
            file: "a.sql".into(),
            line: 3,
            column: 1,
            snippet: vec![],
            message: None,
            evidence: None,
            client_exposed: false,
            confidence: Default::default(),
            why: Vec::new(),
            fingerprint: String::new(),
            meta: Default::default(),
        };
        assert!(get(&f).is_empty());
        let steps = vec![
            Step::new(StepKind::Entry, L::new("key", "chave")).at(".env", 2),
            Step::new(StepKind::Impact, L::new("rows", "linhas")),
        ];
        set(&mut f, &steps);
        assert_eq!(get(&f), steps);
        set(&mut f, &[]);
        assert!(!f.meta.contains_key(META_KEY));
        f.meta.insert(META_KEY.into(), "not json".into());
        assert!(get(&f).is_empty());
    }

    #[test]
    fn a_rule_path_goes_around_the_finding() {
        let rules = crate::builtin_rules();
        let rule = &rules.get("LP-STRIPE-001").expect("rule").rule;
        let f = Finding {
            rule_id: "LP-STRIPE-001".into(),
            severity: crate::Severity::Critical,
            file: "app/api/webhooks/stripe/route.ts".into(),
            line: 7,
            column: 1,
            snippet: vec![],
            message: None,
            evidence: None,
            client_exposed: false,
            confidence: Default::default(),
            why: Vec::new(),
            fingerprint: String::new(),
            meta: Default::default(),
        };
        let steps = of(&f, Some(rule));
        let kinds: Vec<_> = steps.iter().map(|s| s.kind).collect();
        assert_eq!(
            kinds,
            [
                StepKind::Entry,
                StepKind::Entry,
                StepKind::Weakness,
                StepKind::Impact
            ]
        );
        assert_eq!(steps[2].text, rule.title);
        assert_eq!(
            (steps[2].file.as_deref(), steps[2].line),
            (Some(f.file.as_str()), Some(7))
        );
        // A path the rule attached while scanning wins.
        let own = vec![Step::new(StepKind::Impact, L::new("x", "x"))];
        let mut g = f.clone();
        set(&mut g, &own);
        assert_eq!(of(&g, Some(rule)), own);
        assert!(of(&f, None).is_empty());
    }
}
