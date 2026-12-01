// SPDX-License-Identifier: AGPL-3.0-only
//! `lockpick-bench`: precision and recall of every Lockpick rule on projects
//! whose true and false positives were triaged by hand.
//!
//! A *case* is a folder with a `case.json` (see [`Case`]) and the project
//! itself: `app/` for synthetic cases, or a pinned public repository fetched
//! read-only into a sources folder for real ones. Each finding is matched to a
//! label:
//!
//! - a `tp` label it matches: true positive (the label counts once);
//! - an `fp` label it matches: known false positive;
//! - no label: false positive too, and listed under `unlabeled` for triage;
//! - a `tp` label nothing matched: false negative.
//!
//! `gap` labels are real holes no rule covers yet. They do not change any
//! rule's numbers; they are counted so coverage work can be measured.

use anyhow::{bail, ensure, Context, Result};
use lockpick_engine::{builtin_rules, Finding};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Points (0–100 scale) a rule's precision or recall may drop before the
/// check fails (plan Q1: "a CI falha se a precisão de uma regra cair mais de
/// 2 pontos").
pub const MAX_DROP_POINTS: f64 = 2.0;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Case {
    /// Same as the folder name.
    pub id: String,
    pub title: String,
    /// What the app is built with (`lovable`, `vite`, `nextjs`, `supabase`...).
    pub stack: Vec<String>,
    /// Real repositories are never public: their names and per-case results
    /// stay out of everything we publish (see `bench/README.md`).
    #[serde(default = "yes")]
    pub public: bool,
    /// For real repositories: where the code comes from, pinned.
    #[serde(default)]
    pub source: Option<Source>,
    /// Who triaged the labels (two people for a case to count as reviewed).
    #[serde(default)]
    pub reviewers: Vec<String>,
    pub labels: Vec<Label>,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    /// `owner/name` on GitHub.
    pub repo: String,
    /// Full 40-hex commit: a branch name would make the numbers drift.
    pub commit: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Tp,
    Fp,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Label {
    /// The rule that should (tp) or should not (fp) fire here.
    #[serde(default)]
    pub rule: Option<String>,
    /// A hole no rule covers yet, by a stable kebab-case name.
    #[serde(default)]
    pub gap: Option<String>,
    pub file: String,
    /// Omit when the rule may point anywhere in the file.
    #[serde(default)]
    pub line: Option<usize>,
    pub verdict: Verdict,
    /// Why: what makes it a real hole, or why the finding is wrong.
    pub note: String,
}

impl Case {
    pub fn load(dir: &Path) -> Result<Case> {
        let path = dir.join("case.json");
        let text = std::fs::read_to_string(&path)
            .with_context(|| format!("reading {}", path.display()))?;
        let case: Case =
            serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
        case.validate(dir)?;
        Ok(case)
    }

    fn validate(&self, dir: &Path) -> Result<()> {
        let name = dir.file_name().map(|n| n.to_string_lossy().into_owned());
        ensure!(
            name.as_deref() == Some(self.id.as_str()),
            "case id {:?} must match its folder {:?}",
            self.id,
            name
        );
        if let Some(s) = &self.source {
            ensure!(
                s.commit.len() == 40 && s.commit.bytes().all(|b| b.is_ascii_hexdigit()),
                "{}: source.commit must be a full commit hash",
                self.id
            );
            ensure!(
                !self.public,
                "{}: a real repository is never public",
                self.id
            );
        }
        let rules = builtin_rules();
        for l in &self.labels {
            match (&l.rule, &l.gap) {
                (Some(r), None) => ensure!(
                    rules.get(r).is_some(),
                    "{}: unknown rule {r} (a hole without a rule is a `gap`)",
                    self.id
                ),
                (None, Some(g)) => {
                    ensure!(
                        l.verdict == Verdict::Tp,
                        "{}: gap {g} must be a tp label",
                        self.id
                    );
                    ensure!(
                        !g.is_empty() && g.bytes().all(|b| b.is_ascii_lowercase() || b == b'-'),
                        "{}: gap names are kebab-case, got {g:?}",
                        self.id
                    );
                }
                _ => bail!("{}: a label has exactly one of `rule` or `gap`", self.id),
            }
            ensure!(
                !l.note.trim().is_empty(),
                "{}: every label says why",
                self.id
            );
        }
        Ok(())
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Counts {
    pub tp: usize,
    pub fp: usize,
    #[serde(rename = "fn")]
    pub fn_: usize,
}

impl Counts {
    fn add(&mut self, o: Counts) {
        self.tp += o.tp;
        self.fp += o.fp;
        self.fn_ += o.fn_;
    }
}

/// Precision and recall in points (0–100, two decimals); `None` when there is
/// nothing to divide.
#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Metrics {
    #[serde(flatten)]
    pub counts: Counts,
    pub precision: Option<f64>,
    pub recall: Option<f64>,
}

fn points(num: usize, den: usize) -> Option<f64> {
    (den > 0).then(|| (num as f64 * 10000.0 / den as f64).round() / 100.0)
}

impl From<Counts> for Metrics {
    fn from(c: Counts) -> Self {
        Metrics {
            counts: c,
            precision: points(c.tp, c.tp + c.fp),
            recall: points(c.tp, c.tp + c.fn_),
        }
    }
}

/// A finding no label explains, to be triaged.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Loose {
    pub rule: String,
    pub file: String,
    pub line: usize,
}

#[derive(Debug, Default)]
pub struct CaseResult {
    pub per_rule: BTreeMap<String, Counts>,
    pub gaps: BTreeMap<String, usize>,
    pub unlabeled: Vec<Loose>,
    /// Missed `tp` labels, for the private triage report.
    pub missed: Vec<Loose>,
}

fn matches(l: &Label, f: &Finding) -> bool {
    l.rule
        .as_deref()
        .is_some_and(|r| r.eq_ignore_ascii_case(&f.rule_id))
        && l.file == f.file
        && l.line.is_none_or(|n| n == f.line)
}

/// Scores one case's findings against its labels.
pub fn score(case: &Case, findings: &[Finding]) -> CaseResult {
    let mut r = CaseResult::default();
    let mut hit = vec![false; case.labels.len()];
    for f in findings {
        let c = r.per_rule.entry(f.rule_id.clone()).or_default();
        // Two findings of one rule in one file can be two holes (two
        // vulnerable packages in a lockfile): each takes a label not yet hit
        // before reusing one.
        let unused = (0..case.labels.len()).find(|&i| !hit[i] && matches(&case.labels[i], f));
        match unused.or_else(|| case.labels.iter().position(|l| matches(l, f))) {
            Some(i) if case.labels[i].verdict == Verdict::Tp => {
                if !hit[i] {
                    c.tp += 1;
                }
                hit[i] = true;
            }
            Some(_) => c.fp += 1,
            None => {
                c.fp += 1;
                r.unlabeled.push(Loose {
                    rule: f.rule_id.clone(),
                    file: f.file.clone(),
                    line: f.line,
                });
            }
        }
    }
    for (l, hit) in case.labels.iter().zip(hit) {
        match (&l.rule, &l.gap) {
            (Some(rule), _) if l.verdict == Verdict::Tp && !hit => {
                r.per_rule.entry(rule.clone()).or_default().fn_ += 1;
                r.missed.push(Loose {
                    rule: rule.clone(),
                    file: l.file.clone(),
                    line: l.line.unwrap_or(0),
                });
            }
            (None, Some(g)) => *r.gaps.entry(g.clone()).or_default() += 1,
            _ => {}
        }
    }
    r.unlabeled.sort();
    r
}

/// What `results.json` holds. Public by construction: real cases only add to
/// the aggregates, never appear by name.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Results {
    pub engine: String,
    pub overall: Metrics,
    pub rules: BTreeMap<String, Metrics>,
    pub gaps: BTreeMap<String, usize>,
    pub suites: BTreeMap<String, Suite>,
    pub cases: Vec<PublicCase>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Suite {
    pub cases: usize,
    /// Cases whose labels two people triaged.
    pub reviewed: usize,
    pub overall: Metrics,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PublicCase {
    pub id: String,
    pub title: String,
    pub stack: Vec<String>,
    #[serde(flatten)]
    pub counts: Counts,
    pub gaps: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unlabeled: Vec<Loose>,
}

/// Where each case's project is.
pub struct Located {
    pub suite: String,
    pub dir: PathBuf,
    pub case: Case,
    pub project: PathBuf,
}

/// Finds the cases under `dir`. Real cases (with a `source`) read their code
/// from `sources/<id>/`, filled by `bench/scripts/fetch-real.sh`.
pub fn discover(suite: &str, dir: &Path, sources: Option<&Path>) -> Result<Vec<Located>> {
    let mut out = Vec::new();
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .with_context(|| format!("reading {}", dir.display()))?
        .flatten()
        .filter(|e| e.path().join("case.json").is_file())
        .collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let case = Case::load(&e.path())?;
        let project = match &case.source {
            None => e.path().join("app"),
            Some(_) => sources
                .with_context(|| format!("{}: real cases need --sources", case.id))?
                .join(&case.id),
        };
        ensure!(
            project.is_dir(),
            "{}: no project at {} (fetch it first)",
            case.id,
            project.display()
        );
        out.push(Located {
            suite: suite.to_string(),
            dir: e.path(),
            case,
            project,
        });
    }
    Ok(out)
}

/// Copies a synthetic app to a temp folder with the fixture placeholders
/// (`{{JWT:service_role}}`, `{{FILL:40}}`...) expanded, so the repository
/// never holds a credential-shaped string.
pub fn materialize(app: &Path) -> Result<tempfile::TempDir> {
    fn copy(from: &Path, to: &Path) -> Result<()> {
        std::fs::create_dir_all(to)?;
        for e in std::fs::read_dir(from)? {
            let e = e?;
            let t = e.file_type()?;
            let dest = to.join(e.file_name());
            if t.is_dir() {
                copy(&e.path(), &dest)?;
            } else if t.is_file() {
                let bytes = std::fs::read(e.path())?;
                match String::from_utf8(bytes) {
                    Ok(s) => std::fs::write(&dest, lockpick_engine::testing::expand(&s))?,
                    Err(e) => std::fs::write(&dest, e.into_bytes())?,
                }
            }
            // Links are skipped: a synthetic case has none.
        }
        Ok(())
    }
    let tmp = tempfile::tempdir()?;
    copy(app, tmp.path())?;
    Ok(tmp)
}

/// Runs every case and adds them up.
pub fn run(cases: &[Located]) -> Result<(Results, Vec<(String, CaseResult)>)> {
    let mut res = Results {
        engine: lockpick_engine::VERSION.to_string(),
        ..Default::default()
    };
    let mut per_rule: BTreeMap<String, Counts> = BTreeMap::new();
    let mut private = Vec::new();
    for loc in cases {
        let copy;
        let root = if loc.case.source.is_none() {
            copy = materialize(&loc.project)?;
            copy.path().to_path_buf()
        } else {
            loc.project.clone()
        };
        let report = lockpick_engine::scan(&root, &Default::default())
            .with_context(|| format!("scanning {}", loc.case.id))?;
        let r = score(&loc.case, &report.findings);

        let mut total = Counts::default();
        for (rule, c) in &r.per_rule {
            per_rule.entry(rule.clone()).or_default().add(*c);
            total.add(*c);
        }
        for (g, n) in &r.gaps {
            *res.gaps.entry(g.clone()).or_default() += n;
        }
        let suite = res.suites.entry(loc.suite.clone()).or_default();
        suite.cases += 1;
        suite.reviewed +=
            usize::from(loc.case.reviewers.iter().collect::<BTreeSet<_>>().len() >= 2);
        let mut sc = suite.overall.counts;
        sc.add(total);
        suite.overall = sc.into();

        if loc.case.public {
            res.cases.push(PublicCase {
                id: loc.case.id.clone(),
                title: loc.case.title.clone(),
                stack: loc.case.stack.clone(),
                counts: total,
                gaps: r.gaps.values().sum(),
                unlabeled: r.unlabeled.clone(),
            });
        }
        private.push((loc.case.id.clone(), r));
    }
    // Every bundled rule is listed, even with nothing to measure yet.
    for rule in &builtin_rules().rules {
        per_rule.entry(rule.rule.id.clone()).or_default();
    }
    let mut overall = Counts::default();
    for (rule, c) in per_rule {
        overall.add(c);
        res.rules.insert(rule, c.into());
    }
    res.overall = overall.into();
    Ok((res, private))
}

/// A rule whose precision or recall fell more than [`MAX_DROP_POINTS`].
#[derive(Debug, PartialEq)]
pub struct Regression {
    pub rule: String,
    pub metric: &'static str,
    pub before: f64,
    pub after: Option<f64>,
}

/// Compares against the committed baseline. A metric that becomes
/// unmeasurable (the rule stopped firing at all) counts as a drop to 0.
pub fn regressions(baseline: &Results, now: &Results) -> Vec<Regression> {
    let mut out = Vec::new();
    let mut check = |rule: &str, metric: &'static str, b: Option<f64>, a: Option<f64>| {
        if let Some(b) = b {
            if a.unwrap_or(0.0) < b - MAX_DROP_POINTS {
                out.push(Regression {
                    rule: rule.to_string(),
                    metric,
                    before: b,
                    after: a,
                });
            }
        }
    };
    for (rule, b) in &baseline.rules {
        let a = now.rules.get(rule).copied().unwrap_or_default();
        check(rule, "precision", b.precision, a.precision);
        check(rule, "recall", b.recall, a.recall);
    }
    check(
        "overall",
        "precision",
        baseline.overall.precision,
        now.overall.precision,
    );
    check(
        "overall",
        "recall",
        baseline.overall.recall,
        now.overall.recall,
    );
    out
}

fn fmt(p: Option<f64>) -> String {
    p.map_or("—".into(), |v| format!("{v:.1}"))
}

/// The table printed to the terminal and to the CI job summary.
pub fn markdown(r: &Results, baseline: Option<&Results>) -> String {
    let mut s = String::new();
    s.push_str(&format!("## lockpick-bench (engine {})\n\n", r.engine));
    for (name, suite) in &r.suites {
        s.push_str(&format!(
            "- **{name}**: {} cases ({} reviewed by two people), precision {}, recall {}\n",
            suite.cases,
            suite.reviewed,
            fmt(suite.overall.precision),
            fmt(suite.overall.recall)
        ));
    }
    s.push_str("\n| Rule | TP | FP | FN | Precision | Recall |\n|---|---:|---:|---:|---:|---:|\n");
    let delta = |now: Option<f64>, before: Option<f64>| match (now, before) {
        (Some(a), Some(b)) if (a - b).abs() >= 0.01 => format!(" ({:+.1})", a - b),
        _ => String::new(),
    };
    let row = |name: &str, m: &Metrics, b: Option<&Metrics>| {
        format!(
            "| {name} | {} | {} | {} | {}{} | {}{} |\n",
            m.counts.tp,
            m.counts.fp,
            m.counts.fn_,
            fmt(m.precision),
            delta(m.precision, b.and_then(|b| b.precision)),
            fmt(m.recall),
            delta(m.recall, b.and_then(|b| b.recall)),
        )
    };
    for (rule, m) in &r.rules {
        s.push_str(&row(rule, m, baseline.and_then(|b| b.rules.get(rule))));
    }
    s.push_str(&row(
        "**all rules**",
        &r.overall,
        baseline.map(|b| &b.overall),
    ));
    if !r.gaps.is_empty() {
        s.push_str("\nHoles no rule covers yet (labeled, not counted above):\n\n");
        for (g, n) in &r.gaps {
            s.push_str(&format!("- `{g}`: {n}\n"));
        }
    }
    let loose: Vec<_> = r
        .cases
        .iter()
        .flat_map(|c| c.unlabeled.iter().map(move |l| (&c.id, l)))
        .collect();
    if !loose.is_empty() {
        s.push_str("\nUnlabeled findings (triage them into the case's labels):\n\n");
        for (id, l) in loose {
            s.push_str(&format!("- {id}: {} at {}:{}\n", l.rule, l.file, l.line));
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn case(labels: serde_json::Value) -> Case {
        serde_json::from_value(serde_json::json!({
            "id": "t", "title": "t", "stack": [], "labels": labels
        }))
        .unwrap()
    }

    fn finding(rule: &str, file: &str, line: usize) -> Finding {
        serde_json::from_value(serde_json::json!({
            "rule_id": rule, "severity": "high", "file": file, "line": line,
            "column": 1, "snippet": [], "client_exposed": false, "fingerprint": ""
        }))
        .expect("a minimal finding")
    }

    #[test]
    fn scores_tp_fp_fn_and_unlabeled() {
        let c = case(serde_json::json!([
            {"rule": "LP-SEC-001", "file": "a.ts", "line": 3, "verdict": "tp", "note": "x"},
            {"rule": "LP-SEC-002", "file": "b.ts", "verdict": "fp", "note": "x"},
            {"rule": "LP-SEC-003", "file": "c.ts", "verdict": "tp", "note": "x"},
            {"gap": "some-hole", "file": "d.ts", "verdict": "tp", "note": "x"}
        ]));
        let r = score(
            &c,
            &[
                finding("LP-SEC-001", "a.ts", 3),
                finding("LP-SEC-001", "a.ts", 3),
                finding("LP-SEC-002", "b.ts", 9),
                finding("LP-SEC-004", "e.ts", 1),
            ],
        );
        let get = |id: &str| r.per_rule.get(id).copied().unwrap_or_default();
        // A duplicate finding for a label already hit counts neither way.
        assert_eq!(
            get("LP-SEC-001"),
            Counts {
                tp: 1,
                fp: 0,
                fn_: 0
            }
        );
        assert_eq!(
            get("LP-SEC-002"),
            Counts {
                tp: 0,
                fp: 1,
                fn_: 0
            }
        );
        assert_eq!(
            get("LP-SEC-003"),
            Counts {
                tp: 0,
                fp: 0,
                fn_: 1
            }
        );
        assert_eq!(
            get("LP-SEC-004"),
            Counts {
                tp: 0,
                fp: 1,
                fn_: 0
            }
        );
        assert_eq!(r.unlabeled.len(), 1);
        assert_eq!(r.gaps.get("some-hole"), Some(&1));
        assert_eq!(r.missed.len(), 1);
    }

    #[test]
    fn two_findings_take_two_labels_on_one_file() {
        let c = case(serde_json::json!([
            {"rule": "LP-DEP-001", "file": "package.json", "verdict": "tp", "note": "next"},
            {"rule": "LP-DEP-001", "file": "package.json", "verdict": "tp", "note": "axios"}
        ]));
        let r = score(
            &c,
            &[
                finding("LP-DEP-001", "package.json", 5),
                finding("LP-DEP-001", "package.json", 6),
            ],
        );
        assert_eq!(
            r.per_rule["LP-DEP-001"],
            Counts {
                tp: 2,
                fp: 0,
                fn_: 0
            }
        );
    }

    #[test]
    fn metrics_and_regressions() {
        let m: Metrics = Counts {
            tp: 3,
            fp: 1,
            fn_: 1,
        }
        .into();
        assert_eq!(m.precision, Some(75.0));
        assert_eq!(m.recall, Some(75.0));
        assert_eq!(Metrics::from(Counts::default()).precision, None);

        let with = |tp, fp, fn_| {
            let mut r = Results::default();
            r.rules
                .insert("LP-SEC-001".into(), Counts { tp, fp, fn_ }.into());
            r.overall = Counts { tp, fp, fn_ }.into();
            r
        };
        let base = with(50, 0, 0);
        // One false positive in 51: 98.04, inside the 2-point margin.
        assert!(regressions(&base, &with(50, 1, 0)).is_empty());
        // Two in 52: 96.15, outside.
        let regs = regressions(&base, &with(50, 2, 0));
        assert_eq!(regs.len(), 2, "{regs:?}");
        assert!(regs.iter().all(|r| r.metric == "precision"));
        // A rule that stops firing is a drop to zero, not "unmeasurable, fine".
        let regs = regressions(&base, &with(0, 0, 0));
        assert!(regs
            .iter()
            .any(|r| r.rule == "LP-SEC-001" && r.after.is_none()));
    }

    #[test]
    fn rejects_bad_cases() {
        let dir = tempfile::tempdir().unwrap();
        let at = dir.path().join("t");
        std::fs::create_dir(&at).unwrap();
        let write =
            |v: serde_json::Value| std::fs::write(at.join("case.json"), v.to_string()).unwrap();
        let base = |labels: serde_json::Value| serde_json::json!({"id": "t", "title": "t", "stack": [], "labels": labels});

        write(base(
            serde_json::json!([{"rule": "LP-NOPE-999", "file": "a", "verdict": "tp", "note": "x"}]),
        ));
        assert!(Case::load(&at).is_err(), "unknown rule");
        write(base(
            serde_json::json!([{"gap": "x", "file": "a", "verdict": "fp", "note": "x"}]),
        ));
        assert!(Case::load(&at).is_err(), "a gap is always tp");
        write(base(
            serde_json::json!([{"rule": "LP-SEC-001", "file": "a", "verdict": "tp", "note": " "}]),
        ));
        assert!(Case::load(&at).is_err(), "a label says why");
        let mut real = base(serde_json::json!([]));
        real["source"] = serde_json::json!({"repo": "o/n", "commit": "a".repeat(40)});
        write(real.clone());
        assert!(
            Case::load(&at).is_err(),
            "a real repository is never public"
        );
        real["public"] = false.into();
        real["source"]["commit"] = "main".into();
        write(real.clone());
        assert!(Case::load(&at).is_err(), "pinned by full commit");
        real["source"]["commit"] = "a".repeat(40).into();
        write(real);
        assert!(Case::load(&at).is_ok());
    }

    #[test]
    fn real_cases_stay_out_of_public_results() {
        let c = Located {
            suite: "real".into(),
            dir: PathBuf::new(),
            case: serde_json::from_value(serde_json::json!({
                "id": "someone-app", "title": "t", "stack": [], "public": false,
                "source": {"repo": "someone/app", "commit": "a".repeat(40)}, "labels": []
            }))
            .unwrap(),
            project: tempfile::tempdir().unwrap().keep(),
        };
        let (res, private) = run(std::slice::from_ref(&c)).unwrap();
        let json = serde_json::to_string(&res).unwrap();
        assert!(!json.contains("someone"), "{json}");
        assert_eq!(res.suites["real"].cases, 1);
        assert_eq!(private.len(), 1);
        let _ = std::fs::remove_dir_all(&c.project);
    }
}
