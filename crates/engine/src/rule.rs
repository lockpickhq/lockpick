// SPDX-License-Identifier: AGPL-3.0-only
//! Declarative rules: the file format and its compiled form.
//!
//! A rule is metadata (id, severity, explanations in two languages, how to
//! fix) plus one or more detectors. Detectors are regexes, secret patterns,
//! tree-sitter queries, or named built-in analyzers for things a single file
//! can't tell (e.g. "this table never gets RLS in any migration").
//!
//! The bundled rules are parsed and validated by `build.rs` (C16); here they
//! are read back from the embedded JSON. Regexes and tree-sitter queries are
//! compiled lazily, the first time a scan needs them, so listing rules costs
//! nothing and a scan only pays for the languages it meets.

use crate::lang::Grammar;
use crate::model::{Confidence, Severity};
use anyhow::{anyhow, Context, Result};
use globset::{Glob, GlobSet, GlobSetBuilder};
use regex::Regex;
use std::ops::Deref;
use std::sync::OnceLock;
use tree_sitter::Query;

use crate::i18n::L;
pub use crate::rule_spec::{
    Detector, Explain, ExplainLevel, FileFilterSpec, Rule, RulePath, RuleTests, Scope, TestCase,
    BUILTINS, CATEGORIES, RULE_FORMAT, STACKS,
};

/// A regex compiled on first use. Patterns are validated at build time, so
/// compiling cannot fail for bundled rules.
pub struct LazyRegex {
    pattern: String,
    re: OnceLock<Regex>,
}

impl LazyRegex {
    fn new(pattern: &str) -> Self {
        LazyRegex {
            pattern: pattern.to_string(),
            re: OnceLock::new(),
        }
    }

    /// Compiles now, reporting a bad pattern instead of panicking later.
    fn check(&self) -> Result<()> {
        if self.re.get().is_none() {
            let re = Regex::new(&self.pattern)
                .with_context(|| format!("bad regex {:?}", self.pattern))?;
            let _ = self.re.set(re);
        }
        Ok(())
    }

    pub fn as_str(&self) -> &str {
        &self.pattern
    }
}

impl Deref for LazyRegex {
    type Target = Regex;
    fn deref(&self) -> &Regex {
        self.re.get_or_init(|| {
            // Validated by `Rule::validate` (build time or `RuleSet::from_rules`).
            Regex::new(&self.pattern).expect("rule regexes are validated before use")
        })
    }
}

pub struct FileFilter {
    files: Option<GlobSet>,
    exclude: GlobSet,
    must: Vec<LazyRegex>,
    must_not: Vec<LazyRegex>,
    pub scope: Scope,
    pub include_bundles: bool,
    pub committed_only: bool,
}

impl FileFilter {
    fn compile(spec: &FileFilterSpec, default_files: &[&str]) -> Result<Self> {
        let globs = |pats: &[String]| -> Result<GlobSet> {
            let mut b = GlobSetBuilder::new();
            for p in pats {
                b.add(Glob::new(p).with_context(|| format!("bad glob {p:?}"))?);
            }
            Ok(b.build()?)
        };
        let files = if spec.files.is_empty() {
            if default_files.is_empty() {
                None
            } else {
                let v: Vec<String> = default_files.iter().map(|s| s.to_string()).collect();
                Some(globs(&v)?)
            }
        } else {
            Some(globs(&spec.files)?)
        };
        let res = |pats: &[String]| -> Vec<LazyRegex> {
            pats.iter().map(|p| LazyRegex::new(p)).collect()
        };
        Ok(FileFilter {
            files,
            exclude: globs(&spec.exclude)?,
            must: res(&spec.file_must_match),
            must_not: res(&spec.file_must_not_match),
            scope: spec.scope,
            include_bundles: spec.include_bundles,
            committed_only: spec.committed_only,
        })
    }

    /// Cheap path-level check.
    pub fn accepts_path(&self, rel: &str) -> bool {
        self.files.as_ref().is_none_or(|g| g.is_match(rel)) && !self.exclude.is_match(rel)
    }

    /// The `file_must_match` regexes, for "why is this a finding?".
    pub fn must(&self) -> &[LazyRegex] {
        &self.must
    }

    /// True when the detector looked for something that would make the
    /// code safe (`file_must_not_match`) and did not find it.
    pub fn has_safeguards(&self) -> bool {
        !self.must_not.is_empty()
    }

    /// Content-level check (run after `accepts_path`).
    pub fn accepts_content(&self, content: &str) -> bool {
        self.must.iter().all(|r| r.is_match(content))
            && !self.must_not.iter().any(|r| r.is_match(content))
    }
}

/// One tree-sitter query, compiled per grammar on first use.
pub struct LazyQuery {
    source: String,
    compiled: Box<[OnceLock<Option<Query>>; 3]>,
}

impl LazyQuery {
    fn new(source: &str) -> Self {
        LazyQuery {
            source: source.to_string(),
            compiled: Box::new([OnceLock::new(), OnceLock::new(), OnceLock::new()]),
        }
    }

    /// The query for a code grammar, `None` for SQL or if it does not
    /// compile for this grammar (the engine's tests compile every bundled
    /// query for every code grammar).
    pub fn get(&self, g: Grammar) -> Option<&Query> {
        let i = Grammar::CODE.iter().position(|c| *c == g)?;
        self.compiled[i]
            .get_or_init(|| Query::new(&g.language(), &self.source).ok())
            .as_ref()
    }

    /// Compiles for every code grammar now, reporting the first error.
    pub fn check(&self) -> Result<()> {
        for g in Grammar::CODE {
            Query::new(&g.language(), &self.source)
                .map_err(|e| anyhow!("query does not compile for {g:?}: {e}"))?;
        }
        Ok(())
    }

    pub fn source(&self) -> &str {
        &self.source
    }
}

pub enum CompiledDetector {
    Regex {
        filter: FileFilter,
        re: LazyRegex,
        mask: bool,
        message: Option<L>,
        severity: Option<Severity>,
        once_per_file: bool,
        confidence: Confidence,
        why: Option<L>,
    },
    Secret {
        filter: FileFilter,
        re: LazyRegex,
        jwt_role: Option<String>,
        min_entropy: f64,
        severity: Option<Severity>,
        env_name: Option<String>,
        message: Option<L>,
        confidence: Confidence,
        why: Option<L>,
    },
    Query {
        filter: FileFilter,
        query: LazyQuery,
        unless: Option<LazyQuery>,
        message: Option<L>,
        severity: Option<Severity>,
        once_per_file: bool,
        confidence: Confidence,
        why: Option<L>,
    },
    Builtin {
        name: String,
    },
}

pub struct CompiledRule {
    pub rule: Rule,
    pub detectors: Vec<CompiledDetector>,
}

const CODE_FILES: &[&str] = &["**/*.{js,jsx,mjs,cjs,ts,tsx,mts,cts}"];

impl CompiledRule {
    /// Compiles a rule that already passed [`Rule::validate`]: globs now,
    /// regexes and queries on first use.
    fn from_valid(rule: Rule) -> Result<Self> {
        let id = rule.id.clone();
        let base = rule.confidence;
        let mut detectors = Vec::new();
        for d in &rule.detect {
            let cd = match d {
                Detector::Regex {
                    filter,
                    pattern,
                    mask,
                    message,
                    severity,
                    once_per_file,
                    confidence,
                    why,
                } => CompiledDetector::Regex {
                    filter: FileFilter::compile(filter, &[]).with_context(|| id.clone())?,
                    re: LazyRegex::new(pattern),
                    mask: *mask,
                    message: message.clone(),
                    severity: *severity,
                    once_per_file: *once_per_file,
                    confidence: confidence.unwrap_or(base),
                    why: why.clone(),
                },
                Detector::Secret {
                    filter,
                    pattern,
                    jwt_role,
                    min_entropy,
                    severity,
                    env_name,
                    message,
                    confidence,
                    why,
                } => CompiledDetector::Secret {
                    filter: FileFilter::compile(filter, &[]).with_context(|| id.clone())?,
                    re: LazyRegex::new(pattern),
                    jwt_role: jwt_role.clone(),
                    min_entropy: *min_entropy,
                    severity: *severity,
                    env_name: env_name.clone(),
                    message: message.clone(),
                    confidence: confidence.unwrap_or(base),
                    why: why.clone(),
                },
                Detector::Query {
                    filter,
                    query,
                    unless,
                    message,
                    severity,
                    once_per_file,
                    confidence,
                    why,
                } => CompiledDetector::Query {
                    filter: FileFilter::compile(filter, CODE_FILES).with_context(|| id.clone())?,
                    query: LazyQuery::new(query),
                    unless: unless.as_deref().map(LazyQuery::new),
                    message: message.clone(),
                    severity: *severity,
                    once_per_file: *once_per_file,
                    confidence: confidence.unwrap_or(base),
                    why: why.clone(),
                },
                Detector::Builtin { name } => CompiledDetector::Builtin { name: name.clone() },
            };
            detectors.push(cd);
        }
        Ok(CompiledRule { rule, detectors })
    }

    /// Validates and compiles a rule, regexes and queries included.
    pub fn compile(rule: Rule) -> Result<Self> {
        rule.validate().map_err(|e| anyhow!(e))?;
        let compiled = CompiledRule::from_valid(rule)?;
        compiled.check()?;
        Ok(compiled)
    }

    /// Compiles every regex and query now. Bundled rules are checked by
    /// tests; user-supplied rules by [`RuleSet::from_rules`].
    pub fn check(&self) -> Result<()> {
        let id = &self.rule.id;
        for d in &self.detectors {
            match d {
                CompiledDetector::Regex { filter, re, .. }
                | CompiledDetector::Secret { filter, re, .. } => {
                    re.check().with_context(|| id.clone())?;
                    for r in filter.must.iter().chain(&filter.must_not) {
                        r.check().with_context(|| id.clone())?;
                    }
                }
                CompiledDetector::Query {
                    filter,
                    query,
                    unless,
                    ..
                } => {
                    query.check().with_context(|| id.clone())?;
                    if let Some(u) = unless {
                        u.check().with_context(|| format!("{id}: unless"))?;
                    }
                    for r in filter.must.iter().chain(&filter.must_not) {
                        r.check().with_context(|| id.clone())?;
                    }
                }
                CompiledDetector::Builtin { .. } => {}
            }
        }
        Ok(())
    }
}

pub struct RuleSet {
    pub rules: Vec<CompiledRule>,
}

impl RuleSet {
    /// Validates and compiles rules (regexes and queries included), sorted
    /// by id. Use it for rules that did not go through `build.rs`.
    pub fn from_rules(rules: Vec<Rule>) -> Result<Self> {
        let rules = crate::rule_spec::sorted_unique(rules).map_err(|e| anyhow!(e))?;
        let rules = rules
            .into_iter()
            .map(|r| {
                let id = r.id.clone();
                CompiledRule::compile(r).with_context(|| format!("in rule {id}"))
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(RuleSet { rules })
    }

    /// Reads rules validated at build time from JSON (see `build.rs`).
    fn from_prevalidated_json(json: &str) -> Result<Self> {
        let rules: Vec<Rule> = serde_json::from_str(json).context("reading the bundled rules")?;
        let rules = rules
            .into_iter()
            .map(CompiledRule::from_valid)
            .collect::<Result<Vec<_>>>()?;
        Ok(RuleSet { rules })
    }

    pub fn get(&self, id: &str) -> Option<&CompiledRule> {
        self.rules
            .iter()
            .find(|r| r.rule.id.eq_ignore_ascii_case(id))
    }
}

/// The rules shipped with Lockpick, read once.
pub fn builtin_rules() -> &'static RuleSet {
    static SET: OnceLock<RuleSet> = OnceLock::new();
    SET.get_or_init(|| {
        RuleSet::from_prevalidated_json(crate::embedded::RULES_JSON)
            .expect("bundled rules are validated by build.rs")
    })
}

/// Short digest of the bundled rule set, shown in reports (`tool.rules`).
pub fn builtin_rules_digest() -> &'static str {
    crate::embedded::RULES_DIGEST
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bundled_regex_and_query_compiles() {
        for r in &builtin_rules().rules {
            r.check().unwrap();
        }
    }

    #[test]
    fn rejects_a_bad_rule_at_runtime_too() {
        let mut rule = builtin_rules().rules[0].rule.clone();
        rule.id = "nope".into();
        assert!(RuleSet::from_rules(vec![rule]).is_err());
        let mut rule = builtin_rules().rules[0].rule.clone();
        rule.detect = vec![Detector::Regex {
            filter: FileFilterSpec::default(),
            pattern: "(".into(),
            mask: false,
            message: None,
            severity: None,
            once_per_file: false,
            confidence: None,
            why: None,
        }];
        assert!(RuleSet::from_rules(vec![rule]).is_err());
    }
}
