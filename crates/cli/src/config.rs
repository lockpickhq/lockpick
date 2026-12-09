// SPDX-License-Identifier: AGPL-3.0-only
//! `lockpick.toml` (C4): per-project settings, read from the scanned
//! folder (or `--config`), validated against a published schema, with
//! errors that point at the exact line.
//!
//! The file can only make the report quieter or louder, never run
//! anything. Because it lives in the scanned project, whatever it turns off
//! is printed at the top of the report, so a config that hides a rule
//! cannot hide that it does.

use crate::errors::CliError;
use globset::{Glob, GlobSet, GlobSetBuilder};
use lockpick_engine::model::Category;
use lockpick_engine::{Hidden, HiddenKind, Lang, Report, RuleSet, Severity};
use lockpick_report_schema as schema;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use toml::Spanned;

pub const FILE_NAME: &str = "lockpick.toml";
pub const SCHEMA_URL: &str = "https://getlockpick.com/schema/lockpick.toml.json";
/// The JSON Schema of the file, as published.
#[cfg_attr(not(test), allow(dead_code))]
pub const JSON_SCHEMA: &str = include_str!("../schema/lockpick.toml.json");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Critical,
    High,
    Medium,
    Low,
    Info,
}

impl From<Level> for Severity {
    fn from(l: Level) -> Severity {
        match l {
            Level::Critical => Severity::Critical,
            Level::High => Severity::High,
            Level::Medium => Severity::Medium,
            Level::Low => Severity::Low,
            Level::Info => Severity::Info,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum FailOn {
    Critical,
    High,
    Medium,
    Low,
    Info,
    /// Never fail on findings.
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum LangName {
    En,
    Pt,
}

/// A Lockpick project configuration.
#[derive(Debug, Default, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Config {
    /// Language of the report.
    pub lang: Option<LangName>,
    /// Exit with code 1 when a finding of this severity or worse is found.
    pub fail_on: Option<FailOn>,
    /// Hide problems below this severity in the terminal report.
    pub min_severity: Option<Level>,
    #[serde(default)]
    pub rules: Rules,
    #[serde(default)]
    pub paths: Paths,
    #[serde(default)]
    pub ci: Ci,
    #[serde(default)]
    pub project: ProjectSettings,
    /// Accepted risks with an end date: each hides the findings it matches
    /// until `expires`, then they are reported again. Every exception is
    /// listed at the top of the report.
    #[serde(default)]
    pub exceptions: Vec<Exception>,
}

/// One accepted risk, e.g.
/// `{ rule = "LP-CFG-004", path = "api/legacy/**", reason = "...", expires = "2027-03-01" }`.
#[derive(Debug, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Exception {
    /// The rule it applies to, e.g. "LP-CFG-004".
    #[cfg_attr(test, schemars(with = "String"))]
    pub rule: Spanned<String>,
    /// Only findings in files matching this glob [default: any file].
    #[cfg_attr(test, schemars(with = "Option<String>"))]
    pub path: Option<Spanned<String>>,
    /// Only the finding with this fingerprint (`lockpick scan --json`).
    pub fingerprint: Option<String>,
    /// Why the risk is accepted, shown in the report.
    #[cfg_attr(test, schemars(with = "String"))]
    pub reason: Spanned<String>,
    /// The last day it holds (YYYY-MM-DD, UTC). From the next day on, the
    /// findings are back.
    #[cfg_attr(test, schemars(with = "String"))]
    pub expires: Spanned<String>,
}

/// Exceptions close to their end date are called out this many days ahead.
const EXPIRES_SOON_DAYS: u64 = 14;

/// An exception ends at most this many days after the day it is checked.
const MAX_EXCEPTION_DAYS: u64 = 366;

/// The day exceptions are checked against when the clock cannot be read:
/// every exception counts as ended (fail closed).
const CLOCK_FAILED: &str = "9999-12-31";

/// Whether `s` is a real calendar date written YYYY-MM-DD.
fn valid_date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let num = |r: std::ops::Range<usize>| s.get(r).and_then(|t| t.parse::<u32>().ok());
    let (Some(y), Some(m), Some(d)) = (num(0..4), num(5..7), num(8..10)) else {
        return false;
    };
    if !s
        .bytes()
        .enumerate()
        .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
    {
        return false;
    }
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days).contains(&d)
}

/// Today, YYYY-MM-DD (UTC); `None` when the system clock cannot be read
/// (before 1970), so exceptions end instead of holding forever.
pub fn today() -> Option<String> {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs();
    (secs > 0).then(|| lockpick_engine::osvdb::date(secs))
}

/// `days` days after a valid YYYY-MM-DD.
fn add_days(s: &str, days: u64) -> String {
    let mut d = s.to_string();
    for _ in 0..days {
        d = next_day(&d);
    }
    d
}

/// The day after a valid YYYY-MM-DD.
fn next_day(s: &str) -> String {
    let (y, m, d): (u32, u32, u32) = (
        s[0..4].parse().unwrap_or(0),
        s[5..7].parse().unwrap_or(1),
        s[8..10].parse().unwrap_or(1),
    );
    let try_day = format!("{y:04}-{m:02}-{:02}", d + 1);
    if valid_date(&try_day) {
        return try_day;
    }
    if m < 12 {
        format!("{y:04}-{:02}-01", m + 1)
    } else {
        format!("{:04}-01-01", y + 1)
    }
}

#[derive(Debug, Default, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Rules {
    /// Rules that do not run, e.g. ["LP-CFG-003"].
    #[serde(default)]
    #[cfg_attr(test, schemars(with = "Vec<String>"))]
    pub disable: Vec<Spanned<String>>,
    /// Only these rules run (empty: all).
    #[serde(default)]
    #[cfg_attr(test, schemars(with = "Vec<String>"))]
    pub only: Vec<Spanned<String>>,
    /// A different severity for a rule, e.g. { "LP-CFG-001" = "medium" }.
    #[serde(default)]
    #[cfg_attr(test, schemars(with = "BTreeMap<String, Level>"))]
    pub severity: BTreeMap<Spanned<String>, Level>,
}

#[derive(Debug, Default, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Paths {
    /// Findings in files matching these globs are not reported, e.g.
    /// ["examples/**", "**/*.test.ts"]. To skip reading files at all, use
    /// .lockpickignore (gitignore syntax).
    #[serde(default)]
    #[cfg_attr(test, schemars(with = "Vec<String>"))]
    pub ignore: Vec<Spanned<String>>,
}

#[derive(Debug, Default, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Ci {
    /// `lockpick ci` reports only findings that are not in this baseline: a
    /// report or baseline file, or a git ref such as "origin/main".
    pub baseline: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct ProjectSettings {
    /// Whether the project uses Supabase. Unset: Lockpick looks for it
    /// (`supabase/` folder, `auth.uid()` in the SQL, the client library).
    /// `true` runs the Supabase checks (SUPA-*) on any SQL; `false` never.
    pub supabase: Option<bool>,
}

/// A loaded, validated configuration and where it came from.
#[derive(Debug, Default)]
pub struct Loaded {
    pub path: Option<PathBuf>,
    pub config: Config,
    ignore: Option<GlobSet>,
    /// The `path` glob of each exception, in the same order.
    exception_paths: Vec<Option<globset::GlobMatcher>>,
    /// The day exceptions are checked against (YYYY-MM-DD).
    today: String,
}

/// Where an exception stands on a given day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExceptionState {
    Active,
    /// Active, and ends within [`EXPIRES_SOON_DAYS`].
    EndsSoon,
    Expired,
}

/// Line and column (1-based) of a byte offset.
fn line_col(text: &str, offset: usize) -> (usize, usize) {
    let before = &text[..offset.min(text.len())];
    let line = before.matches('\n').count() + 1;
    let col = before.rsplit('\n').next().map_or(0, |l| l.chars().count()) + 1;
    (line, col)
}

fn invalid(
    path: &Path,
    text: &str,
    offset: usize,
    message: String,
    hint: Option<String>,
) -> CliError {
    let (line, col) = line_col(text, offset);
    CliError::invalid_config(path, line, col, message, hint)
}

/// Parses and validates `text` (the contents of `path`).
pub fn parse(path: &Path, text: &str, rules: &RuleSet) -> Result<Loaded, Box<CliError>> {
    let config: Config = toml::from_str(text).map_err(|e| {
        let at = e.span().map_or(0, |s| s.start);
        let msg = e.message().trim().to_string();
        Box::new(invalid(path, text, at, msg, None))
    })?;
    let known = || rules.rules.iter().map(|r| r.rule.id.as_str());
    let check_id = |id: &Spanned<String>| -> Result<(), Box<CliError>> {
        if rules.get(id.get_ref()).is_some() {
            return Ok(());
        }
        let hint = crate::errors::did_you_mean(id.get_ref(), known());
        Err(Box::new(invalid(
            path,
            text,
            id.span().start,
            format!("unknown rule {:?}", id.get_ref()),
            hint.map(|h| format!("did you mean {h}?")),
        )))
    };
    for id in config.rules.disable.iter().chain(&config.rules.only) {
        check_id(id)?;
    }
    for id in config.rules.severity.keys() {
        check_id(id)?;
    }
    let ignore = if config.paths.ignore.is_empty() {
        None
    } else {
        let mut b = GlobSetBuilder::new();
        for g in &config.paths.ignore {
            let glob = Glob::new(g.get_ref()).map_err(|e| {
                Box::new(invalid(
                    path,
                    text,
                    g.span().start,
                    format!("bad pattern {:?}: {}", g.get_ref(), e.kind()),
                    None,
                ))
            })?;
            b.add(glob);
        }
        Some(
            b.build()
                .map_err(|e| Box::new(invalid(path, text, 0, e.to_string(), None)))?,
        )
    };
    let day = today();
    let mut exception_paths = Vec::new();
    for x in &config.exceptions {
        check_id(&x.rule)?;
        if !valid_date(x.expires.get_ref()) {
            return Err(Box::new(invalid(
                path,
                text,
                x.expires.span().start,
                format!("bad date {:?}", x.expires.get_ref()),
                Some(
                    "write the last day the exception holds as YYYY-MM-DD, e.g. \"2027-03-01\""
                        .into(),
                ),
            )));
        }
        if x.reason.get_ref().trim().is_empty() {
            return Err(Box::new(invalid(
                path,
                text,
                x.reason.span().start,
                "an exception needs a reason".into(),
                Some("say why the risk is accepted; it is shown in every report".into()),
            )));
        }
        // A critical or secret rule is never waived for the whole project:
        // one blanket line would hide a leaked key anywhere, forever.
        let id = x.rule.get_ref();
        let sensitive = rules.get(id).is_some_and(|r| {
            r.rule.severity == Severity::Critical
                || Category::from_rule(&r.rule.category, &r.rule.id) == Category::Secrets
        });
        if sensitive && x.path.is_none() && x.fingerprint.is_none() {
            return Err(Box::new(invalid(
                path,
                text,
                x.rule.span().start,
                format!("an exception for {id} needs a `path` or a `fingerprint`"),
                Some(
                    "critical and secret rules cannot be waived for the whole project: \
                     name the files (path = \"api/legacy/**\") or the finding \
                     (fingerprint from `lockpick scan --json`)"
                        .into(),
                ),
            )));
        }
        if let Some(day) = &day {
            let horizon = add_days(day, MAX_EXCEPTION_DAYS);
            if x.expires.get_ref().as_str() > horizon.as_str() {
                return Err(Box::new(invalid(
                    path,
                    text,
                    x.expires.span().start,
                    format!(
                        "the exception ends {}, more than a year from today",
                        x.expires.get_ref()
                    ),
                    Some(format!(
                        "an exception holds for at most a year (until {horizon}); renew it when it ends"
                    )),
                )));
            }
        }
        exception_paths.push(match &x.path {
            None => None,
            Some(g) => Some(
                Glob::new(g.get_ref())
                    .map_err(|e| {
                        Box::new(invalid(
                            path,
                            text,
                            g.span().start,
                            format!("bad pattern {:?}: {}", g.get_ref(), e.kind()),
                            None,
                        ))
                    })?
                    .compile_matcher(),
            ),
        });
    }
    Ok(Loaded {
        path: Some(path.to_path_buf()),
        config,
        ignore,
        exception_paths,
        today: day.unwrap_or_else(|| CLOCK_FAILED.into()),
    })
}

/// Reads `explicit`, else `<folder>/lockpick.toml` if it exists.
pub fn load(folder: &Path, explicit: Option<&Path>, rules: &RuleSet) -> anyhow::Result<Loaded> {
    let path = match explicit {
        Some(p) => p.to_path_buf(),
        None => {
            let p = folder.join(FILE_NAME);
            if !p.is_file() {
                return Ok(Loaded::default());
            }
            p
        }
    };
    let text = std::fs::read_to_string(&path).map_err(|e| {
        CliError::invalid_config(
            &path,
            0,
            0,
            crate::errors::io_kind(&e).get(Lang::En).to_string(),
            None,
        )
    })?;
    parse(&path, &text, rules).map_err(|e| anyhow::Error::new(*e))
}

impl Loaded {
    pub fn lang(&self) -> Option<Lang> {
        self.config.lang.map(|l| match l {
            LangName::En => Lang::En,
            LangName::Pt => Lang::Pt,
        })
    }

    pub fn fail_on(&self) -> Option<Option<Severity>> {
        self.config.fail_on.map(|f| match f {
            FailOn::Critical => Some(Severity::Critical),
            FailOn::High => Some(Severity::High),
            FailOn::Medium => Some(Severity::Medium),
            FailOn::Low => Some(Severity::Low),
            FailOn::Info => Some(Severity::Info),
            FailOn::None => None,
        })
    }

    pub fn min_severity(&self) -> Option<Severity> {
        self.config.min_severity.map(Into::into)
    }

    /// The rules to run: the command line wins, then `only`, minus `disable`.
    /// Empty means all.
    pub fn rules_to_run(&self, cli_only: &[String], rules: &RuleSet) -> Vec<String> {
        let disabled: Vec<&str> = self
            .config
            .rules
            .disable
            .iter()
            .map(|s| s.get_ref().as_str())
            .collect();
        let only: Vec<String> = if !cli_only.is_empty() {
            cli_only.to_vec()
        } else {
            self.config
                .rules
                .only
                .iter()
                .map(|s| s.get_ref().clone())
                .collect()
        };
        if disabled.is_empty() {
            return only;
        }
        let base: Vec<String> = if only.is_empty() {
            rules.rules.iter().map(|r| r.rule.id.clone()).collect()
        } else {
            only
        };
        base.into_iter()
            .filter(|id| !disabled.iter().any(|d| d.eq_ignore_ascii_case(id)))
            .collect()
    }

    /// The `[paths] ignore` globs, if any.
    pub fn ignore_set(&self) -> Option<&GlobSet> {
        self.ignore.as_ref()
    }

    /// Checks exceptions against another day (YYYY-MM-DD); for tests.
    #[cfg(test)]
    pub fn on_day(mut self, day: &str) -> Self {
        self.today = day.into();
        self
    }

    /// Where exception `i` stands today.
    pub fn exception_state(&self, i: usize) -> ExceptionState {
        let expires = self.config.exceptions[i].expires.get_ref().as_str();
        if expires < self.today.as_str() {
            ExceptionState::Expired
        } else if expires <= self.soon().as_str() {
            ExceptionState::EndsSoon
        } else {
            ExceptionState::Active
        }
    }

    /// An exception has ended or ends soon: `lockpick doctor` warns.
    pub fn exceptions_need_attention(&self) -> bool {
        (0..self.config.exceptions.len()).any(|i| self.exception_state(i) != ExceptionState::Active)
    }

    /// The last day that still counts as "ends soon".
    fn soon(&self) -> String {
        if valid_date(&self.today) && self.today != CLOCK_FAILED {
            add_days(&self.today, EXPIRES_SOON_DAYS)
        } else {
            self.today.clone()
        }
    }

    /// The exception in force that covers this finding, if any.
    fn exception_for(&self, rule_id: &str, file: &str, fingerprint: &str) -> Option<usize> {
        self.config
            .exceptions
            .iter()
            .enumerate()
            .position(|(i, x)| {
                self.exception_state(i) != ExceptionState::Expired
                    && x.rule.get_ref().eq_ignore_ascii_case(rule_id)
                    && self.exception_paths[i]
                        .as_ref()
                        .is_none_or(|m| m.is_match(file))
                    && x.fingerprint
                        .as_deref()
                        .is_none_or(|fp| fp.eq_ignore_ascii_case(fingerprint))
            })
    }

    /// Which setting hides this finding: an index into [`Loaded::hidden_slots`].
    fn hider(&self, rule_id: &str, file: &str, fingerprint: &str) -> Option<usize> {
        if let Some(set) = &self.ignore {
            if let Some(g) = set.matches(file).into_iter().min() {
                return Some(self.config.exceptions.len() + g);
            }
        }
        self.exception_for(rule_id, file, fingerprint)
    }

    /// One empty record per exception, then one per ignore glob.
    fn hidden_slots(&self) -> Vec<Hidden> {
        let exceptions = self.config.exceptions.iter().map(|x| Hidden {
            kind: HiddenKind::Exception,
            rule_id: Some(x.rule.get_ref().clone()),
            path: x.path.as_ref().map(|p| p.get_ref().clone()),
            fingerprint: x.fingerprint.clone(),
            reason: Some(x.reason.get_ref().trim().to_string()),
            expires: Some(x.expires.get_ref().clone()),
            count: 0,
            worst: None,
            critical: 0,
        });
        let ignores = self.config.paths.ignore.iter().map(|g| Hidden {
            kind: HiddenKind::Ignore,
            rule_id: None,
            path: Some(g.get_ref().clone()),
            fingerprint: None,
            reason: None,
            expires: None,
            count: 0,
            worst: None,
            critical: 0,
        });
        exceptions.chain(ignores).collect()
    }

    /// What is listed in reports: every exception in force (even one that
    /// hid nothing this time), and each ignore glob that hid something.
    fn listed(&self, slots: Vec<Hidden>) -> Vec<Hidden> {
        let n = self.config.exceptions.len();
        slots
            .into_iter()
            .enumerate()
            .filter(|(i, h)| {
                if *i < n {
                    self.exception_state(*i) != ExceptionState::Expired
                } else {
                    h.count > 0
                }
            })
            .map(|(_, h)| h)
            .collect()
    }

    fn note(slot: &mut Hidden, severity: Severity) {
        slot.count += 1;
        if severity == Severity::Critical {
            slot.critical += 1;
        }
        slot.worst = Some(slot.worst.map_or(severity, |w| w.max(severity)));
    }

    /// Applies severity changes, path ignores and exceptions to a finished
    /// scan, and records in the report what they hid. Returns how many
    /// findings were hidden.
    pub fn apply(&self, report: &mut Report) -> usize {
        for f in &mut report.findings {
            if let Some((_, level)) = self
                .config
                .rules
                .severity
                .iter()
                .find(|(id, _)| id.get_ref().eq_ignore_ascii_case(&f.rule_id))
            {
                f.severity = (*level).into();
            }
        }
        let before = report.findings.len();
        let mut slots = self.hidden_slots();
        report
            .findings
            .retain(|f| match self.hider(&f.rule_id, &f.file, &f.fingerprint) {
                Some(i) => {
                    Self::note(&mut slots[i], f.severity);
                    false
                }
                None => true,
            });
        report.hidden = self.listed(slots);
        before - report.findings.len()
    }

    /// [`Loaded::apply`] and [`Loaded::rules_to_run`] for findings already in
    /// the report format (`lockpick ci --staged`, which scans with every
    /// rule). Returns what the settings hid.
    pub fn apply_to_findings(
        &self,
        findings: &mut Vec<schema::Finding>,
        rules: &RuleSet,
    ) -> Vec<Hidden> {
        let run = self.rules_to_run(&[], rules);
        let mut slots = self.hidden_slots();
        findings.retain(|f| {
            if !(run.is_empty() || run.iter().any(|id| id.eq_ignore_ascii_case(&f.rule_id))) {
                return false;
            }
            match self.hider(&f.rule_id, &f.file, &f.fingerprint) {
                Some(i) => {
                    Self::note(&mut slots[i], engine_sev(f.severity));
                    false
                }
                None => true,
            }
        });
        for f in findings.iter_mut() {
            if let Some((_, level)) = self
                .config
                .rules
                .severity
                .iter()
                .find(|(id, _)| id.get_ref().eq_ignore_ascii_case(&f.rule_id))
            {
                f.severity = match level {
                    Level::Critical => schema::Severity::Critical,
                    Level::High => schema::Severity::High,
                    Level::Medium => schema::Severity::Medium,
                    Level::Low => schema::Severity::Low,
                    Level::Info => schema::Severity::Info,
                };
            }
        }
        findings.sort_by_key(|f| std::cmp::Reverse(f.severity));
        self.listed(slots)
    }

    /// One line for the top of the report: what this file changes, so a
    /// project's config can never quietly hide a rule.
    pub fn summary(&self, lang: Lang) -> Option<String> {
        let path = self.path.as_ref()?;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let c = &self.config;
        let mut parts = Vec::new();
        let n = c.rules.disable.len();
        if n > 0 {
            let ids: Vec<&str> = c
                .rules
                .disable
                .iter()
                .map(|s| s.get_ref().as_str())
                .collect();
            parts.push(match lang {
                Lang::En => format!("off: {}", ids.join(", ")),
                Lang::Pt => format!("desligadas: {}", ids.join(", ")),
            });
        }
        if !c.rules.only.is_empty() {
            parts.push(match lang {
                Lang::En => format!("only {} rules", c.rules.only.len()),
                Lang::Pt => format!("só {} regras", c.rules.only.len()),
            });
        }
        if !c.rules.severity.is_empty() {
            parts.push(match lang {
                Lang::En => format!("{} severities changed", c.rules.severity.len()),
                Lang::Pt => format!("{} gravidades mudadas", c.rules.severity.len()),
            });
        }
        if !c.paths.ignore.is_empty() {
            let globs: Vec<&str> = c
                .paths
                .ignore
                .iter()
                .map(|s| s.get_ref().as_str())
                .collect();
            parts.push(match lang {
                Lang::En => format!("ignoring {}", globs.join(", ")),
                Lang::Pt => format!("ignorando {}", globs.join(", ")),
            });
        }
        for (i, x) in c.exceptions.iter().enumerate() {
            let (rule, until) = (x.rule.get_ref(), x.expires.get_ref());
            let reason = x.reason.get_ref().trim();
            parts.push(match (self.exception_state(i), lang) {
                (ExceptionState::Active, Lang::En) => {
                    format!("exception {rule} until {until} ({reason})")
                }
                (ExceptionState::Active, Lang::Pt) => {
                    format!("exceção {rule} até {until} ({reason})")
                }
                (ExceptionState::EndsSoon, Lang::En) => {
                    format!("exception {rule} ENDS {until} ({reason})")
                }
                (ExceptionState::EndsSoon, Lang::Pt) => {
                    format!("exceção {rule} VENCE {until} ({reason})")
                }
                (ExceptionState::Expired, Lang::En) => {
                    format!("exception {rule} EXPIRED {until}: reported again")
                }
                (ExceptionState::Expired, Lang::Pt) => {
                    format!("exceção {rule} VENCEU {until}: volta ao relatório")
                }
            });
        }
        if parts.is_empty() {
            Some(name)
        } else {
            Some(format!("{name} · {}", parts.join(" · ")))
        }
    }
}

fn engine_sev(s: schema::Severity) -> Severity {
    match s {
        schema::Severity::Critical => Severity::Critical,
        schema::Severity::High => Severity::High,
        schema::Severity::Medium => Severity::Medium,
        schema::Severity::Low => Severity::Low,
        _ => Severity::Info,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> &'static RuleSet {
        lockpick_engine::builtin_rules()
    }

    fn parse_str(text: &str) -> Result<Loaded, Box<CliError>> {
        parse(Path::new("lockpick.toml"), text, rules())
    }

    /// The schema the types describe, as published.
    fn generated() -> String {
        let mut schema = serde_json::to_value(schemars::schema_for!(Config)).unwrap();
        let obj = schema.as_object_mut().unwrap();
        obj.insert("$id".into(), SCHEMA_URL.into());
        obj.insert("title".into(), "lockpick.toml".into());
        let mut text = serde_json::to_string_pretty(&schema).unwrap();
        text.push('\n');
        text
    }

    /// `LOCKPICK_BLESS=1 cargo test -p lockpick-cli` rewrites the file.
    #[test]
    fn published_schema_matches_the_types() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/schema/lockpick.toml.json");
        let want = generated();
        if std::env::var_os("LOCKPICK_BLESS").is_some() {
            std::fs::write(path, &want).unwrap();
            return;
        }
        assert_eq!(
            JSON_SCHEMA.replace("\r\n", "\n"),
            want,
            "schema/lockpick.toml.json is out of date: run with LOCKPICK_BLESS=1"
        );
    }

    #[test]
    fn a_full_config_loads() {
        let l = parse_str(
            r#"
lang = "pt"
fail-on = "critical"
min-severity = "medium"

[rules]
disable = ["LP-CFG-003"]
severity = { "LP-CFG-001" = "high" }

[paths]
ignore = ["examples/**"]

[ci]
baseline = "origin/main"
"#,
        )
        .unwrap();
        assert_eq!(l.lang(), Some(Lang::Pt));
        assert_eq!(l.fail_on(), Some(Some(Severity::Critical)));
        assert_eq!(l.min_severity(), Some(Severity::Medium));
        assert_eq!(l.config.ci.baseline.as_deref(), Some("origin/main"));
        let run = l.rules_to_run(&[], rules());
        assert!(!run.iter().any(|r| r == "LP-CFG-003"));
        assert_eq!(run.len(), rules().rules.len() - 1);
        let s = l.summary(Lang::En).unwrap();
        assert!(
            s.contains("off: LP-CFG-003") && s.contains("ignoring examples/**"),
            "{s}"
        );
    }

    #[test]
    fn errors_point_at_the_line() {
        let e = parse_str("lang = \"pt\"\n\n[rules]\ndisabel = [\"LP-CFG-003\"]\n").unwrap_err();
        assert_eq!(e.code, "LP-E015");
        let d = e.detail.clone().unwrap();
        assert!(d.starts_with("lockpick.toml:4:1"), "{d}");
        assert!(d.contains("disabel"), "{d}");

        let e = parse_str("[rules]\ndisable = [\"LP-SUPA-01\"]\n").unwrap_err();
        let d = e.detail.clone().unwrap();
        assert!(d.starts_with("lockpick.toml:2:12"), "{d}");
        assert!(d.contains("did you mean LP-SUPA-001?"), "{d}");

        let e = parse_str("fail-on = \"sometimes\"\n").unwrap_err();
        assert!(e.detail.unwrap().starts_with("lockpick.toml:1:11"));

        let e = parse_str("[paths]\nignore = [\"a/[b\"]\n").unwrap_err();
        assert!(e.detail.unwrap().starts_with("lockpick.toml:2:11"));
    }

    #[test]
    fn severity_changes_and_ignores_apply() {
        let l = parse_str(
            "[rules]\nseverity = { \"LP-SUPA-001\" = \"low\" }\n[paths]\nignore = [\"legacy/**\"]\n",
        )
        .unwrap();
        let tmp = tempfile::tempdir().unwrap();
        // Different tables: the engine replays every migration as one schema.
        for (dir, table) in [("supabase/migrations", "a"), ("legacy/sql", "b")] {
            let d = tmp.path().join(dir);
            std::fs::create_dir_all(&d).unwrap();
            let sql = format!("create table public.{table} (id int);\n");
            std::fs::write(d.join("1.sql"), sql).unwrap();
        }
        assert!(
            lockpick_engine::scan(tmp.path(), &lockpick_engine::ScanOptions::new())
                .unwrap()
                .findings
                .iter()
                .any(|f| f.file.starts_with("legacy/")),
            "the fixture must produce a finding to ignore"
        );
        let mut report =
            lockpick_engine::scan(tmp.path(), &lockpick_engine::ScanOptions::new()).unwrap();
        let n = report.findings.len();
        let removed = l.apply(&mut report);
        assert!(removed >= 1, "{removed}");
        assert_eq!(report.findings.len(), n - removed);
        assert!(report
            .findings
            .iter()
            .all(|f| !f.file.starts_with("legacy/")));
        assert!(report
            .findings
            .iter()
            .filter(|f| f.rule_id == "LP-SUPA-001")
            .all(|f| f.severity == Severity::Low));
    }

    #[test]
    fn dates_are_checked() {
        for ok in ["2027-03-01", "2028-02-29", "2026-12-31"] {
            assert!(valid_date(ok), "{ok}");
        }
        for bad in [
            "2027-02-29",
            "2027-13-01",
            "2027-3-1",
            "27-03-01",
            "2027/03/01",
            "2027-03-0a",
            "",
        ] {
            assert!(!valid_date(bad), "{bad}");
        }
        assert_eq!(next_day("2026-12-31"), "2027-01-01");
        assert_eq!(next_day("2028-02-28"), "2028-02-29");
        assert_eq!(next_day("2027-02-28"), "2027-03-01");
    }

    #[test]
    fn exception_errors_point_at_the_line() {
        let e = parse_str(
            "[[exceptions]]\nrule = \"LP-SUPA-001\"\nreason = \"x\"\nexpires = \"2027-02-30\"\n",
        )
        .unwrap_err();
        let d = e.detail.unwrap();
        assert!(
            d.starts_with("lockpick.toml:4:11") && d.contains("bad date"),
            "{d}"
        );

        let e = parse_str("[[exceptions]]\nrule = \"LP-SUPA-001\"\nexpires = \"2027-01-01\"\n")
            .unwrap_err();
        assert!(e.detail.unwrap().contains("reason"));

        let e = parse_str(
            "[[exceptions]]\nrule = \"LP-SUPA-01\"\nreason = \"x\"\nexpires = \"2027-01-01\"\n",
        )
        .unwrap_err();
        assert!(e.detail.unwrap().contains("did you mean LP-SUPA-001?"));

        let e = parse_str(
            "[[exceptions]]\nrule = \"LP-SUPA-001\"\nreason = \" \"\nexpires = \"2027-01-01\"\n",
        )
        .unwrap_err();
        assert!(e.detail.unwrap().contains("needs a reason"));
    }

    #[test]
    fn exceptions_hide_findings_until_they_expire() {
        let text = "[[exceptions]]\nrule = \"LP-SUPA-001\"\npath = \"legacy/**\"\n\
                    reason = \"old schema, moving in Q1\"\nexpires = \"2027-03-01\"\n";
        let tmp = tempfile::tempdir().unwrap();
        for (dir, table) in [("supabase/migrations", "a"), ("legacy/sql", "b")] {
            let d = tmp.path().join(dir);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(
                d.join("1.sql"),
                format!("create table public.{table} (id int);\n"),
            )
            .unwrap();
        }
        let scan =
            || lockpick_engine::scan(tmp.path(), &lockpick_engine::ScanOptions::new()).unwrap();
        let legacy = |r: &Report| {
            r.findings
                .iter()
                .filter(|f| f.rule_id == "LP-SUPA-001" && f.file.starts_with("legacy/"))
                .count()
        };
        assert!(
            legacy(&scan()) >= 1,
            "the fixture must produce a finding to except"
        );

        // In force: the legacy finding is hidden, the other one stays.
        let l = parse_str(text).unwrap().on_day("2027-01-10");
        assert_eq!(l.exception_state(0), ExceptionState::Active);
        let mut r = scan();
        let all = r.findings.len();
        assert!(l.apply(&mut r) >= 1);
        assert_eq!(legacy(&r), 0);
        assert!(r.findings.len() < all && r.findings.iter().any(|f| f.rule_id == "LP-SUPA-001"));
        let s = l.summary(Lang::En).unwrap();
        assert!(
            s.contains("exception LP-SUPA-001 until 2027-03-01 (old schema, moving in Q1)"),
            "{s}"
        );

        // The last day still counts, and is called out.
        let l = parse_str(text).unwrap().on_day("2027-03-01");
        assert_eq!(l.exception_state(0), ExceptionState::EndsSoon);
        let mut r = scan();
        l.apply(&mut r);
        assert_eq!(legacy(&r), 0);
        assert!(l
            .summary(Lang::Pt)
            .unwrap()
            .contains("exceção LP-SUPA-001 VENCE 2027-03-01"));

        // The day after: back in the report, and the summary says so.
        let l = parse_str(text).unwrap().on_day("2027-03-02");
        assert_eq!(l.exception_state(0), ExceptionState::Expired);
        let mut r = scan();
        l.apply(&mut r);
        assert!(legacy(&r) >= 1);
        let s = l.summary(Lang::En).unwrap();
        assert!(
            s.contains("exception LP-SUPA-001 EXPIRED 2027-03-01: reported again"),
            "{s}"
        );
    }

    #[test]
    fn an_exception_can_name_one_finding() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path().join("supabase/migrations");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(
            d.join("1.sql"),
            "create table public.a (id int);\ncreate table public.b (id int);\n",
        )
        .unwrap();
        let mut r =
            lockpick_engine::scan(tmp.path(), &lockpick_engine::ScanOptions::new()).unwrap();
        let supa: Vec<_> = r
            .findings
            .iter()
            .filter(|f| f.rule_id == "LP-SUPA-001")
            .collect();
        assert!(supa.len() >= 2, "two tables, two findings");
        let fp = supa[0].fingerprint.clone();
        let l = parse_str(&format!(
            "[[exceptions]]\nrule = \"LP-SUPA-001\"\nfingerprint = \"{fp}\"\nreason = \"x\"\nexpires = \"{}\"\n",
            in_days(30)
        ))
        .unwrap();
        let before = r.findings.len();
        assert_eq!(l.apply(&mut r), 1);
        assert_eq!(r.findings.len(), before - 1);
        assert!(!r.findings.iter().any(|f| f.fingerprint == fp));
    }

    fn in_days(n: u64) -> String {
        add_days(&today().unwrap(), n)
    }

    #[test]
    fn critical_and_secret_rules_need_a_path_or_fingerprint_and_a_near_end() {
        // QA: a blanket exception hid a critical finding repo-wide.
        let until = in_days(30);
        for rule in ["LP-SUPA-001", "LP-SEC-002"] {
            let e = parse_str(&format!(
                "[[exceptions]]\nrule = \"{rule}\"\nreason = \"x\"\nexpires = \"{until}\"\n"
            ))
            .unwrap_err();
            let d = e.detail.unwrap();
            assert!(d.contains("needs a `path` or a `fingerprint`"), "{d}");
        }
        // A high rule may be waived project-wide (it is still listed).
        parse_str(&format!(
            "[[exceptions]]\nrule = \"LP-CFG-004\"\nreason = \"x\"\nexpires = \"{until}\"\n"
        ))
        .unwrap();
        // At most a year.
        let far = in_days(400);
        let e = parse_str(&format!(
            "[[exceptions]]\nrule = \"LP-CFG-004\"\nreason = \"x\"\nexpires = \"{far}\"\n"
        ))
        .unwrap_err();
        assert!(e.detail.unwrap().contains("more than a year"));
        parse_str(&format!(
            "[[exceptions]]\nrule = \"LP-CFG-004\"\nreason = \"x\"\nexpires = \"{}\"\n",
            in_days(360)
        ))
        .unwrap();
    }

    #[test]
    fn a_broken_clock_ends_every_exception() {
        // QA: `today()` falling back to 1970 kept every exception in force.
        let l = parse_str(&format!(
            "[[exceptions]]\nrule = \"LP-CFG-004\"\nreason = \"x\"\nexpires = \"{}\"\n",
            in_days(10)
        ))
        .unwrap()
        .on_day(CLOCK_FAILED);
        assert_eq!(l.exception_state(0), ExceptionState::Expired);
    }

    #[test]
    fn what_an_exception_hides_reaches_every_output() {
        // QA: an exception hid a critical finding and the report said
        // "A+ 100/100" with no trace in JSON, SARIF, Markdown, HTML or PDF.
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path().join("supabase/migrations");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("1.sql"), "create table public.a (id int);\n").unwrap();
        let mut r =
            lockpick_engine::scan(tmp.path(), &lockpick_engine::ScanOptions::new()).unwrap();
        r.findings.retain(|f| f.rule_id == "LP-SUPA-001");
        assert_eq!(r.findings.len(), 1, "the fixture needs one finding");
        let l = parse_str(&format!(
            "[[exceptions]]\nrule = \"LP-SUPA-001\"\npath = \"supabase/**\"\nreason = \"moving\"\nexpires = \"{}\"\n\
             [[exceptions]]\nrule = \"LP-CFG-004\"\nreason = \"vpn\"\nexpires = \"{}\"\n",
            in_days(30),
            in_days(30)
        ))
        .unwrap();
        assert_eq!(l.apply(&mut r), 1);
        assert!(r.findings.is_empty());
        assert_eq!(r.hidden_count(), 1);
        // Both exceptions are listed, even the one that hid nothing.
        assert_eq!(r.hidden.len(), 2);
        assert_eq!(r.hidden[0].worst, Some(Severity::Critical));
        assert_eq!(r.hidden[1].count, 0);

        let doc = lockpick_engine::output::to_report(&r, rules(), Lang::En);
        doc.check().unwrap();
        assert_eq!(doc.summary.hidden, 1);
        let json = serde_json::to_string(&doc).unwrap();
        assert!(json.contains("\"hidden\":1") && json.contains("\"reason\":\"moving\""));
        let sarif = lockpick_engine::output::to_sarif(&r, rules(), Lang::En).to_string();
        assert!(sarif.contains("\"hiddenCount\":1"), "{sarif}");
        assert!(sarif.contains("toolConfigurationNotifications"));
        let opts = lockpick_report::Options::default();
        let md = lockpick_report::markdown(&doc, &opts).unwrap();
        assert!(!md.contains("No problems found"), "{md}");
        assert!(
            md.contains("1 were hidden") || md.contains("hidden by the project"),
            "{md}"
        );
        assert!(md.contains("LP-SUPA-001 · supabase/**"), "{md}");
        assert!(!md.contains("A clean scan is good news"), "{md}");
        let html = lockpick_report::html(&doc, &opts).unwrap();
        assert!(
            html.contains("Hidden by the project&#39;s settings")
                || html.contains("Hidden by the project"),
            "html"
        );
        assert!(html.contains("LP-SUPA-001 · supabase/**"));
        #[cfg(feature = "pdf")]
        {
            let pdf = lockpick_report::pdf(&doc, &opts).unwrap();
            assert!(pdf.starts_with(b"%PDF"));
        }
        let view = crate::render::ReportView {
            lang: Lang::En,
            shown_path: ".",
            root: None,
            links: &crate::term::Links::Off,
            min: None,
            verbose: false,
            previous: None,
            config: l.summary(Lang::En),
            heading: None,
        };
        let text = crate::render::report(&doc, &view);
        assert!(
            text.contains("1 problem hidden by lockpick.toml (worst: critical)"),
            "{text}"
        );

        // QA2: the grade itself carries the hidden critical, in every format.
        assert_eq!(r.hidden[0].critical, 1);
        assert!(json.contains("\"critical\":1"), "{json}");
        let note = "(with 1 critical finding hidden by an exception)";
        let grade = &doc.score.as_ref().unwrap().grade;
        // Markdown escapes the parentheses.
        let md_note = note.replace('(', r"\(").replace(')', r"\)");
        assert!(md.contains(&format!("{grade} {md_note} · 100/100")), "{md}");
        assert!(html.contains(note), "html");
        let head = text.lines().find(|l| l.contains("GRADE")).unwrap();
        assert!(head.contains(&format!("GRADE {grade} {note}")), "{head}");

        // QA2: Portuguese agrees with one hidden finding.
        let pt = lockpick_engine::output::to_report(&r, rules(), Lang::Pt);
        let md = lockpick_report::markdown(&pt, &opts).unwrap();
        assert!(
            md.contains(&format!(r"{grade} \(com 1 crítica ocultada por exceção\)")),
            "{md}"
        );
        assert!(md.contains("1 oculto, pior crítica"), "{md}");
        assert!(!md.contains("1 ocultos") && !md.contains("1 foram"), "{md}");
        let view = crate::render::ReportView {
            lang: Lang::Pt,
            config: l.summary(Lang::Pt),
            ..view
        };
        let text = crate::render::report(&pt, &view);
        assert!(
            text.contains("1 problema oculto pelo lockpick.toml (pior: crítica)"),
            "{text}"
        );
        assert!(
            text.contains("(com 1 crítica ocultada por exceção)"),
            "{text}"
        );
    }

    #[test]
    fn a_critical_hidden_by_a_path_ignore_marks_the_grade_and_the_badge() {
        // QA (block 4): only `[[exceptions]]` counted, so `[paths] ignore`
        // hiding a critical left a clean "A+" badge.
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path().join("supabase/migrations");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("1.sql"), "create table public.a (id int);\n").unwrap();
        let mut r =
            lockpick_engine::scan(tmp.path(), &lockpick_engine::ScanOptions::new()).unwrap();
        r.findings.retain(|f| f.rule_id == "LP-SUPA-001");
        assert_eq!(r.findings.len(), 1, "the fixture needs one finding");
        let l = parse_str("[paths]\nignore = [\"supabase/**\"]\n").unwrap();
        assert_eq!(l.apply(&mut r), 1);
        assert_eq!(r.hidden.len(), 1);
        assert_eq!(r.hidden[0].kind, HiddenKind::Ignore);
        assert_eq!(r.hidden[0].critical, 1);

        let doc = lockpick_engine::output::to_report(&r, rules(), Lang::En);
        assert_eq!(doc.critical_hidden(), 1);
        let note = "(with 1 critical finding hidden by lockpick.toml)";
        assert_eq!(doc.grade_note(false).as_deref(), Some(note));
        let grade = &doc.score.as_ref().unwrap().grade;
        let badge = crate::badge::svg(&doc);
        assert!(badge.contains(&format!(">{grade}*</text>")), "{badge}");
        assert!(badge.contains(note), "{badge}");
        assert!(!badge.contains("supabase"), "{badge}");

        let pt = lockpick_engine::output::to_report(&r, rules(), Lang::Pt);
        assert_eq!(
            pt.grade_note(true).as_deref(),
            Some("(com 1 crítica ocultada pelo lockpick.toml)")
        );
        let md = lockpick_report::markdown(&pt, &lockpick_report::Options::default()).unwrap();
        assert!(
            md.contains(r"\(com 1 crítica ocultada pelo lockpick.toml\)"),
            "{md}"
        );
    }

    #[test]
    fn a_check_that_did_not_run_reaches_every_output() {
        // QA: SQL without any sign of Supabase skipped SUPA-001/004 and the
        // report looked clean.
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path().join("db/migrations");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("1.sql"), "create table public.a (id int);\n").unwrap();
        let r = lockpick_engine::scan(tmp.path(), &lockpick_engine::ScanOptions::new()).unwrap();
        assert_eq!(r.notices.len(), 1, "{:?}", r.notices);
        let doc = lockpick_engine::output::to_report(&r, rules(), Lang::En);
        doc.check().unwrap();
        let json = serde_json::to_string(&doc).unwrap();
        assert!(
            json.contains("\"code\":\"supabase-not-detected\""),
            "{json}"
        );
        let sarif = lockpick_engine::output::to_sarif(&r, rules(), Lang::En).to_string();
        assert!(sarif.contains("toolExecutionNotifications"), "{sarif}");
        let opts = lockpick_report::Options::default();
        let md = lockpick_report::markdown(&doc, &opts).unwrap();
        assert!(
            md.contains("About this scan") && md.contains("did not run"),
            "{md}"
        );
        assert!(!md.contains("A clean scan is good news"), "{md}");
        let html = lockpick_report::html(&doc, &opts).unwrap();
        assert!(html.contains("About this scan"));
        #[cfg(feature = "pdf")]
        {
            let pdf = lockpick_report::pdf(&doc, &opts).unwrap();
            assert!(pdf.starts_with(b"%PDF"));
        }
        let view = crate::render::ReportView {
            lang: Lang::En,
            shown_path: ".",
            root: None,
            links: &crate::term::Links::Off,
            min: None,
            verbose: false,
            previous: None,
            config: None,
            heading: None,
        };
        let text = crate::render::report(&doc, &view);
        assert!(text.contains("SUPA-*) did not run"), "{text}");
        // The hint works.
        let l = parse_str("[project]\nsupabase = true\n").unwrap();
        assert_eq!(l.config.project.supabase, Some(true));
    }
}
