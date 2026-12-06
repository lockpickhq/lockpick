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
}
