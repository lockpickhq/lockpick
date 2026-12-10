// SPDX-License-Identifier: AGPL-3.0-only
//! The view: everything a template shows, already counted, ordered, labeled
//! and translated. HTML, Markdown and the PDF all render this one structure,
//! so they can never disagree on a number or a word.

use lockpick_report_schema::{Category, Finding, Report, Severity, Status};
use serde::Serialize;

use crate::brand::Checked;
use crate::i18n::{Lang, Words};
use crate::{Error, Options};

const SEVERITIES: [Severity; 5] = [
    Severity::Critical,
    Severity::High,
    Severity::Medium,
    Severity::Low,
    Severity::Info,
];

/// A run of text where `code` spans were written between backticks.
pub type Rich = Vec<Span>;

#[derive(Clone, Debug, Serialize)]
pub struct Span {
    pub code: bool,
    pub text: String,
}

#[derive(Debug, Serialize)]
pub struct View {
    pub lang: &'static str,
    pub words: &'static Words,
    /// `<title>` and PDF title.
    pub doc_title: String,
    /// The project's name, from the options or the last part of `root`.
    pub project: Option<String>,
    pub date: Option<String>,
    pub date_iso: Option<String>,
    pub brand: Option<BrandView>,
    pub empty: bool,
    pub score: Option<ScoreView>,
    /// The layperson's summary: one verdict, then plain sentences.
    pub verdict: String,
    pub verdict_level: &'static str,
    pub lines: Vec<String>,
    pub severities: Vec<SevCount>,
    pub total: u64,
    pub categories: Vec<CatView>,
    pub priorities: Vec<Priority>,
    pub groups: Vec<GroupView>,
    pub fixed: Vec<FixedView>,
    pub skipped: Vec<SkippedView>,
    /// What the project's settings (`lockpick.toml`) hid from the report.
    pub hidden: Vec<HiddenView>,
    /// Findings they hid, in total.
    pub hidden_total: u64,
    /// Things about the scan itself (a check that did not run, ...).
    pub notices: Vec<String>,
    pub technical: Vec<Row>,
    pub attestation: Option<String>,
    pub tool: String,
    pub method_note: &'static str,
}

#[derive(Debug, Serialize)]
pub struct BrandView {
    pub agency: String,
    pub client: Option<String>,
    pub accent: Option<String>,
    pub white_label: bool,
    pub logo_ext: Option<&'static str>,
    #[serde(skip)]
    pub logo: Option<crate::brand::Logo>,
}

#[derive(Debug, Serialize)]
pub struct ScoreView {
    pub overall: u32,
    pub grade: String,
    /// `a`, `b`, `c`, `d` or `f`: which color the grade wears.
    pub tone: &'static str,
    /// Shown right after the grade when an exception hides a critical finding.
    pub note: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct SevCount {
    pub id: &'static str,
    pub label: &'static str,
    pub count: u64,
}

#[derive(Debug, Serialize)]
pub struct CatView {
    pub id: &'static str,
    pub label: &'static str,
    pub blurb: &'static str,
    pub score: u32,
    pub tenths: u32,
    pub grade: String,
    pub tone: &'static str,
    pub findings: u64,
    pub worst: Option<&'static str>,
    pub worst_label: Option<&'static str>,
}

#[derive(Debug, Serialize)]
pub struct Priority {
    pub anchor: String,
    pub rule_id: String,
    pub severity: &'static str,
    pub severity_label: &'static str,
    pub title: String,
    pub count: u64,
}

#[derive(Debug, Serialize)]
pub struct GroupView {
    pub anchor: String,
    pub rule_id: String,
    pub severity: &'static str,
    pub severity_label: &'static str,
    pub category: &'static str,
    pub category_label: &'static str,
    pub title: String,
    pub count: u64,
    pub count_label: String,
    pub autofix: bool,
    pub explain: Rich,
    pub attack: Rich,
    pub fix: Rich,
    pub references: Vec<Reference>,
    pub locations: Vec<Location>,
}

#[derive(Debug, Serialize)]
pub struct Location {
    pub fingerprint: String,
    /// `src/lib/ai.ts:3`.
    pub at: String,
    pub file: String,
    pub line: u64,
    /// What is particular to this location (the title after the rule's).
    pub detail: Rich,
    pub confidence: &'static str,
    pub client_exposed: bool,
    pub snippet: Vec<CodeLine>,
    pub evidence: Option<Rich>,
    /// "Why is this a finding?": what the scan saw here.
    pub why: Vec<Rich>,
}

#[derive(Debug, Serialize)]
pub struct CodeLine {
    pub line: u64,
    pub text: String,
    pub highlight: bool,
}

#[derive(Debug, Serialize)]
pub struct Reference {
    pub url: String,
    /// Shown as a link only when it is an `https://` URL.
    pub link: bool,
    /// The host, for the label.
    pub label: String,
}

#[derive(Debug, Serialize)]
pub struct FixedView {
    pub rule_id: String,
    pub title: String,
    pub file: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct SkippedView {
    pub path: String,
    pub reason: &'static str,
}

#[derive(Debug, Serialize)]
pub struct HiddenView {
    /// `LP-SEC-002 · src/legacy/**`, or the ignored glob.
    pub what: String,
    /// How many it hid this time, and the worst of them.
    pub count: String,
    /// The reason and the end date, for an exception.
    pub why: String,
}

#[derive(Debug, Serialize)]
pub struct Row {
    pub label: &'static str,
    pub value: String,
    pub mono: bool,
}

/// Splits `a `b` c` into text and code spans. An unmatched backtick stays text.
pub fn rich(s: &str) -> Rich {
    let mut out = Vec::new();
    let mut rest = s;
    while let Some(open) = rest.find('`') {
        let Some(len) = rest[open + 1..].find('`') else {
            break;
        };
        if open > 0 {
            out.push(Span {
                code: false,
                text: rest[..open].to_string(),
            });
        }
        let code = &rest[open + 1..open + 1 + len];
        if !code.is_empty() {
            out.push(Span {
                code: true,
                text: code.to_string(),
            });
        }
        rest = &rest[open + 2 + len..];
    }
    if !rest.is_empty() {
        out.push(Span {
            code: false,
            text: rest.to_string(),
        });
    }
    out
}

pub fn sev_id(s: Severity) -> &'static str {
    match s {
        Severity::Critical => "critical",
        Severity::High => "high",
        Severity::Medium => "medium",
        Severity::Low => "low",
        Severity::Info => "info",
    }
}

pub fn cat_id(c: Category) -> &'static str {
    match c {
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

fn tone(grade: &str) -> &'static str {
    match grade.chars().next() {
        Some('A') => "a",
        Some('B') => "b",
        Some('C') => "c",
        Some('D') => "d",
        _ => "f",
    }
}

/// `rule-lp-sec-009`: safe in an `id` and an `href`.
fn anchor(rule_id: &str) -> String {
    let mut a = String::from("rule-");
    a.extend(rule_id.chars().map(|c| {
        if c.is_ascii_alphanumeric() {
            c.to_ascii_lowercase()
        } else {
            '-'
        }
    }));
    a
}

fn reference(url: &str) -> Reference {
    let link = url.starts_with("https://")
        && url.len() <= 2048
        && !url.chars().any(|c| c.is_whitespace() || c.is_control());
    let label = if link {
        let host = &url["https://".len()..];
        host.split(['/', '?', '#'])
            .next()
            .unwrap_or(host)
            .to_string()
    } else {
        url.to_string()
    };
    Reference {
        url: url.to_string(),
        link,
        label,
    }
}

/// The project name from `root`: its last segment, unless redacted to `.`.
fn project_from_root(root: &str) -> Option<String> {
    let last = root
        .trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()?;
    (!last.is_empty() && last != "." && !last.ends_with(':')).then(|| last.to_string())
}

/// The finding's own detail: its title minus the rule title in front.
fn detail(f: &Finding, rule_title: &str) -> Rich {
    let t = f.title.as_str();
    let own = t
        .strip_prefix(rule_title)
        .map(|r| r.trim_start_matches([':', ' ', '·', '—', '-']))
        .unwrap_or(t);
    if own.is_empty() {
        Vec::new()
    } else {
        rich(own)
    }
}

impl View {
    pub fn build(report: &Report, opts: &Options) -> Result<View, Error> {
        report.check().map_err(Error::Report)?;
        let lang = Lang::parse(&report.lang);
        let w = lang.words();
        let brand: Option<Checked> = opts.brand.as_ref().map(|b| b.check()).transpose()?;

        let project = match &opts.project {
            Some(p) if !p.trim().is_empty() => Some(p.trim().chars().take(120).collect()),
            _ => project_from_root(&report.root),
        };
        let doc_title = match &project {
            Some(p) => format!("{} · {p}", w.report),
            None => w.report.to_string(),
        };

        let empty = report.status == Status::Empty;
        let score = report.score.as_ref().map(|s| ScoreView {
            overall: s.overall,
            grade: s.grade.clone(),
            tone: tone(&s.grade),
            note: report.grade_note(lang == Lang::Pt),
        });

        let sum = &report.summary;
        let severities: Vec<SevCount> = SEVERITIES
            .iter()
            .filter(|&&s| s != Severity::Info || sum.by_severity.info > 0)
            .map(|&s| SevCount {
                id: sev_id(s),
                label: lang.severity(s),
                count: sum.by_severity.get(s),
            })
            .collect();

        let categories = report
            .score
            .as_ref()
            .map(|s| {
                s.categories
                    .iter()
                    .map(|c| {
                        let (label, blurb) = lang.category(c.id);
                        CatView {
                            id: cat_id(c.id),
                            label,
                            blurb,
                            score: c.score,
                            tenths: c.tenths,
                            grade: c.grade.clone(),
                            tone: tone(&c.grade),
                            findings: c.findings,
                            worst: c.worst.map(sev_id),
                            worst_label: c.worst.map(|s| lang.severity(s)),
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();

        let by_fp: std::collections::HashMap<&str, &Finding> = report
            .findings
            .iter()
            .map(|f| (f.fingerprint.as_str(), f))
            .collect();
        let mut groups = Vec::with_capacity(report.groups.len());
        for g in &report.groups {
            let found: Vec<&Finding> = g
                .fingerprints
                .iter()
                .filter_map(|fp| by_fp.get(fp.as_str()).copied())
                .collect();
            let Some(first) = found.first() else {
                continue;
            };
            let locations = found
                .iter()
                .map(|f| Location {
                    fingerprint: f.fingerprint.clone(),
                    at: format!("{}:{}", f.file, f.line),
                    file: f.file.clone(),
                    line: f.line,
                    detail: detail(f, &g.title),
                    confidence: lang.confidence(f.confidence),
                    client_exposed: f.client_exposed,
                    snippet: f
                        .snippet
                        .iter()
                        .map(|l| CodeLine {
                            line: l.line,
                            text: l.text.replace('\t', "  "),
                            highlight: l.highlight,
                        })
                        .collect(),
                    evidence: f.evidence.as_deref().map(rich),
                    why: f.why.iter().map(|s| rich(s)).collect(),
                })
                .collect();
            let count_label = if g.count == 1 {
                match lang {
                    Lang::En => "1 location".to_string(),
                    Lang::Pt => "1 local".to_string(),
                }
            } else {
                format!("{} {}", lang.int(g.count), w.locations)
            };
            groups.push(GroupView {
                anchor: anchor(&g.rule_id),
                rule_id: g.rule_id.clone(),
                severity: sev_id(g.severity),
                severity_label: lang.severity(g.severity),
                category: cat_id(g.category),
                category_label: lang.category(g.category).0,
                title: g.title.clone(),
                count: g.count,
                count_label,
                autofix: found.iter().any(|f| f.autofix.is_some()),
                explain: rich(&first.explain),
                attack: rich(&first.attack),
                fix: rich(&first.fix),
                references: first.references.iter().map(|u| reference(u)).collect(),
                locations,
            });
        }

        let priorities = groups
            .iter()
            .take(3)
            .map(|g| Priority {
                anchor: g.anchor.clone(),
                rule_id: g.rule_id.clone(),
                severity: g.severity,
                severity_label: g.severity_label,
                title: g.title.clone(),
                count: g.count,
            })
            .collect();

        let (verdict, verdict_level, lines) = summary(report, lang);

        let mut technical = vec![Row {
            label: w.tool,
            value: format!("{} {}", report.tool.name, report.tool.version),
            mono: true,
        }];
        technical.push(Row {
            label: w.rules_digest,
            value: report.tool.rules.clone(),
            mono: true,
        });
        technical.push(Row {
            label: w.schema,
            value: report.schema.clone(),
            mono: true,
        });
        if let Some(d) = opts.date {
            technical.push(Row {
                label: w.date,
                value: d.iso(),
                mono: true,
            });
        }
        technical.push(Row {
            label: w.folder,
            value: report.root.clone(),
            mono: true,
        });
        if !report.project.markers.is_empty() {
            technical.push(Row {
                label: w.markers,
                value: report.project.markers.join(", "),
                mono: true,
            });
        }
        let st = &report.stats;
        technical.push(Row {
            label: w.files_scanned,
            value: lang.int(st.files_scanned),
            mono: false,
        });
        technical.push(Row {
            label: w.rules_run,
            value: lang.int(st.rules_run),
            mono: false,
        });
        for (label, n) in [
            (w.sql_files, st.sql_files),
            (w.tables, st.tables),
            (w.packages, st.packages),
        ] {
            if n > 0 {
                technical.push(Row {
                    label,
                    value: lang.int(n),
                    mono: false,
                });
            }
        }
        if let Some(a) = &report.advisories {
            let date = crate::i18n::Date::parse_iso(&a.date)
                .map(|d| lang.date(d))
                .unwrap_or_else(|| a.date.clone());
            let kind = match a.source {
                lockpick_report_schema::AdvisorySource::Downloaded => w.base_downloaded,
                _ => w.base_bundled,
            };
            technical.push(Row {
                label: w.advisory_base,
                value: format!("{date} ({kind})"),
                mono: false,
            });
        }
        technical.push(Row {
            label: w.duration,
            value: lang.duration(st.duration_ms),
            mono: false,
        });

        let attestation = match &opts.attestation {
            Some(a) => Some(attestation(a)?),
            None => None,
        };

        Ok(View {
            lang: lang.tag(),
            words: w,
            doc_title,
            project,
            date: opts.date.map(|d| lang.date(d)),
            date_iso: opts.date.map(|d| d.iso()),
            brand: brand.map(|b| BrandView {
                logo_ext: b.logo.as_ref().map(|l| l.format.ext()),
                agency: b.agency,
                client: b.client,
                accent: b.accent,
                white_label: b.white_label,
                logo: b.logo,
            }),
            empty,
            score,
            verdict,
            verdict_level,
            lines,
            severities,
            total: sum.findings,
            categories,
            priorities,
            groups,
            fixed: opts
                .fixed
                .iter()
                .map(|f| FixedView {
                    rule_id: f.rule_id.clone(),
                    title: f.title.clone(),
                    file: f.file.clone(),
                })
                .collect(),
            skipped: report
                .skipped
                .iter()
                .map(|s| SkippedView {
                    path: s.path.clone(),
                    reason: lang.skip_reason(s.reason),
                })
                .collect(),
            hidden: report.hidden.iter().map(|h| hidden_view(h, lang)).collect(),
            hidden_total: report.summary.hidden,
            notices: report.notices.iter().map(|n| n.message.clone()).collect(),
            technical,
            attestation,
            tool: format!("Lockpick {}", report.tool.version),
            method_note: w.method_note,
        })
    }
}

/// `sha256:<64 hex>` or bare 64 hex, as the attestation digest.
fn attestation(s: &str) -> Result<String, Error> {
    let s = s.trim();
    let hex = s.strip_prefix("sha256:").unwrap_or(s);
    if hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(format!("sha256:{}", hex.to_ascii_lowercase()))
    } else {
        Err(Error::Options(
            "the attestation must be a sha256 digest (64 hex digits)".into(),
        ))
    }
}

fn hidden_view(h: &lockpick_report_schema::Hidden, lang: Lang) -> HiddenView {
    use lockpick_report_schema::HiddenKind;
    let mut what: Vec<String> = Vec::new();
    match h.kind {
        HiddenKind::Ignore => what.push(match lang {
            Lang::En => "ignored path".into(),
            Lang::Pt => "caminho ignorado".into(),
        }),
        _ => what.push(h.rule_id.clone().unwrap_or_default()),
    }
    if let Some(p) = &h.path {
        what.push(p.clone());
    }
    if let Some(fp) = &h.fingerprint {
        what.push(fp.chars().take(12).collect());
    }
    let n = lang.int(h.count);
    let count = match (lang, h.worst) {
        (Lang::En, Some(w)) => format!("{n} hidden, worst {}", lang.severity(w).to_lowercase()),
        (Lang::Pt, Some(w)) if h.count == 1 => {
            format!("1 oculto, pior {}", lang.severity(w).to_lowercase())
        }
        (Lang::Pt, Some(w)) => format!("{n} ocultos, pior {}", lang.severity(w).to_lowercase()),
        (Lang::En, None) => "none hidden this time".into(),
        (Lang::Pt, None) => "nenhum oculto desta vez".into(),
    };
    let why = match (&h.reason, &h.expires, lang) {
        (Some(r), Some(e), Lang::En) => format!("{r} · until {e}"),
        (Some(r), Some(e), Lang::Pt) => format!("{r} · até {e}"),
        (Some(r), None, _) => r.clone(),
        (None, Some(e), Lang::En) => format!("until {e}"),
        (None, Some(e), Lang::Pt) => format!("até {e}"),
        (None, None, _) => String::new(),
    };
    HiddenView {
        what: what.join(" · "),
        count,
        why,
    }
}

/// The sentence about findings `lockpick.toml` hid.
fn hidden_line(r: &Report, lang: Lang) -> Option<String> {
    let h = r.summary.hidden;
    if h == 0 {
        return None;
    }
    let n = lang.int(h);
    Some(match (lang, h == 1) {
        (Lang::En, true) => "1 more problem was hidden by the project's settings (lockpick.toml); it is listed at the end.".into(),
        (Lang::En, false) => format!("{n} more problems were hidden by the project's settings (lockpick.toml); they are listed at the end."),
        (Lang::Pt, true) => "Mais 1 problema foi ocultado pela configuração do projeto (lockpick.toml); ele está listado no fim.".into(),
        (Lang::Pt, false) => format!("Mais {n} problemas foram ocultados pela configuração do projeto (lockpick.toml); eles estão listados no fim."),
    })
}

/// The verdict a non-programmer reads first, and the plain sentences after it.
fn summary(r: &Report, lang: Lang) -> (String, &'static str, Vec<String>) {
    let w = lang.words();
    if r.status == Status::Empty {
        return (w.empty_title.into(), "empty", vec![w.empty_note.into()]);
    }
    let s = &r.summary;
    let b = &s.by_severity;
    let n = |x: u64| lang.int(x);
    if s.findings == 0 && s.hidden > 0 {
        // Never "clean" when something was hidden.
        let v = match lang {
            Lang::En if s.hidden == 1 => "No problems shown, but 1 was hidden by the project's settings (lockpick.toml). Check that it is still right.".to_string(),
            Lang::Pt if s.hidden == 1 => "Nenhum problema mostrado, mas 1 foi ocultado pela configuração do projeto (lockpick.toml). Confira se ainda faz sentido.".to_string(),
            Lang::En => format!(
                "No problems shown, but {} were hidden by the project's settings (lockpick.toml). Check that each one is still right.",
                n(s.hidden)
            ),
            Lang::Pt => format!(
                "Nenhum problema mostrado, mas {} foram ocultados pela configuração do projeto (lockpick.toml). Confira se cada um ainda faz sentido.",
                n(s.hidden)
            ),
        };
        return (v, "high", hidden_line(r, lang).into_iter().collect());
    }
    if s.findings == 0 {
        let v = match lang {
            Lang::En => format!(
                "No problems found by the {} rules that ran.",
                n(r.stats.rules_run)
            ),
            Lang::Pt => format!(
                "Nenhum problema encontrado pelas {} regras que rodaram.",
                n(r.stats.rules_run)
            ),
        };
        if !r.notices.is_empty() {
            // A check that did not run: not the clean-scan note.
            return (
                v,
                "ok",
                r.notices.iter().map(|x| x.message.clone()).collect(),
            );
        }
        return (v, "ok", vec![w.clean_note.into()]);
    }
    let (verdict, level) = match (lang, b.critical > 0, b.high > 0) {
        (Lang::En, true, _) => (
            "This app has flaws that expose data, keys or money right now. Fix the critical items before you share the app with anyone.",
            "critical",
        ),
        (Lang::En, false, true) => (
            "Nothing critical, but there are serious problems an attacker can use. Fix them before the next release.",
            "high",
        ),
        (Lang::En, false, false) => (
            "No critical or serious problems. What is left are improvements worth making when you can.",
            "ok",
        ),
        (Lang::Pt, true, _) => (
            "Este app tem falhas que expõem dados, chaves ou dinheiro agora. Corrija os itens críticos antes de mostrar o app a qualquer pessoa.",
            "critical",
        ),
        (Lang::Pt, false, true) => (
            "Nada crítico, mas há problemas sérios que um invasor consegue usar. Corrija antes da próxima publicação.",
            "high",
        ),
        (Lang::Pt, false, false) => (
            "Nenhum problema crítico ou sério. O que sobrou são melhorias que valem a pena quando der.",
            "ok",
        ),
    };
    let mut lines = Vec::new();
    let distinct = s.groups;
    lines.push(match (lang, distinct == 1, s.findings == 1) {
        (Lang::En, true, true) => "We found 1 problem, in 1 place in the code.".to_string(),
        (Lang::En, true, false) => format!(
            "We found 1 problem, in {} places in the code.",
            n(s.findings)
        ),
        (Lang::En, false, _) => format!(
            "We found {} different problems, in {} places in the code.",
            n(distinct),
            n(s.findings)
        ),
        (Lang::Pt, true, true) => "Encontramos 1 problema, em 1 ponto do código.".to_string(),
        (Lang::Pt, true, false) => format!(
            "Encontramos 1 problema, em {} pontos do código.",
            n(s.findings)
        ),
        (Lang::Pt, false, _) => format!(
            "Encontramos {} problemas diferentes, em {} pontos do código.",
            n(distinct),
            n(s.findings)
        ),
    });
    if b.critical > 0 {
        lines.push(match (lang, b.critical == 1) {
            (Lang::En, true) => {
                "1 is critical: someone can exploit it today, without special skills.".into()
            }
            (Lang::En, false) => format!(
                "{} are critical: someone can exploit them today, without special skills.",
                n(b.critical)
            ),
            (Lang::Pt, true) => {
                "1 é crítico: alguém consegue explorar hoje, sem conhecimento especial.".into()
            }
            (Lang::Pt, false) => format!(
                "{} são críticos: alguém consegue explorar hoje, sem conhecimento especial.",
                n(b.critical)
            ),
        });
    }
    if s.fixable > 0 {
        lines.push(match (lang, s.fixable == 1) {
            (Lang::En, true) => "1 of those places has an automatic fix in Lockpick; the others come with step-by-step instructions.".into(),
            (Lang::En, false) => format!(
                "{} of those places have an automatic fix in Lockpick; the others come with step-by-step instructions.",
                n(s.fixable)
            ),
            (Lang::Pt, true) => "1 desses pontos tem correção automática no Lockpick; os outros vêm com o passo a passo.".into(),
            (Lang::Pt, false) => format!(
                "{} desses pontos têm correção automática no Lockpick; os outros vêm com o passo a passo.",
                n(s.fixable)
            ),
        });
    }
    lines.extend(hidden_line(r, lang));
    lines.extend(r.notices.iter().map(|x| x.message.clone()));
    (verdict.to_string(), level, lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backticks_become_code() {
        let r = rich("use `a` and `b`.");
        let parts: Vec<(bool, &str)> = r.iter().map(|s| (s.code, s.text.as_str())).collect();
        assert_eq!(
            parts,
            [
                (false, "use "),
                (true, "a"),
                (false, " and "),
                (true, "b"),
                (false, ".")
            ]
        );
        let r = rich("odd ` one");
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].text, "odd ` one");
        assert!(rich("").is_empty());
    }

    #[test]
    fn anchors_and_references() {
        assert_eq!(anchor("LP-SEC-009"), "rule-lp-sec-009");
        assert_eq!(anchor("x\"><b>"), "rule-x---b-");
        assert!(reference("https://owasp.org/x").link);
        assert_eq!(reference("https://owasp.org/x?y").label, "owasp.org");
        for bad in ["javascript:alert(1)", "http://x.example", "https://a b"] {
            assert!(!reference(bad).link, "{bad}");
        }
    }

    #[test]
    fn project_names() {
        assert_eq!(project_from_root("C:/dev/meu-app"), Some("meu-app".into()));
        assert_eq!(project_from_root("/srv/app/"), Some("app".into()));
        assert_eq!(project_from_root("."), None);
        assert_eq!(project_from_root("C:"), None);
    }

    #[test]
    fn attestation_digest() {
        let h = "AB".repeat(32);
        assert_eq!(
            attestation(&h).unwrap(),
            format!("sha256:{}", "ab".repeat(32))
        );
        assert!(attestation("sha256:xyz").is_err());
    }
}
