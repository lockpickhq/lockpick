// SPDX-License-Identifier: AGPL-3.0-only
//! The rule file format (what a `rules/*.yaml` file may contain) and its
//! validation.
//!
//! This file is compiled twice: into the engine, and into `build.rs`, which
//! parses and validates every bundled rule before the engine is built (so a
//! broken rule fails the build, and YAML is never parsed at run time). Keep
//! its dependencies to `serde`, `regex`, `globset`, `std` and the crate's
//! `i18n` and `model` modules, which `build.rs` includes as well.
//!
//! `rules/README.md` documents the format for rule authors.

use crate::i18n::L;
use crate::model::{Confidence, Severity};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The only rule file format this engine reads.
pub const RULE_FORMAT: u32 = 2;

/// Score categories (ADR 0001, section 1.5), in report order.
pub const CATEGORIES: &[&str] = &[
    "data",
    "secrets",
    "auth",
    "payments",
    "dependencies",
    "config",
    "ai-cost",
    "privacy",
    "other",
];

/// Values accepted in a rule's `stack` list.
pub const STACKS: &[&str] = &[
    "any",
    "nextjs",
    "vite",
    "react",
    "nuxt",
    "sveltekit",
    "remix",
    "tanstack-start",
    "expo",
    "node",
    "deno",
    "supabase",
    "postgres",
    "firebase",
    "stripe",
    "vercel",
    "netlify",
    "cloudflare",
];

/// A rule as written in `rules/*.yaml` (format 2). It is also the shape
/// `build.rs` embeds as JSON, so a [`Rule`] reads and writes through it.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RuleFile {
    format: u32,
    id: String,
    name: String,
    severity: Severity,
    category: String,
    #[serde(default)]
    confidence: Confidence,
    stack: Vec<String>,
    cwe: Vec<String>,
    owasp: Vec<String>,
    lgpd: bool,
    title: L,
    explain: Explain,
    attack: L,
    fix: L,
    #[serde(default)]
    references: Vec<String>,
    #[serde(default)]
    autofix: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    path: Option<RulePath>,
    detect: Vec<Detector>,
    tests: RuleTests,
}

/// The attacker's path every finding of a rule takes (MT3, DK2), for rules
/// that do not link findings themselves: the steps before the hole (where
/// the attacker starts, how they get to it) and after it (what they end up
/// with). The hole is the finding itself, at its file and line.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RulePath {
    pub entry: Vec<L>,
    pub impact: Vec<L>,
}

/// The same explanation written for three readers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Explain {
    /// For someone who does not code: what can happen, in everyday words.
    pub plain: L,
    /// For the developer: what the code does wrong and where.
    pub dev: L,
    /// For a security auditor: the weakness, its preconditions, and what
    /// Lockpick does and does not check.
    pub audit: L,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExplainLevel {
    Plain,
    #[default]
    Dev,
    Audit,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(from = "RuleFile", into = "RuleFile")]
pub struct Rule {
    pub id: String,
    pub name: String,
    pub severity: Severity,
    /// Score category, one of [`CATEGORIES`].
    pub category: String,
    pub confidence: Confidence,
    /// Technologies the rule is about (`supabase`, `nextjs`, ... or `any`).
    pub stack: Vec<String>,
    /// CWE ids, e.g. `CWE-862`.
    pub cwe: Vec<String>,
    /// OWASP Top 10 (2021) or API Security Top 10 (2023) ids, e.g. `A01:2021`.
    pub owasp: Vec<String>,
    /// The finding can expose personal data (LGPD / GDPR breach territory).
    pub lgpd: bool,
    pub title: L,
    /// The developer-level explanation (same as `explanation.dev`), kept for
    /// outputs written before the three levels existed.
    pub explain: L,
    pub explanation: Explain,
    /// How an attacker would actually use it, in one or two sentences.
    pub attack: L,
    pub fix: L,
    pub references: Vec<String>,
    /// Name of the automatic fixer that can patch this rule, if any.
    pub autofix: Option<String>,
    /// The attacker's path of its findings, when the rule declares one.
    pub path: Option<RulePath>,
    pub detect: Vec<Detector>,
    pub tests: RuleTests,
    format: u32,
}

impl From<RuleFile> for Rule {
    fn from(r: RuleFile) -> Self {
        Rule {
            id: r.id,
            name: r.name,
            severity: r.severity,
            category: r.category,
            confidence: r.confidence,
            stack: r.stack,
            cwe: r.cwe,
            owasp: r.owasp,
            lgpd: r.lgpd,
            title: r.title,
            explain: r.explain.dev.clone(),
            explanation: r.explain,
            attack: r.attack,
            fix: r.fix,
            references: r.references,
            autofix: r.autofix,
            path: r.path,
            detect: r.detect,
            tests: r.tests,
            format: r.format,
        }
    }
}

impl From<Rule> for RuleFile {
    fn from(r: Rule) -> Self {
        RuleFile {
            format: r.format,
            id: r.id,
            name: r.name,
            severity: r.severity,
            category: r.category,
            confidence: r.confidence,
            stack: r.stack,
            cwe: r.cwe,
            owasp: r.owasp,
            lgpd: r.lgpd,
            title: r.title,
            explain: r.explanation,
            attack: r.attack,
            fix: r.fix,
            references: r.references,
            autofix: r.autofix,
            path: r.path,
            detect: r.detect,
            tests: r.tests,
        }
    }
}

impl Rule {
    /// Explanation for a reader: `plain`, `dev` or `audit`.
    pub fn explain_for(&self, level: ExplainLevel) -> &L {
        match level {
            ExplainLevel::Plain => &self.explanation.plain,
            ExplainLevel::Dev => &self.explanation.dev,
            ExplainLevel::Audit => &self.explanation.audit,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleTests {
    /// Every case here must produce at least one finding of this rule.
    pub positive: Vec<TestCase>,
    /// No case here may produce a finding of this rule.
    pub negative: Vec<TestCase>,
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
        /// Overrides the rule's confidence for findings of this detector.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        confidence: Option<Confidence>,
        /// One more line for "why is this a finding?" (same placeholders as `message`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        why: Option<L>,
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
        #[serde(default, skip_serializing_if = "Option::is_none")]
        confidence: Option<Confidence>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        why: Option<L>,
    },
    Query {
        #[serde(flatten)]
        filter: FileFilterSpec,
        /// tree-sitter query. The `@report` capture marks the location.
        query: String,
        /// A second query, run inside the match's `@body` capture (the
        /// `@report` node when there is none): when it matches, the match is
        /// not a finding. It reads code structure, so a name in a comment or
        /// a string does not count. A capture named `@used` must be read
        /// again later in the body (`const s = await check(); if (!s) ...`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unless: Option<String>,
        #[serde(default)]
        message: Option<L>,
        #[serde(default)]
        severity: Option<Severity>,
        #[serde(default)]
        once_per_file: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        confidence: Option<Confidence>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        why: Option<L>,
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
    "supabase-any-user-policy",
    "supabase-anon-grant",
    "env-committed",
    "public-dotfiles",
    "security-headers",
    "osv-dependencies",
    "public-env-secret",
    "ai-key-in-browser",
    "supabase-edge-admin",
    "supabase-verify-jwt-off",
    "postgres-definer-search-path",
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
    /// Everything that can be checked without tree-sitter: id, format,
    /// metadata, both languages, every regex and glob, builtin names. Query
    /// detectors are checked when compiled (the engine's tests compile every
    /// bundled one).
    pub fn validate(&self) -> Result<(), String> {
        let id = &self.id;
        if !id_ok(id) {
            return Err(format!("rule id {id:?} must look like LP-ABC-001"));
        }
        self.validate_metadata()?;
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
                Detector::Query {
                    filter,
                    query,
                    unless,
                    ..
                } => {
                    if query.trim().is_empty()
                        || unless.as_ref().is_some_and(|u| u.trim().is_empty())
                    {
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

impl Rule {
    /// Format, classification, the three explanation levels, tests and
    /// references (rule format 2, `rules/README.md`).
    fn validate_metadata(&self) -> Result<(), String> {
        let id = &self.id;
        let re = |p: &str| regex::Regex::new(p).expect("valid pattern");
        if self.format != RULE_FORMAT {
            return Err(format!(
                "{id}: rule format {} is not supported (this engine reads format {RULE_FORMAT})",
                self.format
            ));
        }
        if !re(r"^[a-z0-9]+(?:-[a-z0-9]+)*$").is_match(&self.name) {
            return Err(format!("{id}: name {:?} must be kebab-case", self.name));
        }
        if !CATEGORIES.contains(&self.category.as_str()) {
            return Err(format!(
                "{id}: unknown category {:?} (known: {})",
                self.category,
                CATEGORIES.join(", ")
            ));
        }
        if self.stack.is_empty() {
            return Err(format!(
                "{id}: `stack` needs at least one entry (use `any` for every stack)"
            ));
        }
        if let Some(s) = self.stack.iter().find(|s| !STACKS.contains(&s.as_str())) {
            return Err(format!(
                "{id}: unknown stack {s:?} (known: {})",
                STACKS.join(", ")
            ));
        }
        if self.cwe.is_empty() {
            return Err(format!("{id}: `cwe` needs at least one CWE id"));
        }
        let cwe = re(r"^CWE-[1-9]\d{0,4}$");
        if let Some(bad) = self.cwe.iter().find(|c| !cwe.is_match(c)) {
            return Err(format!("{id}: {bad:?} is not a CWE id like CWE-862"));
        }
        if self.owasp.is_empty() {
            return Err(format!("{id}: `owasp` needs at least one OWASP Top 10 id"));
        }
        let owasp = re(r"^(?:A(?:0[1-9]|10):2021|API(?:[1-9]|10):2023)$");
        if let Some(bad) = self.owasp.iter().find(|o| !owasp.is_match(o)) {
            return Err(format!(
                "{id}: {bad:?} is not an OWASP id like A01:2021 or API1:2023"
            ));
        }
        let e = &self.explanation;
        for (what, l) in [
            ("title", &self.title),
            ("explain.plain", &e.plain),
            ("explain.dev", &e.dev),
            ("explain.audit", &e.audit),
            ("attack", &self.attack),
            ("fix", &self.fix),
        ] {
            if l.en.trim().is_empty() || l.pt.trim().is_empty() {
                return Err(format!("{id}: {what} needs both `en` and `pt`"));
            }
        }
        if e.plain == e.dev || e.dev == e.audit || e.plain == e.audit {
            return Err(format!(
                "{id}: the three explanation levels must be written for different readers"
            ));
        }
        if self.tests.positive.is_empty() || self.tests.negative.is_empty() {
            return Err(format!(
                "{id}: needs at least one `tests.positive` and one `tests.negative` case"
            ));
        }
        if self
            .tests
            .positive
            .iter()
            .chain(&self.tests.negative)
            .any(|c| c.files.is_empty())
        {
            return Err(format!("{id}: every test case needs at least one file"));
        }
        if let Some(p) = &self.path {
            if p.entry.is_empty() || p.impact.is_empty() {
                return Err(format!(
                    "{id}: `path` needs at least one `entry` and one `impact` step"
                ));
            }
            if p.entry
                .iter()
                .chain(&p.impact)
                .any(|l| l.en.trim().is_empty() || l.pt.trim().is_empty())
            {
                return Err(format!("{id}: every `path` step needs both `en` and `pt`"));
            }
        }
        if let Some(r) = self.references.iter().find(|r| !r.starts_with("https://")) {
            return Err(format!("{id}: reference {r:?} must be an https:// link"));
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
