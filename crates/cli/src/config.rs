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
use lockpick_engine::{Lang, Report, RuleSet, Severity};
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

/// A loaded, validated configuration and where it came from.
#[derive(Debug, Default)]
pub struct Loaded {
    pub path: Option<PathBuf>,
    pub config: Config,
    ignore: Option<GlobSet>,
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
    Ok(Loaded {
        path: Some(path.to_path_buf()),
        config,
        ignore,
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

    /// Applies severity changes and path ignores to a finished scan.
    /// Returns how many findings the ignores removed.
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
        let Some(set) = &self.ignore else {
            return 0;
        };
        let before = report.findings.len();
        report.findings.retain(|f| !set.is_match(&f.file));
        before - report.findings.len()
    }

    /// [`Loaded::apply`] and [`Loaded::rules_to_run`] for findings already in
    /// the report format (`lockpick ci --staged`, which scans with every rule).
    pub fn apply_to_findings(&self, findings: &mut Vec<schema::Finding>, rules: &RuleSet) {
        let run = self.rules_to_run(&[], rules);
        findings.retain(|f| {
            (run.is_empty() || run.iter().any(|id| id.eq_ignore_ascii_case(&f.rule_id)))
                && !self
                    .ignore
                    .as_ref()
                    .is_some_and(|set| set.is_match(&f.file))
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
        if parts.is_empty() {
            Some(name)
        } else {
            Some(format!("{name} · {}", parts.join(" · ")))
        }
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
}
