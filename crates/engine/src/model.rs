// SPDX-License-Identifier: AGPL-3.0-only
//! Findings and reports produced by a scan.

use crate::i18n::L;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    str::FromStr,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Info,
    Low,
    Medium,
    High,
    Critical,
}

impl Severity {
    pub const ALL_DESC: [Severity; 5] = [
        Severity::Critical,
        Severity::High,
        Severity::Medium,
        Severity::Low,
        Severity::Info,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Info => "info",
            Severity::Low => "low",
            Severity::Medium => "medium",
            Severity::High => "high",
            Severity::Critical => "critical",
        }
    }

    pub fn label(self) -> L {
        match self {
            Severity::Critical => L::new("CRITICAL", "CRÍTICA"),
            Severity::High => L::new("HIGH", "ALTA"),
            Severity::Medium => L::new("MEDIUM", "MÉDIA"),
            Severity::Low => L::new("LOW", "BAIXA"),
            Severity::Info => L::new("INFO", "INFO"),
        }
    }

    /// CVSS-like score used by SARIF consumers (GitHub code scanning).
    pub fn score(self) -> &'static str {
        match self {
            Severity::Critical => "9.5",
            Severity::High => "8.0",
            Severity::Medium => "5.5",
            Severity::Low => "3.0",
            Severity::Info => "0.0",
        }
    }
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Severity {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            "info" => Ok(Severity::Info),
            "low" => Ok(Severity::Low),
            "medium" | "moderate" => Ok(Severity::Medium),
            "high" => Ok(Severity::High),
            "critical" => Ok(Severity::Critical),
            _ => Err(format!("unknown severity {s:?}")),
        }
    }
}

/// How sure Lockpick is that a finding is real. Ordered: `Low < Medium < High`.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum Confidence {
    Low,
    Medium,
    #[default]
    High,
}

impl Confidence {
    pub fn as_str(self) -> &'static str {
        match self {
            Confidence::Low => "low",
            Confidence::Medium => "medium",
            Confidence::High => "high",
        }
    }

    pub fn label(self) -> L {
        match self {
            Confidence::Low => L::new("low", "baixa"),
            Confidence::Medium => L::new("medium", "média"),
            Confidence::High => L::new("high", "alta"),
        }
    }

    /// One step less sure (`Low` stays `Low`).
    pub fn lower(self) -> Confidence {
        match self {
            Confidence::High => Confidence::Medium,
            _ => Confidence::Low,
        }
    }
}

impl fmt::Display for Confidence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Confidence {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            "low" => Ok(Confidence::Low),
            "medium" => Ok(Confidence::Medium),
            "high" => Ok(Confidence::High),
            _ => Err(format!("unknown confidence {s:?}")),
        }
    }
}

/// One line of source shown as proof.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnippetLine {
    pub line: usize,
    pub text: String,
    pub highlight: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Finding {
    pub rule_id: String,
    pub severity: Severity,
    /// Path relative to the scanned folder, always with `/` separators.
    pub file: String,
    pub line: usize,
    pub column: usize,
    /// The exact code that triggered the rule (secrets are masked).
    pub snippet: Vec<SnippetLine>,
    /// Finding-specific detail, added to the rule title.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<L>,
    /// What an attacker can do with this, concretely.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evidence: Option<L>,
    /// True when the code ships to every visitor's browser.
    pub client_exposed: bool,
    /// How sure Lockpick is about this one finding: the rule's (or the
    /// detector's) confidence, lowered in test and example files.
    #[serde(default)]
    pub confidence: Confidence,
    /// "Why is this a finding?": the facts the scan saw, in order (what
    /// matched and where, what it looked for and did not find).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub why: Vec<L>,
    pub fingerprint: String,
    /// Machine-readable details used by fixers (table name, variable, ...).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub meta: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Report {
    pub root: String,
    pub findings: Vec<Finding>,
    pub files_scanned: usize,
    pub rules_run: usize,
    pub duration_ms: u128,
    pub stats: ScanStats,
    /// What made the folder look like a project. `None` in reports saved
    /// before v0.2, which are treated as projects.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<ProjectInfo>,
    /// Files that could not be read, and why. The scan goes on without them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skipped: Vec<Skipped>,
    /// Score category of every rule that ran (empty before v0.2).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub rule_categories: BTreeMap<String, Category>,
    /// The advisory base the dependency check used (`None` when it did not
    /// run, and in reports saved before v0.2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub advisory_db: Option<AdvisoryDbInfo>,
    /// What the project's settings (`lockpick.toml`) hid from this report,
    /// so no output can look clean when something was left out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden: Vec<Hidden>,
    /// What the reader must know about how the scan ran: a check that did
    /// not run, a history that was cut short. Every output shows them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notices: Vec<Notice>,
}

/// One thing about the scan itself, e.g. "the Supabase checks did not run".
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Notice {
    /// Stable id, e.g. `supabase-not-detected`, `shallow-history`.
    pub code: String,
    pub en: String,
    pub pt: String,
}

impl Notice {
    pub fn new(code: &str, en: impl Into<String>, pt: impl Into<String>) -> Self {
        Notice {
            code: code.into(),
            en: en.into(),
            pt: pt.into(),
        }
    }

    pub fn text(&self, lang: crate::i18n::Lang) -> &str {
        match lang {
            crate::i18n::Lang::Pt => &self.pt,
            _ => &self.en,
        }
    }
}

/// One setting that hides findings: an exception or a `[paths] ignore` glob.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hidden {
    pub kind: HiddenKind,
    /// The rule an exception applies to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
    /// The exception's `path`, or the ignore glob.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fingerprint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// Last day an exception holds (YYYY-MM-DD).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires: Option<String>,
    /// Findings it hid in this scan.
    pub count: usize,
    /// The worst of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worst: Option<Severity>,
    /// How many of them were critical.
    #[serde(default, skip_serializing_if = "is_zero_usize")]
    pub critical: usize,
}

fn is_zero_usize(n: &usize) -> bool {
    *n == 0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HiddenKind {
    Exception,
    Ignore,
}

impl Report {
    /// Findings the project's settings hid.
    pub fn hidden_count(&self) -> usize {
        self.hidden.iter().map(|h| h.count).sum()
    }
}

/// Which OSV base a scan matched packages against, and how old it is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdvisoryDbInfo {
    /// `YYYY-MM-DD` the base was built (UTC).
    pub date: String,
    /// Unix seconds the base was built.
    pub generated: u64,
    pub advisories: usize,
    pub source: DbSource,
}

/// Where the advisories of a scan come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DbSource {
    /// Built into the binary (top packages).
    Bundled,
    /// Installed with `lockpick db update`.
    Downloaded,
}

/// What was looked at, for the "what we checked" lines of a report.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ScanStats {
    pub sql_files: usize,
    pub tables: usize,
    pub packages: usize,
    pub secret_rules: usize,
    pub code_rules: usize,
}

/// Why a folder counts as a project (M-Q2): an empty folder gets no score.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectInfo {
    pub detected: bool,
    /// Files that made it a project (`package.json`, `supabase/config.toml`, ...).
    #[serde(default)]
    pub markers: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SkipReason {
    /// Larger than the read limit.
    TooLarge,
    /// The path is not valid Unicode, so it cannot be reported or fixed safely.
    NotUtf8Name,
    /// The operating system refused to read it.
    Unreadable,
    /// The path is too long for this system.
    PathTooLong,
    /// The folder walk failed here (permissions, a link loop, ...).
    WalkError,
    #[serde(other)]
    Other,
}

impl SkipReason {
    pub fn as_str(self) -> &'static str {
        match self {
            SkipReason::TooLarge => "too-large",
            SkipReason::NotUtf8Name => "not-utf8-name",
            SkipReason::Unreadable => "unreadable",
            SkipReason::PathTooLong => "path-too-long",
            SkipReason::WalkError => "walk-error",
            SkipReason::Other => "other",
        }
    }
}

/// A file the scan could not look at.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Skipped {
    /// Relative path with `/` separators (lossy if the name is not Unicode).
    pub path: String,
    pub reason: SkipReason,
}

/// What a score category covers. A rule's `category` maps to one of these
/// (see [`Category::from_rule`]); the report scores each one separately.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Category {
    /// Row Level Security, policies, database and storage rules.
    Data,
    Secrets,
    /// Routes and authentication.
    Auth,
    Payments,
    Dependencies,
    Config,
    /// AI keys and routes that run up a bill.
    AiCost,
    /// Personal data (LGPD).
    Privacy,
    #[serde(other)]
    Other,
}

impl Category {
    /// Report order.
    pub const ALL: [Category; 9] = [
        Category::Data,
        Category::Secrets,
        Category::Auth,
        Category::Payments,
        Category::Dependencies,
        Category::Config,
        Category::AiCost,
        Category::Privacy,
        Category::Other,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Category::Data => "data",
            Category::Secrets => "secrets",
            Category::Auth => "auth",
            Category::Payments => "payments",
            Category::Dependencies => "dependencies",
            Category::Config => "config",
            Category::AiCost => "ai-cost",
            Category::Privacy => "privacy",
            Category::Other => "other",
        }
    }

    pub fn label(self) -> L {
        match self {
            Category::Data => L::new("Data", "Dados"),
            Category::Secrets => L::new("Secrets", "Segredos"),
            Category::Auth => L::new("Routes and auth", "Rotas e auth"),
            Category::Payments => L::new("Payments", "Pagamentos"),
            Category::Dependencies => L::new("Dependencies", "Dependências"),
            Category::Config => L::new("Config", "Configuração"),
            Category::AiCost => L::new("AI cost", "Custo de IA"),
            Category::Privacy => L::new("Privacy (LGPD)", "Privacidade (LGPD)"),
            Category::Other => L::new("Other", "Outros"),
        }
    }

    /// Weight in the overall score.
    pub fn weight(self) -> u32 {
        match self {
            Category::Data | Category::Secrets => 2,
            _ => 1,
        }
    }

    /// The score category for a rule's `category` field. Rule format 2 uses
    /// the category ids themselves; format 1 named stacks (`supabase`,
    /// `nextjs`, ...), which map to what they protect. Anything else falls
    /// back to the rule id's group.
    pub fn from_rule(category: &str, rule_id: &str) -> Category {
        match category {
            "data" | "supabase" | "firebase" => Category::Data,
            "secrets" => Category::Secrets,
            "auth" | "nextjs" => Category::Auth,
            "payments" => Category::Payments,
            "dependencies" => Category::Dependencies,
            "config" => Category::Config,
            "ai-cost" => Category::AiCost,
            "privacy" => Category::Privacy,
            "other" => Category::Other,
            _ => Category::from_rule_id(rule_id),
        }
    }

    /// Best guess from a rule id alone (`LP-SUPA-001` -> data), for reports
    /// saved before categories were recorded.
    pub fn from_rule_id(rule_id: &str) -> Category {
        match rule_id.split('-').nth(1).unwrap_or("") {
            "SUPA" | "FB" => Category::Data,
            "SEC" => Category::Secrets,
            "API" => Category::Auth,
            "STRIPE" => Category::Payments,
            "DEP" => Category::Dependencies,
            "CFG" => Category::Config,
            _ => Category::Other,
        }
    }
}

impl fmt::Display for Category {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Penalty of the first finding of a severity inside a category.
pub fn weight(s: Severity) -> f64 {
    match s {
        Severity::Critical => 60.0,
        Severity::High => 30.0,
        Severity::Medium => 12.0,
        Severity::Low => 4.0,
        Severity::Info => 0.0,
    }
}

/// Score of one category in tenths of a point (0-1000), from its findings'
/// severities (ADR 0001, 1.5). Logarithmic in the count (the 10th critical
/// costs little more than the 9th) and never 0, so every fix raises it.
pub fn category_tenths(severities: impl IntoIterator<Item = Severity>) -> u32 {
    let mut counts = [0u32; 5];
    for s in severities {
        counts[s as usize] += 1;
    }
    let penalty: f64 = Severity::ALL_DESC
        .iter()
        .map(|&s| weight(s) * (1.0 + f64::from(counts[s as usize])).log2())
        .sum();
    (1000.0 * 40.0 / (40.0 + penalty)).round() as u32
}

/// [`category_tenths`] rounded to a whole 0-100 score: one critical alone
/// gives 40, one high 57, one medium 77, one low 91.
pub fn category_score(severities: impl IntoIterator<Item = Severity>) -> u32 {
    (category_tenths(severities) + 5) / 10
}

/// Letter grade for a 0-100 score.
pub fn grade(score: u32) -> &'static str {
    match score {
        97.. => "A+",
        90.. => "A",
        75.. => "B",
        60.. => "C",
        40.. => "D",
        _ => "F",
    }
}

/// Shown instead of a grade when there is nothing to score.
pub const NO_GRADE: &str = "—";

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CategoryScore {
    pub category: Category,
    pub score: u32,
    /// The same score in tenths (0-1000). Many findings of one kind can
    /// leave `score` unchanged after a fix; this still moves, for deltas.
    pub tenths: u32,
    pub grade: &'static str,
    /// Findings in this category.
    pub findings: usize,
    pub worst: Option<Severity>,
}

/// The whole score: one entry per category plus the overall grade.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Scorecard {
    /// `None` when the folder is not a project (nothing to score).
    pub overall: Option<u32>,
    pub grade: Option<&'static str>,
    /// Categories with at least one rule that ran, in [`Category::ALL`] order.
    pub categories: Vec<CategoryScore>,
}

impl Scorecard {
    pub fn category(&self, c: Category) -> Option<&CategoryScore> {
        self.categories.iter().find(|s| s.category == c)
    }
}

/// The findings of one rule: one entry of the grouped report.
#[derive(Clone, Debug)]
pub struct Group<'a> {
    pub rule_id: &'a str,
    /// Worst severity among its findings.
    pub severity: Severity,
    /// In report order.
    pub findings: Vec<&'a Finding>,
}

/// The v0.1 rules covered these; a report saved before v0.2 does not say.
const V1_CATEGORIES: [Category; 6] = [
    Category::Data,
    Category::Secrets,
    Category::Auth,
    Category::Payments,
    Category::Dependencies,
    Category::Config,
];

impl Report {
    /// False when the folder has nothing to scan (M-Q2).
    pub fn is_project(&self) -> bool {
        self.project.as_ref().is_none_or(|p| p.detected)
    }

    pub fn count(&self, sev: Severity) -> usize {
        self.findings.iter().filter(|f| f.severity == sev).count()
    }

    pub fn max_severity(&self) -> Option<Severity> {
        self.findings.iter().map(|f| f.severity).max()
    }

    /// Score category of a rule that ran in this scan.
    pub fn category_of(&self, rule_id: &str) -> Category {
        self.rule_categories
            .get(rule_id)
            .copied()
            .unwrap_or_else(|| Category::from_rule_id(rule_id))
    }

    /// Findings grouped by rule, worst first. `groups().len()` is the one
    /// "N problems" number every output uses (C1).
    pub fn groups(&self) -> Vec<Group<'_>> {
        let mut out: Vec<Group> = Vec::new();
        for f in &self.findings {
            match out.iter_mut().find(|g| g.rule_id == f.rule_id) {
                Some(g) => {
                    g.severity = g.severity.max(f.severity);
                    g.findings.push(f);
                }
                None => out.push(Group {
                    rule_id: &f.rule_id,
                    severity: f.severity,
                    findings: vec![f],
                }),
            }
        }
        out.sort_by(|a, b| b.severity.cmp(&a.severity).then(a.rule_id.cmp(b.rule_id)));
        out
    }

    /// Distinct problems: one per rule, at its worst severity.
    pub fn problems(&self) -> Vec<(&str, Severity)> {
        self.groups()
            .into_iter()
            .map(|g| (g.rule_id, g.severity))
            .collect()
    }

    /// Score per category and overall (ADR 0001, section 1.5).
    pub fn scorecard(&self) -> Scorecard {
        if !self.is_project() {
            return Scorecard {
                overall: None,
                grade: None,
                categories: Vec::new(),
            };
        }
        let mut in_play: BTreeSet<Category> = self.rule_categories.values().copied().collect();
        if self.rule_categories.is_empty() {
            in_play.extend(V1_CATEGORIES);
        }
        let mut per: BTreeMap<Category, Vec<Severity>> = BTreeMap::new();
        for f in &self.findings {
            let c = self.category_of(&f.rule_id);
            in_play.insert(c);
            per.entry(c).or_default().push(f.severity);
        }
        let categories: Vec<CategoryScore> = Category::ALL
            .iter()
            .filter(|c| in_play.contains(c))
            .map(|&c| {
                let sevs = per.remove(&c).unwrap_or_default();
                let tenths = category_tenths(sevs.iter().copied());
                let score = (tenths + 5) / 10;
                CategoryScore {
                    category: c,
                    score,
                    tenths,
                    grade: grade(score),
                    findings: sevs.len(),
                    worst: sevs.iter().copied().max(),
                }
            })
            .collect();
        let (sum, weights) = categories.iter().fold((0u32, 0u32), |(s, w), c| {
            (s + c.score * c.category.weight(), w + c.category.weight())
        });
        let mean = if weights == 0 {
            100
        } else {
            (f64::from(sum) / f64::from(weights)).round() as u32
        };
        let worst = categories.iter().map(|c| c.score).min().unwrap_or(100);
        let overall = mean.min(worst + 25).min(100);
        Scorecard {
            overall: Some(overall),
            grade: Some(grade(overall)),
            categories,
        }
    }

    /// Overall 0-100 score and letter grade, or `(0, NO_GRADE)` for a folder
    /// with nothing to scan. A clean scan is not a security proof.
    pub fn score(&self) -> (u32, &'static str) {
        let card = self.scorecard();
        match (card.overall, card.grade) {
            (Some(s), Some(g)) => (s, g),
            _ => (0, NO_GRADE),
        }
    }

    /// Replaces the absolute root with `.`, for reports that leave the machine.
    pub fn redact_root(&mut self) {
        self.root = ".".to_string();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn category_score_is_logarithmic_and_never_saturates() {
        use Severity::*;
        assert_eq!(category_score([]), 100);
        assert_eq!(category_score([Critical]), 40);
        assert_eq!(category_score([High]), 57);
        assert_eq!(category_score([Medium]), 77);
        assert_eq!(category_score([Low]), 91);
        assert_eq!(category_score([Info]), 100);
        // Removing any finding raises the score: in whole points for a
        // few findings, in tenths for up to 25 of one severity.
        for sev in [Critical, High, Medium, Low] {
            let tenths = |n| category_tenths(std::iter::repeat_n(sev, n));
            let whole = |n| category_score(std::iter::repeat_n(sev, n));
            for n in 1..=25 {
                assert!(tenths(n - 1) > tenths(n), "{sev}: {n}");
            }
            for n in 1..=5 {
                assert!(whole(n - 1) > whole(n), "{sev}: {n}");
            }
            assert!(whole(1000) > 0);
        }
        // The 10th critical costs less than the 1st.
        let first = 100 - category_score([Critical]);
        let tenth = category_score(std::iter::repeat_n(Critical, 9))
            - category_score(std::iter::repeat_n(Critical, 10));
        assert!(tenth < first);
    }

    #[test]
    fn maps_old_and_new_categories() {
        assert_eq!(
            Category::from_rule("supabase", "LP-SUPA-001"),
            Category::Data
        );
        assert_eq!(Category::from_rule("nextjs", "LP-API-001"), Category::Auth);
        assert_eq!(Category::from_rule("ai-cost", "LP-X-001"), Category::AiCost);
        assert_eq!(Category::from_rule("other", "LP-SEC-001"), Category::Other);
        assert_eq!(
            Category::from_rule("weird", "LP-SEC-001"),
            Category::Secrets
        );
        for c in Category::ALL {
            assert_eq!(Category::from_rule(c.as_str(), "LP-ZZ-001"), c);
            let json = serde_json::to_string(&c).unwrap();
            assert_eq!(json, format!("\"{}\"", c.as_str()));
        }
    }
}
