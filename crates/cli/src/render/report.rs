// SPDX-License-Identifier: AGPL-3.0-only
//! The scan report in the terminal (C1), drawn from the published report
//! (`lockpick.report.v1`), so the terminal, `--json` and a saved report
//! shown with `lockpick show` always tell the same story with the same
//! numbers.
//!
//! One block per problem (rule), worst first: the first place in full and
//! the others listed; `--verbose` shows every place with its proof and the
//! plain-language explanation. A score bar per category, with what moved
//! since the last scan of the same folder.

use super::*;
use crate::history::Previous;
use crate::term::{self, Links};
use lockpick_engine::model::Category;
use lockpick_report_schema as schema;

/// How to draw a report.
pub struct ReportView<'a> {
    /// Language of the words around the report's own texts.
    pub lang: Lang,
    /// The folder as typed, for the commands suggested at the end.
    pub shown_path: &'a str,
    /// Absolute folder for `file:line` links; `None` when not linking.
    pub root: Option<&'a Path>,
    pub links: &'a Links,
    /// Hide problems below this severity.
    pub min: Option<Severity>,
    pub verbose: bool,
    /// The last scan of this folder, for deltas.
    pub previous: Option<&'a Previous>,
    /// What lockpick.toml changed, shown so it never hides a rule quietly.
    pub config: Option<String>,
    /// Replaces the score block (`lockpick ci` lists only what is new).
    pub heading: Option<String>,
}

pub(crate) fn sev(s: schema::Severity) -> Severity {
    match s {
        schema::Severity::Info => Severity::Info,
        schema::Severity::Low => Severity::Low,
        schema::Severity::Medium => Severity::Medium,
        schema::Severity::High => Severity::High,
        schema::Severity::Critical => Severity::Critical,
    }
}

pub(crate) fn category(c: schema::Category) -> Category {
    match c {
        schema::Category::Data => Category::Data,
        schema::Category::Secrets => Category::Secrets,
        schema::Category::Auth => Category::Auth,
        schema::Category::Payments => Category::Payments,
        schema::Category::Dependencies => Category::Dependencies,
        schema::Category::Config => Category::Config,
        schema::Category::AiCost => Category::AiCost,
        schema::Category::Privacy => Category::Privacy,
        schema::Category::Other => Category::Other,
    }
}

fn score_style(score: u32) -> Style {
    match score {
        90.. => green(),
        75.. => role(Role::Info),
        60.. => role(Role::Medium),
        40.. => role(Role::High),
        _ => sev_style(Severity::Critical),
    }
}

/// `▲ +5`, `▼ -12`, `▲ +0.4` (tenths when the whole score did not move).
fn delta(now_tenths: u32, before_tenths: u32) -> Option<String> {
    if now_tenths == before_tenths {
        return None;
    }
    let d = i64::from(now_tenths) - i64::from(before_tenths);
    let whole = (i64::from(now_tenths) + 5) / 10 - (i64::from(before_tenths) + 5) / 10;
    let (mark, style) = if d > 0 {
        ("▲", green())
    } else {
        ("▼", sev_style(Severity::Critical))
    };
    let n = if whole != 0 {
        format!("{whole:+}")
    } else {
        format!("{:+.1}", d as f64 / 10.0)
    };
    Some(paint(style, &format!("{mark} {n}")))
}

fn bar(score: u32) -> String {
    let filled = ((score + 5) / 10).min(10) as usize;
    format!(
        "{}{}",
        shape(Glyph::BarFull).repeat(filled),
        shape(Glyph::BarEmpty).repeat(10 - filled)
    )
}

fn location(v: &ReportView, f: &schema::Finding) -> String {
    let text = paint(place(), &format!("{}:{}", f.file, f.line));
    match v.root {
        Some(root) => term::link(
            v.links,
            root,
            &f.file,
            f.line as usize,
            f.column as usize,
            &text,
        ),
        None => text,
    }
}

fn snippet(out: &mut String, f: &schema::Finding, only_highlight: bool) {
    let w = f
        .snippet
        .iter()
        .map(|s| s.line.to_string().len())
        .max()
        .unwrap_or(1);
    let pad = " ".repeat(COL);
    for s in &f.snippet {
        let num = format!("{:>w$}", s.line);
        if s.highlight {
            let _ = writeln!(
                out,
                "{pad}{} {} {}",
                paint(sev_style(sev(f.severity)), "▶"),
                paint(bold(), &num),
                paint(bold(), &format!("│ {}", s.text.trim_end()))
            );
        } else if !only_highlight {
            let _ = writeln!(
                out,
                "{pad}  {}",
                paint(dim(), &format!("{num} │ {}", s.text.trim_end()))
            );
        }
    }
}

/// What a finding adds to its rule's title (`title` is "rule: detail").
fn detail<'a>(group_title: &str, f: &'a schema::Finding) -> Option<&'a str> {
    f.title
        .strip_prefix(group_title)
        .and_then(|rest| rest.strip_prefix(": "))
        .filter(|d| !d.is_empty())
}

fn header(out: &mut String, r: &schema::Report, v: &ReportView) {
    let lang = v.lang;
    brand_line(out, lang, &t(lang, "local scan", "varredura local"));
    let st = &r.stats;
    let n = |x: u64| x as usize;
    let parts = [
        t(
            lang,
            &plural(n(st.files_scanned), "file", "files"),
            &plural(n(st.files_scanned), "arquivo", "arquivos"),
        ),
        t(
            lang,
            &format!(
                "{} ({})",
                plural(n(st.sql_files), "SQL file", "SQL files"),
                plural(n(st.tables), "table", "tables")
            ),
            &format!(
                "{} ({})",
                plural(n(st.sql_files), "arquivo SQL", "arquivos SQL"),
                plural(n(st.tables), "tabela", "tabelas")
            ),
        ),
        t(
            lang,
            &plural(n(st.packages), "package", "packages"),
            &plural(n(st.packages), "pacote", "pacotes"),
        ),
        t(
            lang,
            &plural(n(st.rules_run), "rule", "rules"),
            &plural(n(st.rules_run), "regra", "regras"),
        ),
        format!("{} ms", st.duration_ms),
    ];
    let _ = writeln!(
        out,
        "  {}{}",
        paint(dim(), &format!("{:<10}", t(lang, "Checked", "Conferi"))),
        paint(dim(), &parts.join(" · "))
    );
    if let Some(a) = &r.advisories {
        let line = match a.source {
            schema::AdvisorySource::Downloaded => t(
                lang,
                &format!("OSV advisories of {} · full base", a.date),
                &format!("alertas OSV de {} · base completa", a.date),
            ),
            _ => t(
                lang,
                &format!(
                    "OSV advisories of {} · built in (most used packages; all: lockpick db update)",
                    a.date
                ),
                &format!(
                    "alertas OSV de {} · embutida (pacotes mais usados; todos: lockpick db update)",
                    a.date
                ),
            ),
        };
        let _ = writeln!(
            out,
            "  {}{}",
            paint(dim(), &format!("{:<10}", "Base")),
            paint(dim(), &line)
        );
    }
    if let Some(c) = &v.config {
        let _ = writeln!(
            out,
            "  {}{}",
            paint(dim(), &format!("{:<10}", t(lang, "Config", "Config"))),
            paint(brass(), c)
        );
    }
    if !r.skipped.is_empty() {
        let mut names: Vec<String> = r
            .skipped
            .iter()
            .take(3)
            .map(|s| format!("{} ({})", s.path, skip_reason(s.reason, lang)))
            .collect();
        if r.skipped.len() > 3 {
            names.push(t(
                lang,
                &format!("+{} more", r.skipped.len() - 3),
                &format!("+{} outros", r.skipped.len() - 3),
            ));
        }
        let _ = writeln!(
            out,
            "  {}{}",
            paint(dim(), &format!("{:<10}", t(lang, "Skipped", "Pulei"))),
            paint(brass(), &names.join(" · "))
        );
    }
}

fn skip_reason(r: schema::SkipReason, lang: Lang) -> String {
    use schema::SkipReason as R;
    match r {
        R::TooLarge => t(lang, "too large", "grande demais"),
        R::NotUtf8Name => t(lang, "name is not text", "nome não é texto"),
        R::Unreadable => t(lang, "unreadable", "sem leitura"),
        R::PathTooLong => t(lang, "path too long", "caminho longo demais"),
        R::WalkError | R::Other => t(lang, "could not open", "não abriu"),
    }
}

fn scorecard(out: &mut String, r: &schema::Report, score: &schema::Score, v: &ReportView) {
    let lang = v.lang;
    let s = &r.summary;
    let headline = if s.findings == 0 {
        t(
            lang,
            &format!("no way in found by {} rules", r.stats.rules_run),
            &format!(
                "nenhuma brecha encontrada pelas {} regras",
                r.stats.rules_run
            ),
        )
    } else {
        let places = t(
            lang,
            &plural(s.findings as usize, "place", "places"),
            &plural(s.findings as usize, "lugar", "lugares"),
        );
        t(
            lang,
            &format!(
                "{} in {places}",
                plural(s.groups as usize, "problem", "problems")
            ),
            &format!(
                "{} em {places}",
                plural(s.groups as usize, "problema", "problemas")
            ),
        )
    };
    let overall_delta = v
        .previous
        .and_then(|p| delta(score.overall * 10, p.overall * 10))
        .map(|d| {
            format!(
                "  {d} {}",
                paint(
                    dim(),
                    &t(lang, "since the last scan", "desde a última varredura")
                )
            )
        })
        .unwrap_or_default();
    // The grade is spelled out next to its colored badge, with what an
    // exception hides right after it.
    let note = r
        .grade_note(lang == Lang::Pt)
        .map(|x| format!(" {x}"))
        .unwrap_or_default();
    let _ = writeln!(
        out,
        "
  {}  {}{}",
        grade_badge(&score.grade),
        paint(
            bold(),
            &t(
                lang,
                &format!("GRADE {}{note} · {} of 100", score.grade, score.overall),
                &format!("NOTA {}{note} · {} de 100", score.grade, score.overall),
            )
        ),
        overall_delta
    );
    let _ = writeln!(out, "       {}", paint(Style::new(), &headline));
    let _ = writeln!(out);
    // One card per category, worst first.
    let mut cats: Vec<&schema::CategoryScore> = score.categories.iter().collect();
    cats.sort_by_key(|c| c.tenths);
    for c in cats {
        let _ = writeln!(out, "{}", card(r, c, v));
    }
}

/// `  Dados            ██░░░░░░░░  20  ▼ 6   ■ crítica  Tabela do Supabase sem RLS`:
/// the bar, the score, what moved, and the worst problem of the category
/// as a word (never only a color), cut to the width.
fn card(r: &schema::Report, c: &schema::CategoryScore, v: &ReportView) -> String {
    let lang = v.lang;
    let cat = category(c.id);
    // The column of what moved exists only when there is a scan to compare.
    let moved = match v.previous {
        Some(p) => {
            let d = p
                .tenths_of(cat)
                .and_then(|before| delta(c.tenths, before))
                .unwrap_or_default();
            format!(
                "{d}{}  ",
                " ".repeat(6usize.saturating_sub(visible_len(&d)))
            )
        }
        None => String::new(),
    };
    let head = format!(
        "  {} {}  {}  {moved}",
        paint(Style::new(), &format!("{:<16}", cat.label().get(lang))),
        paint(score_style(c.score), &bar(c.score)),
        paint(score_style(c.score), &format!("{:>3}", c.score)),
    );
    let worst = r
        .groups
        .iter()
        .filter(|g| g.category == c.id)
        .max_by_key(|g| sev(g.severity));
    let tail = match (c.worst.map(sev), worst) {
        (Some(s), Some(g)) => {
            let word = format!("{} {}", glyph(s), s.label().get(lang).to_lowercase());
            let room = width().saturating_sub(visible_len(&head) + 11);
            format!(
                "{}{}",
                paint(sev_style(s), &format!("{word:<11}")),
                paint(dim(), &cut(&g.title, room))
            )
        }
        _ => paint(green(), &t(lang, "✓ nothing found", "✓ nada encontrado")),
    };
    format!("{head}{tail}").trim_end().to_string()
}

/// `text` in at most `max` characters, ending in "…" when cut.
fn cut(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    if max == 0 {
        return String::new();
    }
    let mut s: String = text.chars().take(max - 1).collect();
    s.truncate(s.trim_end().len());
    s.push('…');
    s
}

fn group_block(out: &mut String, r: &schema::Report, g: &schema::Group, v: &ReportView) {
    let lang = v.lang;
    let findings: Vec<&schema::Finding> = g
        .fingerprints
        .iter()
        .filter_map(|fp| r.findings.iter().find(|f| &f.fingerprint == fp))
        .collect();
    let Some(first) = findings.first() else {
        return;
    };
    let s = sev(g.severity);
    let label = paint(
        sev_style(s).bold(),
        &format!("{:<12}", format!("{} {}", glyph(s), s.label().get(lang))),
    );
    let pad = " ".repeat(COL);
    let important = s >= Severity::High;
    let compact = !important && !v.verbose;
    let count = if findings.len() > 1 {
        paint(dim(), &format!("  ×{}", findings.len()))
    } else {
        String::new()
    };
    // The default report names the problem; --verbose adds what is
    // specific to a single place ("Table public.orders ...").
    let headline = if v.verbose && findings.len() == 1 {
        first.title.as_str()
    } else {
        g.title.as_str()
    };
    if !compact {
        let head = wrap(headline, COL, bold());
        let mut lines = head.lines();
        let _ = writeln!(
            out,
            "  {label}{}{count}",
            lines.next().unwrap_or("").trim_start()
        );
        for l in lines {
            let _ = writeln!(out, "{l}");
        }
    }

    if v.verbose {
        let _ = writeln!(out, "{pad}{}", paint(dim(), &g.rule_id));
        for f in &findings {
            let place = location(v, f);
            match detail(&g.title, f).filter(|_| findings.len() > 1) {
                Some(d) => {
                    let _ = writeln!(out, "{pad}{place}");
                    out.push_str(&wrap(d, COL, dim()));
                }
                None => {
                    let _ = writeln!(out, "{pad}{place}");
                }
            }
            if f.client_exposed {
                exposed(out, lang);
            }
            snippet(out, f, false);
            if let Some(e) = &f.evidence {
                labelled(out, &t(lang, "proof", "prova"), dim(), e, Style::new());
            }
            // "Why is this a finding?": what the scan saw at this place.
            for (i, line) in f.why.iter().enumerate() {
                let label = if i == 0 {
                    t(lang, "seen", "visto")
                } else {
                    String::new()
                };
                labelled(out, &label, dim(), line, Style::new());
            }
            let sure = match f.confidence {
                schema::Confidence::High => None,
                schema::Confidence::Medium => Some(t(lang, "medium confidence", "confiança média")),
                schema::Confidence::Low => Some(t(lang, "low confidence", "confiança baixa")),
            };
            if let Some(s) = sure {
                labelled(out, "", dim(), &format!("({s})"), dim());
            }
        }
        if !first.explain.is_empty() {
            labelled(
                out,
                &t(lang, "why", "porquê"),
                dim(),
                &first.explain,
                Style::new(),
            );
        }
        if !first.attack.is_empty() {
            labelled(
                out,
                &t(lang, "attack", "ataque"),
                dim(),
                &first.attack,
                Style::new(),
            );
        }
        if !first.fix.is_empty() {
            labelled(
                out,
                &t(lang, "fix", "como"),
                green(),
                &first.fix,
                Style::new(),
            );
        }
        for link in &first.references {
            labelled(out, &t(lang, "more", "mais"), dim(), link, dim());
        }
        return;
    }

    // Places: as many as fit on the line, then "+N more".
    let tag = if findings.iter().any(|f| f.client_exposed) {
        format!(
            "  {}",
            paint(
                sev_style(Severity::Critical),
                &t(
                    lang,
                    "! in every visitor's browser",
                    "! no navegador de todo visitante"
                )
            )
        )
    } else {
        String::new()
    };
    let mut line = if compact {
        // Medium and low: one line, "title · places  id".
        format!("  {label}{}{count}", paint(bold(), headline))
    } else {
        format!("{pad}{}", paint(dim(), &g.rule_id))
    };
    let budget =
        width().saturating_sub(visible_len(&tag) + if compact { g.rule_id.len() + 2 } else { 0 });
    let mut shown = 0;
    for f in &findings {
        let place = location(v, f);
        let more = findings.len() - shown - 1;
        let reserve = if more > 0 { 14 } else { 0 };
        if shown > 0 && visible_len(&line) + 3 + visible_len(&place) + reserve > budget {
            break;
        }
        line.push_str(&paint(dim(), " · "));
        line.push_str(&place);
        shown += 1;
    }
    if shown < findings.len() {
        line.push_str(&paint(
            dim(),
            &t(
                lang,
                &format!(" · +{} more", findings.len() - shown),
                &format!(" · +{}", plural(findings.len() - shown, "outro", "outros")),
            ),
        ));
    }
    if compact {
        let _ = writeln!(out, "{line}{tag}  {}", paint(dim(), &g.rule_id));
        return;
    }
    let _ = writeln!(out, "{line}{tag}");
    snippet(out, first, true);
    if s == Severity::Critical && !first.fix.is_empty() {
        let room = width() - COL - 7;
        let _ = writeln!(
            out,
            "{pad}{}{}",
            paint(green(), &format!("{:<7}", t(lang, "fix", "como"))),
            paint(Style::new(), &first_sentence(&first.fix, room))
        );
    }
}

/// The first sentence of `text`, cut at a word with "…" if longer than
/// `max` characters: the one-line hint of the default report.
fn first_sentence(text: &str, max: usize) -> String {
    let text = text.trim();
    let end = text
        .char_indices()
        .find(|(i, c)| *c == '.' && text[i + 1..].starts_with(' '))
        .map(|(i, _)| i + 1)
        .unwrap_or(text.len());
    let sentence = text[..end].split_whitespace().collect::<Vec<_>>().join(" ");
    if sentence.chars().count() <= max {
        return sentence;
    }
    let mut out = String::new();
    for word in sentence.split(' ') {
        if out.chars().count() + word.chars().count() + 2 > max {
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    out.push('…');
    out
}

fn exposed(out: &mut String, lang: Lang) {
    let _ = writeln!(
        out,
        "{}{}",
        " ".repeat(COL),
        paint(
            sev_style(Severity::Critical),
            &t(
                lang,
                "! visible to anyone: this ships to every visitor's browser",
                "! visível para qualquer um: isto vai para o navegador de todo visitante"
            )
        )
    );
}

fn footer(out: &mut String, r: &schema::Report, v: &ReportView, hidden: usize) {
    let lang = v.lang;
    let blank = " ".repeat(10);
    let by = &r.summary.by_severity;
    let parts: Vec<String> = Severity::ALL_DESC
        .iter()
        .map(|s| (*s, by.get(schema_sev(*s))))
        .filter(|(_, n)| *n > 0)
        .map(|(s, n)| {
            paint(
                sev_style(s),
                &format!("{} {n} {}", glyph(s), severity_count_word(s, n, lang)),
            )
        })
        .collect();
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "  {}{}{}",
        paint(dim(), &format!("{:<10}", t(lang, "Found", "Achados"))),
        parts.join(&paint(dim(), " · ")),
        if v.verbose {
            String::new()
        } else {
            paint(
                dim(),
                &t(lang, "   all details: --verbose", "   detalhes: --verbose"),
            )
        }
    );
    if hidden > 0 {
        let _ = writeln!(
            out,
            "  {blank}{}",
            paint(
                dim(),
                &t(
                    lang,
                    &format!(
                        "{} hidden by --min-severity",
                        plural(hidden, "problem", "problems")
                    ),
                    &format!(
                        "{} por --min-severity",
                        plural(hidden, "problema oculto", "problemas ocultos")
                    )
                )
            )
        );
    }
    if r.summary.hidden > 0 {
        let _ = write!(out, "  {blank}");
        hidden_by_config(out, r, lang);
    }
    let _ = writeln!(out, "  {blank}{}", paint(dim(), &disclaimer(lang)));
}

/// What `lockpick.toml` hid: never silent, so a quiet report cannot pass
/// for a clean one.
fn hidden_by_config(out: &mut String, r: &schema::Report, lang: Lang) {
    let n = r.summary.hidden as usize;
    let worst = r.hidden.iter().filter_map(|h| h.worst).max();
    let style = match worst {
        Some(schema::Severity::Critical) => sev_style(Severity::Critical),
        Some(schema::Severity::High) => sev_style(Severity::High),
        _ => sev_style(Severity::Medium),
    };
    let worst_word = worst
        .map(|w| sev(w).label().get(lang).to_lowercase())
        .unwrap_or_default();
    let text = match lang {
        Lang::En => format!(
            "! {} hidden by lockpick.toml (worst: {worst_word}): see the exceptions at the top",
            plural(n, "problem", "problems")
        ),
        Lang::Pt => format!(
            "! {} pelo lockpick.toml (pior: {worst_word}): veja as exceções no topo",
            plural(n, "problema oculto", "problemas ocultos")
        ),
    };
    let _ = writeln!(out, "{}", paint(style, &text));
}

/// "critical" / "crítica", "críticas": the severity word agreeing with a count.
fn severity_count_word(s: Severity, n: u64, lang: Lang) -> String {
    let word = s.label().get(lang).to_lowercase();
    if lang == Lang::Pt && n != 1 {
        format!("{word}s")
    } else {
        word
    }
}

pub(crate) fn schema_sev(s: Severity) -> schema::Severity {
    match s {
        Severity::Info => schema::Severity::Info,
        Severity::Low => schema::Severity::Low,
        Severity::Medium => schema::Severity::Medium,
        Severity::High => schema::Severity::High,
        Severity::Critical => schema::Severity::Critical,
    }
}

/// The contextual "Next" line.
fn next_step(out: &mut String, r: &schema::Report, v: &ReportView) {
    let lang = v.lang;
    let path = v.shown_path;
    let fixable = r.summary.fixable as usize;
    if fixable > 0 {
        next(
            out,
            lang,
            &format!(
                "lockpick fix {path} --dry-run   {}",
                t(
                    lang,
                    &format!(
                        "# fixes {} and re-checks",
                        plural(fixable, "place", "places")
                    ),
                    &format!(
                        "# corrige {} e reconfere",
                        plural(fixable, "lugar", "lugares")
                    )
                )
            ),
        );
    } else if let Some(g) = r.groups.first() {
        next(
            out,
            lang,
            &format!(
                "lockpick explain {}   {}",
                g.rule_id,
                t(
                    lang,
                    "# what it means and how to fix it",
                    "# o que é e como corrigir"
                )
            ),
        );
    } else {
        next(
            out,
            lang,
            &format!(
                "lockpick scan {path} --sarif -o lockpick.sarif   {}",
                t(lang, "# run it in CI", "# rode na CI")
            ),
        );
    }
}

/// The whole report. `r` is the published report of the scan.
pub fn report(r: &schema::Report, v: &ReportView) -> String {
    let lang = v.lang;
    let mut out = String::new();
    header(&mut out, r, v);
    let Some(score) = &r.score else {
        // C13 with --allow-empty: say so, and no grade.
        let _ = writeln!(
            out,
            "\n  {}",
            paint(
                bold(),
                &t(
                    lang,
                    "Nothing to scan here: no app files, so no score.",
                    "Nada para varrer aqui: sem arquivos de app, então sem nota."
                )
            )
        );
        let _ = writeln!(out);
        return out;
    };
    match &v.heading {
        Some(h) => {
            let _ = writeln!(
                out,
                "
  {}",
                paint(bold(), h)
            );
        }
        None => scorecard(&mut out, r, score, v),
    }
    let mut hidden = 0;
    let mut previous_compact = false;
    for g in &r.groups {
        if v.min.is_some_and(|m| sev(g.severity) < m) {
            hidden += 1;
            continue;
        }
        // A blank line between blocks; one-line (medium, low) problems
        // follow each other without one.
        let compact = !v.verbose && sev(g.severity) < Severity::High;
        if !(compact && previous_compact) {
            let _ = writeln!(out);
        }
        previous_compact = compact;
        group_block(&mut out, r, g, v);
    }
    if !r.notices.is_empty() {
        let _ = writeln!(out);
        for n in &r.notices {
            let _ = writeln!(out, "  {}", paint(brass(), &format!("! {}", n.message)));
        }
    }
    if r.findings.is_empty() {
        let _ = writeln!(out);
        if r.summary.hidden > 0 {
            let _ = write!(out, "  ");
            hidden_by_config(&mut out, r, lang);
        }
        let _ = writeln!(out, "  {}", paint(dim(), &disclaimer(lang)));
    } else {
        footer(&mut out, r, v, hidden);
    }
    next_step(&mut out, r, v);
    let _ = writeln!(out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deltas_show_whole_points_then_tenths() {
        let plain = |s: Option<String>| {
            s.map(|s| {
                String::from_utf8(anstream::adapter::strip_bytes(s.as_bytes()).into_vec()).unwrap()
            })
        };
        assert_eq!(plain(delta(580, 120)).as_deref(), Some("▲ +46"));
        assert_eq!(plain(delta(120, 580)).as_deref(), Some("▼ -46"));
        assert_eq!(plain(delta(124, 120)).as_deref(), Some("▲ +0.4"));
        assert_eq!(delta(120, 120), None);
    }

    #[test]
    fn titles_are_cut_with_an_ellipsis() {
        assert_eq!(cut("Tabela sem RLS", 40), "Tabela sem RLS");
        assert_eq!(cut("Tabela sem RLS", 8), "Tabela…");
        assert_eq!(cut("Tabela", 0), "");
    }

    #[test]
    fn bars_have_ten_cells() {
        for s in [0, 4, 5, 50, 96, 100] {
            assert_eq!(bar(s).chars().count(), 10, "{s}");
        }
        assert_eq!(bar(100), "██████████");
        assert_eq!(bar(0), "░░░░░░░░░░");
    }
}
