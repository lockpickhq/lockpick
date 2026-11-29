// SPDX-License-Identifier: AGPL-3.0-only
//! Terminal report, following the Lockpick brand: the Keyway mark written
//! as ▚ in bold, brass for the next command, severity always as
//! glyph + word + color (◆ critical, ● high, ▬ medium, ■ low, ✓ fixed), so
//! meaning never depends on color (NO_COLOR keeps glyphs and words).

use anstyle::{Ansi256Color, AnsiColor, Color, Style};
use lockpick_engine::fix::{FixPlan, Verification};
use lockpick_engine::{CompiledRule, Finding, Lang, Report, RuleSet, Severity};
use std::borrow::Cow;
use std::collections::{BTreeMap, HashSet};
use std::fmt::Write;
use std::path::Path;

const WIDTH: usize = 96;
/// Column where finding details start (after "  ◆ CRITICAL  ").
const COL: usize = 14;

fn c256(n: u8) -> Style {
    Style::new().fg_color(Some(Color::Ansi256(Ansi256Color(n))))
}
fn brass() -> Style {
    c256(179)
}
fn green() -> Style {
    Style::new().fg_color(Some(Color::Ansi(AnsiColor::Green)))
}
fn bold() -> Style {
    Style::new().bold()
}
fn dim() -> Style {
    Style::new().dimmed()
}

/// Neutralises terminal control characters in text that comes from the
/// scanned project (file names, code, diffs, messages): a file could
/// otherwise rewrite the screen, set the clipboard (OSC 52) or fake links
/// (OSC 8). C0 controls except tab and newline, DEL, C1 controls and the
/// bidirectional overrides (Trojan Source) become U+FFFD.
pub fn clean(text: &str) -> Cow<'_, str> {
    let bad = |c: char| {
        (c.is_control() && c != '\t' && c != '\n')
            || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    };
    if text.chars().any(bad) {
        Cow::Owned(
            text.chars()
                .map(|c| if bad(c) { '\u{fffd}' } else { c })
                .collect(),
        )
    } else {
        Cow::Borrowed(text)
    }
}

/// Styles `text`. Every piece of project text reaches the terminal through
/// here, so this is also where it is cleaned of escape sequences.
fn paint(s: Style, text: &str) -> String {
    format!("{s}{}{s:#}", clean(text))
}

fn sev_style(s: Severity) -> Style {
    match s {
        Severity::Critical => Style::new().fg_color(Some(Color::Ansi(AnsiColor::BrightRed))),
        Severity::High => c256(208),
        Severity::Medium => c256(111),
        Severity::Low | Severity::Info => c256(248),
    }
}

fn glyph(s: Severity) -> &'static str {
    match s {
        Severity::Critical => "◆",
        Severity::High => "●",
        Severity::Medium => "▬",
        Severity::Low | Severity::Info => "■",
    }
}

fn t(lang: Lang, en: &str, pt: &str) -> String {
    match lang {
        Lang::En => en.to_string(),
        Lang::Pt => pt.to_string(),
    }
}

/// Length as shown on screen (ANSI escape codes take no space).
fn visible_len(s: &str) -> usize {
    let mut n = 0;
    let mut in_esc = false;
    for c in s.chars() {
        match (in_esc, c) {
            (false, '\u{1b}') => in_esc = true,
            (true, 'm') => in_esc = false,
            (true, _) => {}
            (false, _) => n += 1,
        }
    }
    n
}

/// Word-wraps `text`, indenting every line to column `indent`.
fn wrap(text: &str, indent: usize, style: Style) -> String {
    let pad = " ".repeat(indent);
    let mut out = String::new();
    for para in text.trim().split('\n') {
        let mut line = String::new();
        for word in para.split_whitespace() {
            if !line.is_empty() && indent + visible_len(&line) + 1 + visible_len(word) > WIDTH {
                let _ = writeln!(out, "{pad}{}", paint(style, &line));
                line.clear();
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        let _ = writeln!(out, "{pad}{}", paint(style, &line));
    }
    out
}

/// "label  text" at the details column, text wrapped under itself.
fn labelled(out: &mut String, label: &str, label_style: Style, text: &str, style: Style) {
    let body = wrap(text, COL + 7, style);
    let mut lines = body.lines();
    if let Some(first) = lines.next() {
        let _ = writeln!(
            out,
            "{}{}{}",
            " ".repeat(COL),
            paint(label_style, &format!("{label:<7}")),
            first.trim_start()
        );
    }
    for l in lines {
        let _ = writeln!(out, "{l}");
    }
}

fn brand_line(out: &mut String, lang: Lang, what: &str) {
    let _ = writeln!(
        out,
        "\n  {} {}",
        paint(bold(), "▚ lockpick"),
        paint(
            dim(),
            &format!(
                "{} · {what} · {}",
                lockpick_engine::VERSION,
                t(
                    lang,
                    "nothing leaves this machine",
                    "nada sai desta máquina"
                )
            )
        )
    );
}

fn check(out: &mut String, label: &str, detail: &str) {
    let _ = writeln!(
        out,
        "  {} {:<32}{}",
        paint(green(), "✓"),
        label,
        paint(dim(), detail)
    );
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

fn grade_badge(letter: &str) -> String {
    let s = match letter {
        "A+" | "A" => green(),
        "B" => c256(111),
        "C" => brass(),
        "D" => c256(208),
        _ => sev_style(Severity::Critical),
    };
    paint(s.bold().invert(), &format!(" {letter} "))
}

pub fn disclaimer(lang: Lang) -> String {
    t(
        lang,
        "Lockpick is an automated check of common holes. It does not prove that an app is secure.",
        "O Lockpick é uma checagem automática de falhas comuns. Ele não prova que um app é seguro.",
    )
}

fn next(out: &mut String, lang: Lang, cmd: &str) {
    let _ = writeln!(
        out,
        "  {}{}",
        paint(dim(), &format!("{:<10}", t(lang, "Next", "Próximo"))),
        paint(brass(), cmd)
    );
}

/// Short headline: the finding's own message, else the rule title.
fn headline(f: &Finding, rule: Option<&CompiledRule>, lang: Lang) -> String {
    match (&f.message, rule) {
        (Some(m), _) => m.get(lang).to_string(),
        (None, Some(r)) => r.rule.title.get(lang).to_string(),
        (None, None) => f.rule_id.clone(),
    }
}

fn snippet(out: &mut String, f: &Finding) {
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
                paint(sev_style(f.severity), "▶"),
                paint(bold(), &num),
                paint(bold(), &format!("│ {}", s.text))
            );
        } else {
            let _ = writeln!(
                out,
                "{pad}  {}",
                paint(dim(), &format!("{num} │ {}", s.text))
            );
        }
    }
}

pub fn report(
    report: &Report,
    rules: &RuleSet,
    lang: Lang,
    path: &Path,
    min: Option<Severity>,
    verbose: bool,
) -> String {
    let mut out = String::new();
    let st = &report.stats;
    brand_line(&mut out, lang, &t(lang, "local scan", "varredura local"));
    let _ = writeln!(out);
    check(
        &mut out,
        &t(lang, "Read your files", "Li seus arquivos"),
        &t(
            lang,
            &plural(report.files_scanned, "file", "files"),
            &plural(report.files_scanned, "arquivo", "arquivos"),
        ),
    );
    check(
        &mut out,
        &t(lang, "Checked your database", "Conferi seu banco de dados"),
        &t(
            lang,
            &format!(
                "{} · {}",
                plural(st.sql_files, "SQL file", "SQL files"),
                plural(st.tables, "table", "tables")
            ),
            &format!(
                "{} · {}",
                plural(st.sql_files, "arquivo SQL", "arquivos SQL"),
                plural(st.tables, "tabela", "tabelas")
            ),
        ),
    );
    check(
        &mut out,
        &t(
            lang,
            "Looked for keys and secrets",
            "Procurei chaves e segredos",
        ),
        &t(
            lang,
            &plural(st.secret_rules, "rule", "rules"),
            &plural(st.secret_rules, "regra", "regras"),
        ),
    );
    check(
        &mut out,
        &t(lang, "Checked dependencies", "Conferi as dependências"),
        &t(
            lang,
            &plural(st.packages, "package", "packages"),
            &plural(st.packages, "pacote", "pacotes"),
        ),
    );
    check(
        &mut out,
        &t(
            lang,
            "Checked code and config",
            "Conferi código e configuração",
        ),
        &format!(
            "{} · {} ms",
            t(
                lang,
                &plural(st.code_rules, "rule", "rules"),
                &plural(st.code_rules, "regra", "regras")
            ),
            report.duration_ms
        ),
    );

    let (score, letter) = report.score();
    let problems = report.problems().len();
    let _ = writeln!(out);
    if report.findings.is_empty() {
        let _ = writeln!(
            out,
            "  {}  {}",
            grade_badge(letter),
            paint(
                bold(),
                &t(
                    lang,
                    &format!(
                        "{score}/100 · no way in found by {} rules",
                        report.rules_run
                    ),
                    &format!(
                        "{score}/100 · nenhuma brecha encontrada pelas {} regras",
                        report.rules_run
                    )
                )
            )
        );
        let _ = writeln!(out, "\n  {}", paint(dim(), &disclaimer(lang)));
        next(
            &mut out,
            lang,
            &format!(
                "lockpick scan {} --sarif -o lockpick.sarif   {}",
                path.display(),
                t(lang, "# run it in CI", "# rode na CI")
            ),
        );
        let _ = writeln!(out);
        return out;
    }
    let _ = writeln!(
        out,
        "  {}  {}",
        grade_badge(letter),
        paint(
            bold(),
            &t(
                lang,
                &format!(
                    "{score}/100 · we found {} into your app",
                    plural(problems, "way", "ways")
                ),
                &format!(
                    "{score}/100 · encontramos {} no seu app",
                    plural(problems, "brecha", "brechas")
                )
            )
        )
    );

    let mut fix_shown = HashSet::new();
    let mut hidden = 0;
    for f in &report.findings {
        if min.is_some_and(|m| f.severity < m) {
            hidden += 1;
            continue;
        }
        let rule = rules.get(&f.rule_id);
        let label = format!("{} {}", glyph(f.severity), f.severity.label().get(lang));
        let _ = writeln!(out);
        let head = wrap(&headline(f, rule, lang), COL, bold());
        let mut lines = head.lines();
        let _ = writeln!(
            out,
            "  {}{}",
            paint(sev_style(f.severity).bold(), &format!("{label:<12}")),
            lines.next().unwrap_or("").trim_start()
        );
        for l in lines {
            let _ = writeln!(out, "{l}");
        }
        let title = rule
            .map(|r| r.rule.title.get(lang).to_string())
            .unwrap_or_default();
        let sub = if f.message.is_some() {
            format!("{} · {title}", f.rule_id)
        } else {
            f.rule_id.clone()
        };
        let _ = writeln!(out, "{}{}", " ".repeat(COL), paint(dim(), &sub));
        let _ = writeln!(
            out,
            "{}{}",
            " ".repeat(COL),
            paint(c256(110), &format!("{}:{}", f.file, f.line))
        );
        if f.client_exposed {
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
        snippet(&mut out, f);
        if let Some(e) = &f.evidence {
            labelled(
                &mut out,
                &t(lang, "proof", "prova"),
                dim(),
                e.get(lang),
                Style::new(),
            );
        }
        if let Some(r) = rule {
            if verbose {
                labelled(
                    &mut out,
                    &t(lang, "why", "porquê"),
                    dim(),
                    r.rule.explain.get(lang),
                    Style::new(),
                );
            }
            if fix_shown.insert(f.rule_id.clone()) || verbose {
                labelled(
                    &mut out,
                    &t(lang, "fix", "como"),
                    green(),
                    r.rule.fix.get(lang),
                    Style::new(),
                );
            }
        }
    }

    let _ = writeln!(out);
    let parts: Vec<String> = Severity::ALL_DESC
        .iter()
        .filter(|s| report.count(**s) > 0)
        .map(|s| {
            paint(
                sev_style(*s),
                &format!(
                    "{} {} {}",
                    glyph(*s),
                    report.count(*s),
                    s.label().get(lang).to_lowercase()
                ),
            )
        })
        .collect();
    let blank = " ".repeat(10);
    let _ = writeln!(
        out,
        "  {}{}",
        paint(dim(), &format!("{:<10}", t(lang, "Found", "Achados"))),
        parts.join(&paint(dim(), " · "))
    );
    if hidden > 0 {
        let _ = writeln!(
            out,
            "  {blank}{}",
            paint(
                dim(),
                &t(
                    lang,
                    &format!("{hidden} hidden by --min-severity"),
                    &format!("{hidden} ocultos por --min-severity")
                )
            )
        );
    }
    if !verbose {
        let _ = writeln!(
            out,
            "  {blank}{}",
            paint(
                dim(),
                &t(
                    lang,
                    "Plain-language explanations: --verbose or lockpick explain <ID>",
                    "Explicações em linguagem simples: --verbose ou lockpick explain <ID>"
                )
            )
        );
    }
    let _ = writeln!(out, "  {blank}{}", paint(dim(), &disclaimer(lang)));
    let fixable = report
        .findings
        .iter()
        .filter(|f| {
            rules
                .get(&f.rule_id)
                .is_some_and(|r| r.rule.autofix.is_some())
        })
        .count();
    if fixable > 0 {
        next(
            &mut out,
            lang,
            &format!(
                "lockpick fix {} --dry-run   {}",
                path.display(),
                t(
                    lang,
                    &format!("# patches {fixable} findings and re-checks them"),
                    &format!("# corrige {fixable} achados e reconfere")
                )
            ),
        );
    } else if let Some(f) = report.findings.first() {
        next(&mut out, lang, &format!("lockpick explain {}", f.rule_id));
    }
    let _ = writeln!(out);
    out
}

fn diff_lines(out: &mut String, lines: &[&str]) {
    for line in lines {
        let s = if line.starts_with("@@") {
            dim()
        } else if line.starts_with('+') {
            green()
        } else if line.starts_with('-') {
            sev_style(Severity::Critical)
        } else {
            Style::new()
        };
        // Never print a usable key, even inside a diff.
        let shown = match line.char_indices().nth(1) {
            Some((i, _)) if !line.starts_with("@@") => {
                format!(
                    "{}{}",
                    &line[..i],
                    lockpick_engine::secrets::mask_all(&line[i..])
                )
            }
            _ => line.to_string(),
        };
        let _ = writeln!(out, "    {}", paint(s, &shown));
    }
}

fn notes(out: &mut String, plan: &FixPlan, lang: Lang) {
    if plan.notes.is_empty() {
        return;
    }
    let _ = writeln!(
        out,
        "\n  {}",
        paint(bold(), &t(lang, "Still on you", "Ainda depende de você"))
    );
    let mut seen = HashSet::new();
    for n in &plan.notes {
        let text = n.text.get(lang);
        if seen.insert(text.to_string()) {
            let body = wrap(text, 4, Style::new());
            let mut lines = body.lines();
            let _ = writeln!(
                out,
                "  {} {}",
                paint(brass(), "•"),
                lines.next().unwrap_or("").trim_start()
            );
            for l in lines {
                let _ = writeln!(out, "{l}");
            }
        }
    }
}

pub fn fix_plan(
    plan: &FixPlan,
    verification: Option<&Verification>,
    before: &Report,
    rules: &RuleSet,
    lang: Lang,
    dry_run: bool,
    path: &Path,
) -> String {
    let mut out = String::new();
    let mode = if dry_run {
        t(
            lang,
            "fix · dry run, nothing is written",
            "correção · simulação, nada é gravado",
        )
    } else {
        t(lang, "fix", "correção")
    };
    brand_line(&mut out, lang, &mode);
    if plan.is_empty() {
        let fixable: Vec<&str> = rules
            .rules
            .iter()
            .filter(|r| r.rule.autofix.is_some())
            .map(|r| r.rule.id.as_str())
            .collect();
        let _ = writeln!(
            out,
            "\n  {}",
            t(
                lang,
                "Nothing to fix automatically here.",
                "Nada para corrigir automaticamente aqui."
            )
        );
        let _ = writeln!(
            out,
            "  {}",
            paint(
                dim(),
                &t(
                    lang,
                    &format!("Automatic fixes exist for: {}", fixable.join(", ")),
                    &format!("Há correção automática para: {}", fixable.join(", "))
                )
            )
        );
        notes(&mut out, plan, lang);
        let _ = writeln!(out);
        return out;
    }
    for p in &plan.patches {
        let rules_list: Vec<&str> = p.rules.iter().map(|s| s.as_str()).collect();
        let what = if p.before.is_none() {
            t(lang, "new file", "arquivo novo")
        } else {
            t(lang, "changed", "alterado")
        };
        let _ = writeln!(
            out,
            "\n  {}  {}",
            paint(c256(110).bold(), &p.file),
            paint(dim(), &format!("{what} · {}", rules_list.join(", ")))
        );
        let diff = p.diff();
        // Skip the ---/+++ header: the file name is already above.
        let body: Vec<&str> = diff.lines().skip(2).collect();
        diff_lines(&mut out, &body);
    }
    if let Some(v) = verification {
        let _ = writeln!(
            out,
            "\n  {} {}",
            paint(green(), "✓"),
            t(
                lang,
                "Re-scanned the project with these patches applied",
                "Varri o projeto de novo com estas correções aplicadas"
            )
        );
        for (rule, b, a) in &v.per_rule {
            let title = rules
                .get(rule)
                .map(|r| r.rule.title.get(lang).to_string())
                .unwrap_or_default();
            let (mark, s) = if *a == 0 {
                ("✓", green())
            } else {
                ("✗", sev_style(Severity::Critical))
            };
            let _ = writeln!(
                out,
                "  {} {:<14} {}  {}",
                paint(s, mark),
                rule,
                paint(s, &format!("{b} → {a}")),
                paint(dim(), &title)
            );
        }
        let (s0, g0) = before.score();
        let (s1, g1) = v.after.score();
        let left = v.after.problems().len();
        let all_closed = v.per_rule.iter().all(|(_, _, a)| *a == 0);
        let verdict = if all_closed {
            t(lang, "Fixed and verified.", "Corrigido e reconferido.")
        } else {
            t(lang, "Partly fixed.", "Corrigido em parte.")
        };
        let _ = writeln!(
            out,
            "\n  {} {} {} → {}  {}",
            paint(green().bold(), &verdict),
            t(lang, "Score", "Nota"),
            grade_badge(g0),
            grade_badge(g1),
            paint(
                dim(),
                &format!(
                    "{s0} → {s1}/100 · {}",
                    t(
                        lang,
                        &format!("{} left", plural(left, "way in", "ways in")),
                        &format!("ainda {}", plural(left, "brecha", "brechas"))
                    )
                )
            )
        );
    }
    notes(&mut out, plan, lang);
    let _ = writeln!(out);
    if dry_run {
        next(
            &mut out,
            lang,
            &format!(
                "lockpick fix {}   {}",
                path.display(),
                t(lang, "# write these changes", "# grava estas mudanças")
            ),
        );
        let _ = writeln!(out);
    }
    out
}

pub fn confirm_prompt(plan: &FixPlan, lang: Lang) -> String {
    let n = plan.patches.len();
    format!(
        "  {} {} ",
        paint(brass(), "?"),
        t(
            lang,
            &format!(
                "Write {}? A backup goes to {}. [y/N]",
                plural(n, "file", "files"),
                lockpick_engine::fix::BACKUP_DIR
            ),
            &format!(
                "Gravar {}? Um backup vai para {}. [s/N]",
                plural(n, "arquivo", "arquivos"),
                lockpick_engine::fix::BACKUP_DIR
            ),
        )
    )
}

pub fn not_written(lang: Lang) -> String {
    format!(
        "  {}

",
        t(lang, "Nothing was written.", "Nada foi gravado.")
    )
}

pub fn applied(
    plan: &FixPlan,
    before: &Report,
    after: &Report,
    backup: &str,
    lang: Lang,
) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "  {} {}",
        paint(green(), "✓"),
        t(
            lang,
            &format!(
                "Wrote {}. Re-scanned from disk: {} → {} findings.",
                plural(plan.patches.len(), "file", "files"),
                before.findings.len(),
                after.findings.len()
            ),
            &format!(
                "{} gravado(s). Nova varredura do disco: {} → {} achados.",
                plural(plan.patches.len(), "arquivo", "arquivos"),
                before.findings.len(),
                after.findings.len()
            )
        )
    );
    let _ = writeln!(
        out,
        "  {}",
        paint(
            dim(),
            &format!("Backup: {}/{backup}.json", lockpick_engine::fix::BACKUP_DIR)
        )
    );
    next(
        &mut out,
        lang,
        &t(
            lang,
            "git diff   # review, then commit (undo: lockpick fix --undo)",
            "git diff   # revise e faça o commit (desfazer: lockpick fix --undo)",
        ),
    );
    let _ = writeln!(out);
    out
}

pub fn undone(result: Option<(String, Vec<String>)>, lang: Lang) -> String {
    let mut out = String::new();
    match result {
        None => {
            let _ = writeln!(
                out,
                "  {}",
                t(
                    lang,
                    "No `lockpick fix` to undo here.",
                    "Não há `lockpick fix` para desfazer aqui."
                )
            );
        }
        Some((id, files)) => {
            let _ = writeln!(
                out,
                "  {} {}",
                paint(green(), "✓"),
                t(
                    lang,
                    &format!(
                        "Undid fix {id}: {} put back.",
                        plural(files.len(), "file", "files")
                    ),
                    &format!(
                        "Correção {id} desfeita: {} restaurado(s).",
                        plural(files.len(), "arquivo", "arquivos")
                    ),
                )
            );
            for f in files {
                let _ = writeln!(out, "    {}", paint(c256(110), &f));
            }
        }
    }
    let _ = writeln!(out);
    out
}

pub fn rules(rules: &RuleSet, lang: Lang) -> String {
    let mut out = String::new();
    brand_line(&mut out, lang, &plural(rules.rules.len(), "rule", "rules"));
    let mut by_cat: BTreeMap<&str, Vec<&CompiledRule>> = BTreeMap::new();
    for r in &rules.rules {
        by_cat.entry(r.rule.category.as_str()).or_default().push(r);
    }
    for (cat, rs) in by_cat {
        let _ = writeln!(out, "\n  {}", paint(dim(), &cat.to_uppercase()));
        for r in rs {
            let fix = if r.rule.autofix.is_some() {
                paint(green(), "  ✓ fix")
            } else {
                String::new()
            };
            let sev = format!(
                "{} {}",
                glyph(r.rule.severity),
                r.rule.severity.label().get(lang)
            );
            let _ = writeln!(
                out,
                "  {:<14} {}  {}{}",
                r.rule.id,
                paint(sev_style(r.rule.severity), &format!("{sev:<11}")),
                r.rule.title.get(lang),
                fix
            );
        }
    }
    let _ = writeln!(out);
    next(&mut out, lang, "lockpick explain <ID>");
    let _ = writeln!(out);
    out
}

pub fn explain(r: &CompiledRule, lang: Lang) -> String {
    let rule = &r.rule;
    let mut out = String::new();
    let _ = writeln!(out);
    let label = format!(
        "{} {}",
        glyph(rule.severity),
        rule.severity.label().get(lang)
    );
    let _ = writeln!(
        out,
        "  {}{}",
        paint(sev_style(rule.severity).bold(), &format!("{label:<12}")),
        paint(bold(), rule.title.get(lang))
    );
    let _ = writeln!(
        out,
        "{}{}",
        " ".repeat(COL),
        paint(
            dim(),
            &format!("{} · {} · {}", rule.id, rule.category, rule.name)
        )
    );
    let _ = writeln!(out);
    labelled(
        &mut out,
        &t(lang, "why", "porquê"),
        dim(),
        rule.explain.get(lang),
        Style::new(),
    );
    labelled(
        &mut out,
        &t(lang, "attack", "ataque"),
        dim(),
        rule.attack.get(lang),
        Style::new(),
    );
    labelled(
        &mut out,
        &t(lang, "fix", "como"),
        green(),
        rule.fix.get(lang),
        Style::new(),
    );
    for link in &rule.references {
        labelled(&mut out, &t(lang, "more", "mais"), dim(), link, dim());
    }
    let _ = writeln!(out);
    if rule.autofix.is_some() {
        next(
            &mut out,
            lang,
            &format!("lockpick fix <folder> --rule {} --dry-run", rule.id),
        );
        let _ = writeln!(out);
    }
    out
}
