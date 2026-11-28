// SPDX-License-Identifier: AGPL-3.0-only
//! Findings and reports produced by a scan.

use crate::i18n::L;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fmt, str::FromStr};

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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Confidence {
    Low,
    Medium,
    #[default]
    High,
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

/// Points taken off the 100-point score per distinct problem.
pub fn weight(s: Severity) -> u32 {
    match s {
        Severity::Critical => 20,
        Severity::High => 10,
        Severity::Medium => 6,
        Severity::Low => 3,
        Severity::Info => 0,
    }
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

impl Report {
    pub fn count(&self, sev: Severity) -> usize {
        self.findings.iter().filter(|f| f.severity == sev).count()
    }

    pub fn max_severity(&self) -> Option<Severity> {
        self.findings.iter().map(|f| f.severity).max()
    }

    /// Distinct problems: one per rule, at its worst severity.
    pub fn problems(&self) -> Vec<(&str, Severity)> {
        let mut out: Vec<(&str, Severity)> = Vec::new();
        for f in &self.findings {
            match out.iter_mut().find(|(id, _)| *id == f.rule_id) {
                Some((_, s)) => *s = (*s).max(f.severity),
                None => out.push((&f.rule_id, f.severity)),
            }
        }
        out
    }

    /// 0-100 score and letter grade. A clean scan is not a security proof.
    pub fn score(&self) -> (u32, &'static str) {
        let lost: u32 = self.problems().iter().map(|(_, s)| weight(*s)).sum();
        let score = 100u32.saturating_sub(lost);
        (score, grade(score))
    }
}
