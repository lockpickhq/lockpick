// SPDX-License-Identifier: AGPL-3.0-only
//! Declarative rules: the YAML schema and its compiled form.
//!
//! A rule is metadata (id, severity, explanations in two languages, how to
//! fix) plus one or more detectors. Detectors are regexes, secret patterns,
//! tree-sitter queries, or named built-in analyzers for things a single file
//! can't tell (e.g. "this table never gets RLS in any migration").

use crate::i18n::L;
use crate::lang::Grammar;
use crate::model::{Confidence, Severity};
use anyhow::{anyhow, bail, Context, Result};
use globset::{Glob, GlobSet, GlobSetBuilder};
use regex::Regex;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::OnceLock;
use tree_sitter::Query;

#[derive(Debug, Deserialize)]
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

#[derive(Debug, Default, Deserialize)]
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
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TestCase {
    #[serde(default)]
    pub name: Option<String>,
    pub files: BTreeMap<String, String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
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
#[derive(Debug, Default, Deserialize)]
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

#[derive(Debug, Deserialize)]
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

pub struct FileFilter {
    files: Option<GlobSet>,
    exclude: GlobSet,
    must: Vec<Regex>,
    must_not: Vec<Regex>,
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
        let res = |pats: &[String]| -> Result<Vec<Regex>> {
            pats.iter()
                .map(|p| Regex::new(p).with_context(|| format!("bad regex {p:?}")))
                .collect()
        };
        Ok(FileFilter {
            files,
            exclude: globs(&spec.exclude)?,
            must: res(&spec.file_must_match)?,
            must_not: res(&spec.file_must_not_match)?,
            scope: spec.scope,
            include_bundles: spec.include_bundles,
            committed_only: spec.committed_only,
        })
    }

    /// Cheap path-level check.
    pub fn accepts_path(&self, rel: &str) -> bool {
        self.files.as_ref().is_none_or(|g| g.is_match(rel)) && !self.exclude.is_match(rel)
    }

    /// Content-level check (run after `accepts_path`).
    pub fn accepts_content(&self, content: &str) -> bool {
        self.must.iter().all(|r| r.is_match(content))
            && !self.must_not.iter().any(|r| r.is_match(content))
    }
}

pub enum CompiledDetector {
    Regex {
        filter: FileFilter,
        re: Regex,
        mask: bool,
        message: Option<L>,
        severity: Option<Severity>,
        once_per_file: bool,
    },
    Secret {
        filter: FileFilter,
        re: Regex,
        jwt_role: Option<String>,
        min_entropy: f64,
        severity: Option<Severity>,
        env_name: Option<String>,
        message: Option<L>,
    },
    Query {
        filter: FileFilter,
        queries: Vec<(Grammar, Query)>,
        message: Option<L>,
        severity: Option<Severity>,
        once_per_file: bool,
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

pub const BUILTINS: &[&str] = &[
    "supabase-rls",
    "supabase-permissive-policy",
    "supabase-insecure-view",
    "env-committed",
    "public-dotfiles",
    "security-headers",
    "osv-dependencies",
];

impl CompiledRule {
    pub fn compile(rule: Rule) -> Result<Self> {
        let id = rule.id.clone();
        if !Regex::new(r"^LP-[A-Z]+-\d{3}$").unwrap().is_match(&id) {
            bail!("rule id {id:?} must look like LP-ABC-001");
        }
        for (what, l) in [
            ("title", &rule.title),
            ("explain", &rule.explain),
            ("attack", &rule.attack),
            ("fix", &rule.fix),
        ] {
            if l.en.trim().is_empty() || l.pt.trim().is_empty() {
                bail!("{id}: {what} needs both `en` and `pt`");
            }
        }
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
                } => CompiledDetector::Regex {
                    filter: FileFilter::compile(filter, &[])?,
                    re: Regex::new(pattern).with_context(|| format!("{id}: bad pattern"))?,
                    mask: *mask,
                    message: message.clone(),
                    severity: *severity,
                    once_per_file: *once_per_file,
                },
                Detector::Secret {
                    filter,
                    pattern,
                    jwt_role,
                    min_entropy,
                    severity,
                    env_name,
                    message,
                } => CompiledDetector::Secret {
                    filter: FileFilter::compile(filter, &[])?,
                    re: Regex::new(pattern).with_context(|| format!("{id}: bad pattern"))?,
                    jwt_role: jwt_role.clone(),
                    min_entropy: *min_entropy,
                    severity: *severity,
                    env_name: env_name.clone(),
                    message: message.clone(),
                },
                Detector::Query {
                    filter,
                    query,
                    message,
                    severity,
                    once_per_file,
                } => {
                    let mut queries = Vec::new();
                    for g in Grammar::CODE {
                        let q = Query::new(&g.language(), query)
                            .map_err(|e| anyhow!("{id}: query does not compile for {g:?}: {e}"))?;
                        queries.push((g, q));
                    }
                    CompiledDetector::Query {
                        filter: FileFilter::compile(filter, CODE_FILES)?,
                        queries,
                        message: message.clone(),
                        severity: *severity,
                        once_per_file: *once_per_file,
                    }
                }
                Detector::Builtin { name } => {
                    if !BUILTINS.contains(&name.as_str()) {
                        bail!("{id}: unknown builtin {name:?}");
                    }
                    CompiledDetector::Builtin { name: name.clone() }
                }
            };
            detectors.push(cd);
        }
        if detectors.is_empty() {
            bail!("{id}: needs at least one detector");
        }
        Ok(CompiledRule { rule, detectors })
    }
}

pub struct RuleSet {
    pub rules: Vec<CompiledRule>,
}

impl RuleSet {
    /// Parses and compiles a set of `(file name, yaml)` pairs.
    pub fn from_sources(sources: &[(&str, &str)]) -> Result<Self> {
        let mut rules = Vec::new();
        for (file, src) in sources {
            let rule: Rule =
                serde_yaml::from_str(src).with_context(|| format!("parsing rule file {file}"))?;
            rules.push(CompiledRule::compile(rule).with_context(|| format!("in {file}"))?);
        }
        rules.sort_by(|a, b| a.rule.id.cmp(&b.rule.id));
        for w in rules.windows(2) {
            if w[0].rule.id == w[1].rule.id {
                bail!("duplicate rule id {}", w[0].rule.id);
            }
        }
        Ok(RuleSet { rules })
    }

    pub fn get(&self, id: &str) -> Option<&CompiledRule> {
        self.rules
            .iter()
            .find(|r| r.rule.id.eq_ignore_ascii_case(id))
    }
}

/// The rules shipped with Lockpick, compiled once.
pub fn builtin_rules() -> &'static RuleSet {
    static SET: OnceLock<RuleSet> = OnceLock::new();
    SET.get_or_init(|| {
        RuleSet::from_sources(crate::embedded::RULE_FILES)
            .expect("bundled rules are validated by tests")
    })
}
