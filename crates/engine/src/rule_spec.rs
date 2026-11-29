// SPDX-License-Identifier: AGPL-3.0-only
//! The rule file format (what a `rules/*.yaml` file may contain) and its
//! validation.
//!
//! This file is compiled twice: into the engine, and into `build.rs`, which
//! parses and validates every bundled rule before the engine is built (so a
//! broken rule fails the build, and YAML is never parsed at run time). Keep
//! its dependencies to `serde`, `regex`, `globset`, `std` and the crate's
//! `i18n` and `model` modules, which `build.rs` includes as well.

use crate::i18n::L;
use crate::model::{Confidence, Severity};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub id: String,
    pub name: String,
    pub severity: Severity,
    pub category: String,
    #[serde(default)]
    pub confidence: Confidence,
    pub title: L,
    pub explain: L,
    /// How an attacker would actually use it, in one or two sentences.
    pub attack: L,
    pub fix: L,
    #[serde(default)]
    pub references: Vec<String>,
    /// Name of the automatic fixer that can patch this rule, if any.
    #[serde(default)]
    pub autofix: Option<String>,
    pub detect: Vec<Detector>,
    #[serde(default)]
    pub tests: RuleTests,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleTests {
    /// Every case here must produce at least one finding of this rule.
    #[serde(default)]
    pub vulnerable: Vec<TestCase>,
    /// No case here may produce a finding of this rule.
    #[serde(default)]
    pub safe: Vec<TestCase>,
}

/// A tiny project: one or more files written to a temp folder and scanned.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TestCase {
    #[serde(default)]
    pub name: Option<String>,
    pub files: BTreeMap<String, String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
    /// Any file.
    #[default]
    Any,
    /// Only code that ends up in the browser.
    Client,
    /// Only code that never reaches the browser.
    Server,
}

/// Which files a detector looks at.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileFilterSpec {
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub exclude: Vec<String>,
    /// Every regex must match somewhere in the file.
    #[serde(default)]
    pub file_must_match: Vec<String>,
    /// No regex may match anywhere in the file.
    #[serde(default)]
    pub file_must_not_match: Vec<String>,
    #[serde(default)]
    pub scope: Scope,
    /// Also look inside build output (dist/, .next/static/, ...).
    #[serde(default)]
    pub include_bundles: bool,
    /// Skip files that git ignores (and does not track).
    #[serde(default)]
    pub committed_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Detector {
    Regex {
        #[serde(flatten)]
        filter: FileFilterSpec,
        pattern: String,
        /// Mask the matched text in the snippet (it contains a secret).
        #[serde(default)]
        mask: bool,
        #[serde(default)]
        message: Option<L>,
        #[serde(default)]
        severity: Option<Severity>,
        #[serde(default)]
        once_per_file: bool,
    },
    Secret {
        #[serde(flatten)]
        filter: FileFilterSpec,
        /// Must contain a named group `secret` (or the whole match is used).
        pattern: String,
        /// For JWTs: the payload's `role` claim must equal this.
        #[serde(default)]
        jwt_role: Option<String>,
        #[serde(default)]
        min_entropy: f64,
        #[serde(default)]
        severity: Option<Severity>,
        /// Conventional environment variable name, used by the fixer.
        #[serde(default)]
        env_name: Option<String>,
        #[serde(default)]
        message: Option<L>,
    },
    Query {
        #[serde(flatten)]
        filter: FileFilterSpec,
        /// tree-sitter query. The `@report` capture marks the location.
        query: String,
        #[serde(default)]
        message: Option<L>,
        #[serde(default)]
        severity: Option<Severity>,
        #[serde(default)]
        once_per_file: bool,
    },
    Builtin {
        name: String,
    },
}

/// Names a `builtin` detector may use.
pub const BUILTINS: &[&str] = &[
    "supabase-rls",
    "supabase-permissive-policy",
    "supabase-insecure-view",
    "env-committed",
    "public-dotfiles",
    "security-headers",
    "osv-dependencies",
];

fn id_ok(id: &str) -> bool {
    // LP-<LETTERS>-<3 digits>
    let mut parts = id.split('-');
    let (Some("LP"), Some(group), Some(num), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    !group.is_empty()
        && group.bytes().all(|b| b.is_ascii_uppercase())
        && num.len() == 3
        && num.bytes().all(|b| b.is_ascii_digit())
}

impl FileFilterSpec {
    fn validate(&self) -> Result<(), String> {
        for g in self.files.iter().chain(&self.exclude) {
            globset::Glob::new(g).map_err(|e| format!("bad glob {g:?}: {e}"))?;
        }
        for r in self.file_must_match.iter().chain(&self.file_must_not_match) {
            regex::Regex::new(r).map_err(|e| format!("bad regex {r:?}: {e}"))?;
        }
        Ok(())
    }
}

impl Rule {
    /// Everything that can be checked without tree-sitter: id, both
    /// languages, every regex and glob, builtin names. Query detectors are
    /// checked when compiled (the engine's tests compile every bundled one).
    pub fn validate(&self) -> Result<(), String> {
        let id = &self.id;
        if !id_ok(id) {
            return Err(format!("rule id {id:?} must look like LP-ABC-001"));
        }
        for (what, l) in [
            ("title", &self.title),
            ("explain", &self.explain),
            ("attack", &self.attack),
            ("fix", &self.fix),
        ] {
            if l.en.trim().is_empty() || l.pt.trim().is_empty() {
                return Err(format!("{id}: {what} needs both `en` and `pt`"));
            }
        }
        if self.detect.is_empty() {
            return Err(format!("{id}: needs at least one detector"));
        }
        for d in &self.detect {
            let res = match d {
                Detector::Regex {
                    filter, pattern, ..
                }
                | Detector::Secret {
                    filter, pattern, ..
                } => filter.validate().and_then(|_| {
                    regex::Regex::new(pattern)
                        .map(|_| ())
                        .map_err(|e| format!("bad pattern: {e}"))
                }),
                Detector::Query { filter, query, .. } => {
                    if query.trim().is_empty() {
                        Err("empty query".to_string())
                    } else {
                        filter.validate()
                    }
                }
                Detector::Builtin { name } => {
                    if BUILTINS.contains(&name.as_str()) {
                        Ok(())
                    } else {
                        Err(format!("unknown builtin {name:?}"))
                    }
                }
            };
            res.map_err(|e| format!("{id}: {e}"))?;
        }
        Ok(())
    }
}

/// Parses validated rules from the JSON that `build.rs` embeds, sorted by id
/// with no duplicates.
pub fn sorted_unique(mut rules: Vec<Rule>) -> Result<Vec<Rule>, String> {
    rules.sort_by(|a, b| a.id.cmp(&b.id));
    for w in rules.windows(2) {
        if w[0].id == w[1].id {
            return Err(format!("duplicate rule id {}", w[0].id));
        }
    }
    Ok(rules)
}
