// SPDX-License-Identifier: AGPL-3.0-only
//! Declarative rules: the YAML schema and its compiled form.
//!
//! A rule is metadata (id, severity, classification, explanations at three
//! levels in two languages, how to fix) plus one or more detectors.
//! Detectors are regexes, secret patterns, tree-sitter queries, or named
//! built-in analyzers for things a single file can't tell (e.g. "this table
//! never gets RLS in any migration"). `rules/README.md` documents the format.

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

/// A rule as written in `rules/*.yaml` (format 2).
#[derive(Debug, Deserialize)]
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
    detect: Vec<Detector>,
    tests: RuleTests,
}

/// The same explanation written for three readers.
#[derive(Clone, Debug, Default, Deserialize)]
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

#[derive(Debug, Deserialize)]
#[serde(from = "RuleFile")]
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
            detect: r.detect,
            tests: r.tests,
            format: r.format,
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExplainLevel {
    Plain,
    #[default]
    Dev,
    Audit,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleTests {
    /// Every case here must produce at least one finding of this rule.
    pub positive: Vec<TestCase>,
    /// No case here may produce a finding of this rule.
    pub negative: Vec<TestCase>,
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
    "public-env-secret",
    "supabase-edge-admin",
    "supabase-verify-jwt-off",
    "postgres-definer-search-path",
];

impl CompiledRule {
    pub fn compile(rule: Rule) -> Result<Self> {
        let id = rule.id.clone();
        if !Regex::new(r"^LP-[A-Z]+-\d{3}$").unwrap().is_match(&id) {
            bail!("rule id {id:?} must look like LP-ABC-001");
        }
        validate_metadata(&rule)?;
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

fn validate_metadata(rule: &Rule) -> Result<()> {
    let id = &rule.id;
    if rule.format != RULE_FORMAT {
        bail!(
            "{id}: rule format {} is not supported (this engine reads format {RULE_FORMAT})",
            rule.format
        );
    }
    if !Regex::new(r"^[a-z0-9]+(?:-[a-z0-9]+)*$")
        .unwrap()
        .is_match(&rule.name)
    {
        bail!("{id}: name {:?} must be kebab-case", rule.name);
    }
    if !CATEGORIES.contains(&rule.category.as_str()) {
        bail!(
            "{id}: unknown category {:?} (known: {})",
            rule.category,
            CATEGORIES.join(", ")
        );
    }
    if rule.stack.is_empty() {
        bail!("{id}: `stack` needs at least one entry (use `any` for every stack)");
    }
    for s in &rule.stack {
        if !STACKS.contains(&s.as_str()) {
            bail!("{id}: unknown stack {s:?} (known: {})", STACKS.join(", "));
        }
    }
    if rule.cwe.is_empty() {
        bail!("{id}: `cwe` needs at least one CWE id");
    }
    let cwe = Regex::new(r"^CWE-[1-9]\d{0,4}$").unwrap();
    if let Some(bad) = rule.cwe.iter().find(|c| !cwe.is_match(c)) {
        bail!("{id}: {bad:?} is not a CWE id like CWE-862");
    }
    if rule.owasp.is_empty() {
        bail!("{id}: `owasp` needs at least one OWASP Top 10 id");
    }
    let owasp = Regex::new(r"^(?:A(?:0[1-9]|10):2021|API(?:[1-9]|10):2023)$").unwrap();
    if let Some(bad) = rule.owasp.iter().find(|o| !owasp.is_match(o)) {
        bail!("{id}: {bad:?} is not an OWASP id like A01:2021 or API1:2023");
    }
    let e = &rule.explanation;
    for (what, l) in [
        ("title", &rule.title),
        ("explain.plain", &e.plain),
        ("explain.dev", &e.dev),
        ("explain.audit", &e.audit),
        ("attack", &rule.attack),
        ("fix", &rule.fix),
    ] {
        if l.en.trim().is_empty() || l.pt.trim().is_empty() {
            bail!("{id}: {what} needs both `en` and `pt`");
        }
    }
    if e.plain == e.dev || e.dev == e.audit || e.plain == e.audit {
        bail!("{id}: the three explanation levels must be written for different readers");
    }
    if rule.tests.positive.is_empty() || rule.tests.negative.is_empty() {
        bail!("{id}: needs at least one `tests.positive` and one `tests.negative` case");
    }
    for case in rule.tests.positive.iter().chain(&rule.tests.negative) {
        if case.files.is_empty() {
            bail!("{id}: every test case needs at least one file");
        }
    }
    if let Some(r) = rule.references.iter().find(|r| !r.starts_with("https://")) {
        bail!("{id}: reference {r:?} must be an https:// link");
    }
    Ok(())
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
