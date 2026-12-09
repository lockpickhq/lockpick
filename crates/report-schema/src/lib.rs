// SPDX-License-Identifier: AGPL-3.0-only
//! # Lockpick report, `lockpick.report.v1`
//!
//! The JSON document a scan produces: the same contract for the CLI, the
//! desktop app, the GitHub Action and the cloud (ADR 0001, section 1).
//!
//! Inside v1 every change is additive: a new field is optional or has a
//! default, and readers ignore fields they do not know (no type here uses
//! `deny_unknown_fields`). An enum value a reader does not know (a new
//! category, a new skip reason) reads as `other`.
//!
//! ```
//! let text = r#"{"schema":"lockpick.report.v1","tool":{"name":"lockpick","version":"0.2.0","rules":"9f2c"},
//!   "lang":"en","root":".","status":"empty","project":{"detected":false,"markers":[]},
//!   "stats":{"files_scanned":0,"files_skipped":0,"rules_run":24,"duration_ms":3},
//!   "score":null,"summary":{"findings":0,"groups":0,
//!   "by_severity":{"critical":0,"high":0,"medium":0,"low":0,"info":0},"fixable":0}}"#;
//! let report: lockpick_report_schema::Report = serde_json::from_str(text).unwrap();
//! report.check().unwrap();
//! assert!(report.score.is_none());
//! ```

use serde::{Deserialize, Serialize};

/// Value of [`Report::schema`].
pub const SCHEMA_ID: &str = "lockpick.report.v1";

/// Where the JSON Schema of this version is published.
pub const SCHEMA_URL: &str = "https://getlockpick.com/schema/report.v1.json";

/// The JSON Schema (draft 2020-12) of this version, as published.
pub const JSON_SCHEMA: &str = include_str!("../schema/report.v1.json");

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[cfg_attr(test, schemars(title = "Lockpick report v1"))]
pub struct Report {
    /// Always `lockpick.report.v1`.
    pub schema: String,
    pub tool: Tool,
    /// Language of the texts (`title`, `explain`, ...): `en` or `pt`.
    pub lang: String,
    /// The scanned folder as the user gave it, with `/` separators. The only
    /// absolute path in the report: anything published off the machine uses
    /// `.` instead (see [`Report::redact_root`]).
    pub root: String,
    pub status: Status,
    pub project: Project,
    pub stats: Stats,
    /// The OSV advisory base packages were checked against, when the
    /// dependency check ran.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub advisories: Option<Advisories>,
    /// Files the scan could not look at, and why.
    #[serde(default)]
    pub skipped: Vec<Skipped>,
    /// What the project's settings (`lockpick.toml`) hid from this report:
    /// every exception in force, and each `[paths] ignore` glob that hid
    /// something. `summary.hidden` is the total. Left out when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden: Vec<Hidden>,
    /// What the reader must know about how the scan ran: a check that did
    /// not run for lack of evidence, a git history cut short by a shallow
    /// clone. Left out when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notices: Vec<Notice>,
    /// `null` when `status` is `empty`: a folder with no project gets no grade.
    pub score: Option<Score>,
    /// Every count shown anywhere comes from here.
    pub summary: Summary,
    /// Findings grouped by rule, worst first.
    #[serde(default)]
    pub groups: Vec<Group>,
    /// Ordered by severity (worst first), rule, file, line, column.
    #[serde(default)]
    pub findings: Vec<Finding>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Tool {
    /// `lockpick`.
    pub name: String,
    /// Engine version.
    pub version: String,
    /// Digest of the rule set that ran.
    pub rules: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    /// A project was scanned.
    Ok,
    /// Nothing to scan: no project markers, no score.
    Empty,
    #[serde(other)]
    Other,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Project {
    pub detected: bool,
    /// Why the folder looks like a project (`package.json`, `supabase/config.toml`, ...).
    #[serde(default)]
    pub markers: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Stats {
    pub files_scanned: u64,
    pub files_skipped: u64,
    pub rules_run: u64,
    pub duration_ms: u64,
    #[serde(default)]
    pub sql_files: u64,
    #[serde(default)]
    pub tables: u64,
    #[serde(default)]
    pub packages: u64,
    #[serde(default)]
    pub secret_rules: u64,
    #[serde(default)]
    pub code_rules: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Advisories {
    /// The day the base was built, `YYYY-MM-DD` (UTC).
    pub date: String,
    /// Advisories in it.
    pub count: u64,
    pub source: AdvisorySource,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum AdvisorySource {
    /// Built into lockpick: the most used packages.
    Bundled,
    /// The full base, installed with `lockpick db update` (signature verified).
    Downloaded,
    #[serde(other)]
    Other,
}

/// One thing about the scan itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Notice {
    /// Stable id: `supabase-not-detected`, `shallow-history`, ...
    pub code: String,
    /// In the report's language.
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Hidden {
    pub kind: HiddenKind,
    /// The rule an exception applies to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
    /// The exception's `path` glob, or the ignore glob.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// The one finding an exception names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fingerprint: Option<String>,
    /// Why the risk is accepted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// The last day an exception holds, `YYYY-MM-DD` (UTC).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires: Option<String>,
    /// Findings it hid in this scan.
    pub count: u64,
    /// The worst of them, `null` when it hid none.
    #[serde(default)]
    pub worst: Option<Severity>,
    /// How many of them were critical (absent when none).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub critical: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum HiddenKind {
    /// An `[[exceptions]]` entry (accepted risk with an end date).
    Exception,
    /// A `[paths] ignore` glob.
    Ignore,
    #[serde(other)]
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Skipped {
    /// Relative path with `/` separators.
    pub path: String,
    pub reason: SkipReason,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum SkipReason {
    TooLarge,
    NotUtf8Name,
    Unreadable,
    PathTooLong,
    WalkError,
    #[serde(other)]
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Score {
    /// 0-100: weighted mean of the categories, capped at the worst one + 25.
    pub overall: u32,
    /// `A+`, `A`, `B`, `C`, `D` or `F`.
    pub grade: String,
    /// Categories with at least one rule that ran, in fixed order.
    pub categories: Vec<CategoryScore>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct CategoryScore {
    pub id: Category,
    /// 0-100.
    pub score: u32,
    /// The same score in tenths (0-1000): it still moves when `score` does not.
    pub tenths: u32,
    pub grade: String,
    /// Findings in this category.
    pub findings: u64,
    /// Worst severity in this category, `null` when it has no findings.
    pub worst: Option<Severity>,
}

/// Score categories, in report order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Info,
    Low,
    Medium,
    High,
    Critical,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum Confidence {
    Low,
    Medium,
    High,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Summary {
    /// Locations (= `findings.length`).
    pub findings: u64,
    /// Distinct problems (= `groups.length`).
    pub groups: u64,
    /// Sums to `findings`.
    pub by_severity: BySeverity,
    /// Locations with an automatic fix.
    pub fixable: u64,
    /// Findings the project's settings hid (not in `findings`): a report
    /// with hidden findings is never "clean". Left out when 0.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub hidden: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct BySeverity {
    pub critical: u64,
    pub high: u64,
    pub medium: u64,
    pub low: u64,
    pub info: u64,
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

impl BySeverity {
    pub fn get(&self, s: Severity) -> u64 {
        match s {
            Severity::Critical => self.critical,
            Severity::High => self.high,
            Severity::Medium => self.medium,
            Severity::Low => self.low,
            Severity::Info => self.info,
        }
    }

    pub fn total(&self) -> u64 {
        self.critical + self.high + self.medium + self.low + self.info
    }
}

/// The findings of one rule.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Group {
    pub rule_id: String,
    /// Worst severity among its findings.
    pub severity: Severity,
    pub category: Category,
    /// The rule's title.
    pub title: String,
    pub count: u64,
    /// Its findings, in report order.
    pub fingerprints: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Finding {
    /// 32 hex digits. Stable across edits elsewhere in the file: it does not
    /// depend on line, column, severity, message or engine version.
    pub fingerprint: String,
    pub rule_id: String,
    pub severity: Severity,
    pub confidence: Confidence,
    pub category: Category,
    /// The rule's title plus this finding's own detail.
    pub title: String,
    /// Relative path with `/` separators.
    pub file: String,
    /// 1-based.
    pub line: u64,
    /// 1-based.
    pub column: u64,
    /// The code that triggered the rule, secrets masked.
    #[serde(default)]
    pub snippet: Vec<SnippetLine>,
    /// What an attacker can do with this, concretely.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<String>,
    /// True when the code ships to every visitor's browser.
    pub client_exposed: bool,
    pub explain: String,
    pub attack: String,
    pub fix: String,
    /// Name of the automatic fix, when there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub autofix: Option<String>,
    #[serde(default)]
    pub references: Vec<String>,
    /// The attacker's path to this finding, step by step: where they start
    /// (a key shipped to the browser), what lets them through (a table
    /// without RLS) and what they get (every row). Empty when the rule does
    /// not link findings. Added in 0.3; older reports have no `path`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub path: Vec<PathStep>,
    /// "Why is this a finding?": the facts the scan saw, in order (what
    /// matched and where, what it looked for and did not find). Added in
    /// 0.3.1; older reports have no `why`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub why: Vec<String>,
}

/// One step of [`Finding::path`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct PathStep {
    pub kind: StepKind,
    /// What happens at this step, in the report's language.
    pub title: String,
    /// Where it happens: relative path with `/` separators, when the step
    /// is in a file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// 1-based, with `file`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u64>,
    /// Fingerprint of the finding of this report that this step is, when
    /// there is one (it can be the finding itself).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finding: Option<String>,
}

/// The role of a [`PathStep`], in path order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum StepKind {
    /// Where the attacker starts: something they can get without help (a
    /// key in the browser bundle, an open sign-up).
    Entry,
    /// What lets them through: the hole itself.
    Weakness,
    /// What they end up with: data read, changed or deleted.
    Impact,
    #[serde(other)]
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct SnippetLine {
    pub line: u64,
    pub text: String,
    pub highlight: bool,
}

impl Report {
    /// Critical findings the project's settings hid in this scan: an
    /// `[[exceptions]]` entry, a `[paths] ignore` glob or anything else.
    pub fn critical_hidden(&self) -> u64 {
        self.hidden.iter().map(|h| h.critical).sum()
    }

    /// What follows the grade wherever it is shown, so a good grade never
    /// stands alone while the settings hide a critical finding:
    /// `(with 1 critical finding hidden by an exception)`, or `by
    /// lockpick.toml` when a `[paths] ignore` glob hid one.
    pub fn grade_note(&self, pt: bool) -> Option<String> {
        let n = self.critical_hidden();
        let only_exceptions = self
            .hidden
            .iter()
            .all(|h| h.critical == 0 || h.kind == HiddenKind::Exception);
        Some(match (n, pt, only_exceptions) {
            (0, _, _) => return None,
            (1, false, true) => "(with 1 critical finding hidden by an exception)".to_string(),
            (_, false, true) => format!("(with {n} critical findings hidden by exceptions)"),
            (1, true, true) => "(com 1 crítica ocultada por exceção)".to_string(),
            (_, true, true) => format!("(com {n} críticas ocultadas por exceção)"),
            (1, false, false) => "(with 1 critical finding hidden by lockpick.toml)".to_string(),
            (_, false, false) => format!("(with {n} critical findings hidden by lockpick.toml)"),
            (1, true, false) => "(com 1 crítica ocultada pelo lockpick.toml)".to_string(),
            (_, true, false) => format!("(com {n} críticas ocultadas pelo lockpick.toml)"),
        })
    }

    /// Replaces the absolute root with `.`, for reports that leave the machine.
    pub fn redact_root(&mut self) {
        self.root = ".".to_string();
    }

    /// Checks what the types cannot: the schema id and that every count in
    /// `summary` and `groups` agrees with `findings` (one count, C1).
    pub fn check(&self) -> Result<(), String> {
        if self.schema != SCHEMA_ID {
            return Err(format!("not a {SCHEMA_ID} report: {:?}", self.schema));
        }
        let n = self.findings.len() as u64;
        let s = &self.summary;
        if s.findings != n {
            return Err(format!("summary.findings is {}, not {n}", s.findings));
        }
        if s.by_severity.total() != n {
            return Err(format!(
                "summary.by_severity sums to {}, not {n}",
                s.by_severity.total()
            ));
        }
        for sev in [
            Severity::Critical,
            Severity::High,
            Severity::Medium,
            Severity::Low,
            Severity::Info,
        ] {
            let real = self.findings.iter().filter(|f| f.severity == sev).count() as u64;
            if s.by_severity.get(sev) != real {
                return Err(format!(
                    "summary.by_severity disagrees with findings for {sev:?}"
                ));
            }
        }
        if s.groups != self.groups.len() as u64 {
            return Err(format!(
                "summary.groups is {}, not {}",
                s.groups,
                self.groups.len()
            ));
        }
        let hidden: u64 = self.hidden.iter().map(|h| h.count).sum();
        if s.hidden != hidden {
            return Err(format!("summary.hidden is {}, not {hidden}", s.hidden));
        }
        if s.fixable > n {
            return Err("summary.fixable is larger than summary.findings".into());
        }
        let grouped: u64 = self.groups.iter().map(|g| g.count).sum();
        if grouped != n {
            return Err(format!("groups count {grouped} findings, not {n}"));
        }
        for g in &self.groups {
            if g.fingerprints.len() as u64 != g.count {
                return Err(format!(
                    "group {} lists {} fingerprints for {} findings",
                    g.rule_id,
                    g.fingerprints.len(),
                    g.count
                ));
            }
        }
        for f in &self.findings {
            if f.path.iter().any(|s| s.line == Some(0)) {
                return Err(format!(
                    "finding {} has a path step on line 0",
                    f.fingerprint
                ));
            }
            if f.path.iter().any(|s| s.line.is_some() && s.file.is_none()) {
                return Err(format!(
                    "finding {} has a path step with a line but no file",
                    f.fingerprint
                ));
            }
        }
        match (&self.status, &self.score) {
            (Status::Empty, Some(_)) => return Err("an empty folder has no score".into()),
            (Status::Ok, None) => return Err("a scanned project needs a score".into()),
            _ => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The schema the types describe, as published.
    fn generated() -> String {
        let mut schema = serde_json::to_value(schemars::schema_for!(Report)).unwrap();
        let obj = schema.as_object_mut().unwrap();
        obj.insert("$id".into(), SCHEMA_URL.into());
        obj.insert(
            "description".into(),
            "A Lockpick scan report. Inside v1 every change is additive: readers ignore fields they do not know and read unknown enum values as \"other\".".into(),
        );
        let mut text = serde_json::to_string_pretty(&schema).unwrap();
        text.push('\n');
        text
    }

    /// `LOCKPICK_BLESS=1 cargo test -p lockpick-report-schema` rewrites the file.
    #[test]
    fn published_schema_matches_the_types() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/schema/report.v1.json");
        let want = generated();
        if std::env::var_os("LOCKPICK_BLESS").is_some() {
            std::fs::write(path, &want).unwrap();
            return;
        }
        assert_eq!(
            JSON_SCHEMA.replace("\r\n", "\n"),
            want,
            "schema/report.v1.json is out of date: run with LOCKPICK_BLESS=1"
        );
        let v: serde_json::Value = serde_json::from_str(JSON_SCHEMA).unwrap();
        assert_eq!(v["$schema"], "https://json-schema.org/draft/2020-12/schema");
    }

    /// The site serves a copy at [`SCHEMA_URL`]; it must be this one.
    #[test]
    fn the_site_publishes_this_schema() {
        let site = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../apps/site/public/schema/report.v1.json"
        );
        let Ok(text) = std::fs::read_to_string(site) else {
            // Built from the crates.io package: no site next to it.
            return;
        };
        assert_eq!(
            text.replace("\r\n", "\n"),
            JSON_SCHEMA.replace("\r\n", "\n"),
            "apps/site/public/schema/report.v1.json is out of date: copy schema/report.v1.json"
        );
    }

    #[test]
    fn unknown_fields_and_values_are_read() {
        let c: Category = serde_json::from_str("\"quantum\"").unwrap();
        assert_eq!(c, Category::Other);
        let r: SkipReason = serde_json::from_str("\"cosmic-ray\"").unwrap();
        assert_eq!(r, SkipReason::Other);
        let k: StepKind = serde_json::from_str("\"pivot\"").unwrap();
        assert_eq!(k, StepKind::Other);
        let t: Tool =
            serde_json::from_str(r#"{"name":"lockpick","version":"9","rules":"x","new":1}"#)
                .unwrap();
        assert_eq!(t.version, "9");
    }
}
