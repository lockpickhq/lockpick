// SPDX-License-Identifier: AGPL-3.0-only
//! Terminal report, following the Lockpick brand: the Keyway mark written
//! as ▚ in bold, the key color for the next command, severity always as
//! glyph + word + color (■ critical, ◆ high, ▲ medium, ● low, ○ info,
//! ✓ fixed), so meaning never depends on color (NO_COLOR keeps glyphs and
//! words). Colors and glyphs come from `lockpick_tui::theme`, the palette
//! `packages/tokens` generates for every surface (CL4); `LOCKPICK_THEME`
//! picks light, dark or 16 colors and `LOCKPICK_ASCII=1` plain shapes.

use anstyle::{Ansi256Color, Color, RgbColor, Style};
use lockpick_engine::fix::{FixAll, FixPlan, Patch, Verification};
use lockpick_engine::{CompiledRule, Lang, Report, RuleSet, Severity};
use lockpick_tui::theme::{Glyph, Palette, Role};
use std::borrow::Cow;
use std::collections::{BTreeMap, HashSet};
use std::fmt::Write;
use std::path::Path;

mod report;
pub(crate) use report::sev;
pub use report::{report, ReportView};

/// Columns the report is drawn for when nothing says otherwise.
pub(crate) const DEFAULT_WIDTH: usize = 96;
static COLUMNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(DEFAULT_WIDTH);

/// Sets the columns text is wrapped and cut at (60 to 120).
pub fn set_width(columns: usize) {
    COLUMNS.store(columns.clamp(60, 120), std::sync::atomic::Ordering::Relaxed);
}

/// The columns text is wrapped and cut at.
pub(crate) fn width() -> usize {
    COLUMNS.load(std::sync::atomic::Ordering::Relaxed)
}
/// Column where finding details start (after "  ◆ CRITICAL  ").
pub(crate) const COL: usize = 14;

static PALETTE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
static ASCII: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static TRUECOLOR: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Sets the palette, whether it is drawn in 24-bit color and whether glyphs
/// are drawn in ASCII (CL4, tokens v3).
pub fn set_theme(palette: Palette, truecolor: bool, ascii: bool) {
    TRUECOLOR.store(truecolor, std::sync::atomic::Ordering::Relaxed);
    let n = match palette {
        Palette::Dark => 0,
        Palette::Light => 1,
        Palette::Basic => 2,
    };
    PALETTE.store(n, std::sync::atomic::Ordering::Relaxed);
    ASCII.store(ascii, std::sync::atomic::Ordering::Relaxed);
}

fn palette() -> Palette {
    match PALETTE.load(std::sync::atomic::Ordering::Relaxed) {
        1 => Palette::Light,
        2 => Palette::Basic,
        _ => Palette::Dark,
    }
}

/// A shape of the shared theme, or its ASCII stand-in.
pub(crate) fn shape(g: Glyph) -> &'static str {
    g.text(ASCII.load(std::sync::atomic::Ordering::Relaxed))
}

/// The color of a role of the shared theme (packages/tokens).
pub(crate) fn role(r: Role) -> Style {
    if TRUECOLOR.load(std::sync::atomic::Ordering::Relaxed) {
        if let Some((red, green, blue)) = palette().rgb(r) {
            return Style::new().fg_color(Some(Color::Rgb(RgbColor(red, green, blue))));
        }
    }
    let n = palette().index(r);
    // 16-color terminals get the basic SGR codes, not 38;5.
    let c = match Ansi256Color(n).into_ansi() {
        Some(basic) if palette() == Palette::Basic => Color::Ansi(basic),
        _ => Color::Ansi256(Ansi256Color(n)),
    };
    Style::new().fg_color(Some(c))
}
/// Commands to type and keys.
pub(crate) fn brass() -> Style {
    role(Role::Key)
}
pub(crate) fn green() -> Style {
    role(Role::Ok)
}
/// File names and places.
pub(crate) fn place() -> Style {
    role(Role::Info)
}
pub(crate) fn bold() -> Style {
    Style::new().bold()
}
pub(crate) fn dim() -> Style {
    role(Role::Dim)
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
pub(crate) fn paint(s: Style, text: &str) -> String {
    format!("{s}{}{s:#}", clean(text))
}

pub(crate) fn sev_style(s: Severity) -> Style {
    role(Role::of(s))
}

pub(crate) fn glyph(s: Severity) -> &'static str {
    shape(Glyph::of(s))
}

pub(crate) fn t(lang: Lang, en: &str, pt: &str) -> String {
    match lang {
        Lang::En => en.to_string(),
        Lang::Pt => pt.to_string(),
    }
}

/// Length as shown on screen: CSI sequences (colors) and OSC sequences
/// (hyperlinks, ended by BEL or ESC \) take no space.
pub(crate) fn visible_len(s: &str) -> usize {
    enum St {
        Text,
        Esc,
        Csi,
        Osc,
        OscEsc,
    }
    let mut n = 0;
    let mut st = St::Text;
    for c in s.chars() {
        st = match (st, c) {
            (St::Text, '\u{1b}') => St::Esc,
            (St::Text, _) => {
                n += 1;
                St::Text
            }
            (St::Esc, '[') => St::Csi,
            (St::Esc, ']') => St::Osc,
            (St::Esc, _) => St::Text,
            (St::Csi, '\u{40}'..='\u{7e}') => St::Text,
            (St::Csi, _) => St::Csi,
            (St::Osc, '\u{7}') => St::Text,
            (St::Osc, '\u{1b}') => St::OscEsc,
            (St::Osc, _) => St::Osc,
            (St::OscEsc, _) => St::Text,
        };
    }
    n
}

/// Word-wraps `text`, indenting every line to column `indent`.
pub(crate) fn wrap(text: &str, indent: usize, style: Style) -> String {
    let pad = " ".repeat(indent);
    let mut out = String::new();
    for para in text.trim().split('\n') {
        let mut line = String::new();
        for word in para.split_whitespace() {
            if !line.is_empty() && indent + visible_len(&line) + 1 + visible_len(word) > width() {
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
pub(crate) fn labelled(
    out: &mut String,
    label: &str,
    label_style: Style,
    text: &str,
    style: Style,
) {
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

pub(crate) fn brand_line(out: &mut String, lang: Lang, what: &str) {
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

pub(crate) fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

pub(crate) fn grade_badge(letter: &str) -> String {
    let s = match letter {
        "A+" | "A" => green(),
        "B" => role(Role::Info),
        "C" => role(Role::Medium),
        "D" => role(Role::High),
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

pub(crate) fn next(out: &mut String, lang: Lang, cmd: &str) {
    let _ = writeln!(
        out,
        "  {}{}",
        paint(dim(), &format!("{:<10}", t(lang, "Next", "Próximo"))),
        paint(brass(), cmd)
    );
}

fn diff_lines(out: &mut String, lines: &[&str]) {
    for line in lines {
        let s = if line.starts_with("@@") {
            dim()
        } else if line.starts_with('+') {
            green()
        } else if line.starts_with('-') {
            role(Role::Del)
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

/// One patch: the file, what changes it and its diff.
pub fn patch(p: &Patch, lang: Lang) -> String {
    let mut out = String::new();
    let rules_list: Vec<&str> = p.rules.iter().map(|s| s.as_str()).collect();
    let what = if p.before.is_none() {
        t(lang, "new file", "arquivo novo")
    } else {
        t(lang, "changed", "alterado")
    };
    let _ = writeln!(
        out,
        "\n  {}  {}",
        paint(place().bold(), &p.file),
        paint(dim(), &format!("{what} · {}", rules_list.join(", ")))
    );
    let diff = p.diff();
    // Skip the ---/+++ header: the file name is already above.
    let body: Vec<&str> = diff.lines().skip(2).collect();
    diff_lines(&mut out, &body);
    out
}

/// The re-scan with a plan applied: per rule before → after, and the score.
pub fn verified(v: &Verification, before: &Report, rules: &RuleSet, lang: Lang) -> String {
    let mut out = String::new();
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
    out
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
        out.push_str(&patch(p, lang));
    }
    if let Some(v) = verification {
        out.push_str(&verified(v, before, rules, lang));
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

/// `Grade     F 28 → B 79   closes 12 findings · 4 stay with you`: the
/// grade `lockpick fix --all` leads to, from a re-scan with the plan applied.
pub fn prediction(all: &FixAll, lang: Lang) -> String {
    let mut out = String::new();
    let grade = |c: &lockpick_engine::model::Scorecard| match (c.grade, c.overall) {
        (Some(g), Some(n)) => format!("{} {n}", grade_badge(g)),
        _ => "-".to_string(),
    };
    let closed = all.closed.len();
    let manual = all.manual.len();
    let _ = writeln!(
        out,
        "\n  {}{} → {}   {}",
        paint(bold(), &format!("{:<10}", t(lang, "Grade", "Nota"))),
        grade(&all.before),
        grade(&all.predicted),
        paint(
            dim(),
            &t(
                lang,
                &format!(
                    "closes {} · {manual} stay with you",
                    plural(closed, "finding", "findings")
                ),
                &format!(
                    "fecha {} · {manual} ficam com você",
                    plural(closed, "achado", "achados")
                ),
            )
        )
    );
    out
}

/// The head of `lockpick fix --all`: how many files, the grade it leads to
/// and, when the plan cannot be offered, why (a conflict, a fix that does
/// not close what it targets, or a new finding).
pub fn fix_all_head(all: &FixAll, lang: Lang, dry_run: bool) -> String {
    let mut out = String::new();
    let mode = if dry_run {
        t(
            lang,
            "fix everything · dry run, nothing is written",
            "corrigir tudo · simulação, nada é gravado",
        )
    } else {
        t(lang, "fix everything", "corrigir tudo")
    };
    brand_line(&mut out, lang, &mode);
    if all.plan.is_empty() {
        let _ = writeln!(
            out,
            "\n  {}",
            t(
                lang,
                "Nothing to fix automatically here.",
                "Nada para corrigir automaticamente aqui."
            )
        );
        notes(&mut out, &all.plan, lang);
        let _ = writeln!(out);
        return out;
    }
    let files = all.plan.patches.len();
    let rules: std::collections::BTreeSet<&str> = all
        .plan
        .patches
        .iter()
        .flat_map(|p| p.rules.iter().map(String::as_str))
        .collect();
    let _ = writeln!(
        out,
        "\n  {}",
        t(
            lang,
            &format!(
                "{} for {}, proved with a re-scan before anything is written.",
                plural(files, "file to change", "files to change"),
                plural(rules.len(), "rule", "rules")
            ),
            &format!(
                "{} para {}, provados com uma nova varredura antes de gravar.",
                plural(files, "arquivo a mudar", "arquivos a mudar"),
                plural(rules.len(), "regra", "regras")
            ),
        )
    );
    out.push_str(&prediction(all, lang));
    let bad = sev_style(Severity::Critical);
    for c in &all.plan.conflicts {
        let _ = writeln!(
            out,
            "  {} {}",
            paint(bad, "✗"),
            t(
                lang,
                &format!(
                    "conflict in {}: {} change the same lines",
                    clean(&c.file),
                    c.rules.join(", ")
                ),
                &format!(
                    "conflito em {}: {} mudam as mesmas linhas",
                    clean(&c.file),
                    c.rules.join(", ")
                ),
            )
        );
    }
    if !all.still_open.is_empty() {
        let n = all.still_open.len();
        let _ = writeln!(
            out,
            "  {} {}",
            paint(bad, "✗"),
            t(
                lang,
                &format!(
                    "{} the fixes target would still be there",
                    plural(n, "finding", "findings")
                ),
                &format!(
                    "{} que as correções visam continuariam lá",
                    plural(n, "achado", "achados")
                ),
            )
        );
    }
    if !all.introduced.is_empty() {
        let n = all.introduced.len();
        let _ = writeln!(
            out,
            "  {} {}",
            paint(bad, "✗"),
            t(
                lang,
                &format!("{} would appear", plural(n, "new finding", "new findings")),
                &format!("{} apareceriam", plural(n, "achado novo", "achados novos")),
            )
        );
    }
    if !all.ready() {
        let _ = writeln!(
            out,
            "\n  {}",
            t(
                lang,
                "Not offered as one fix: fix one rule at a time (lockpick fix --rule <ID>).",
                "Não dá para corrigir tudo de uma vez: corrija uma regra por vez (lockpick fix --rule <ID>).",
            )
        );
    }
    out
}

/// The patches taken in a review do not hold without one left out.
pub fn part_does_not_hold(lang: Lang) -> String {
    format!(
        "\n  {}\n",
        t(
            lang,
            "The patches taken do not hold on their own: they depend on one left out.",
            "As correções escolhidas não se sustentam sozinhas: dependem de uma deixada de fora.",
        )
    )
}

/// Writes a "Next" line.
pub fn next_to(out: &mut impl std::io::Write, lang: Lang, cmd: &str) -> std::io::Result<()> {
    let mut s = String::new();
    next(&mut s, lang, cmd);
    let _ = writeln!(s);
    out.write_all(s.as_bytes())
}

/// What the user still has to do by hand after the plan.
pub fn still_on_you(plan: &FixPlan, lang: Lang) -> String {
    let mut out = String::new();
    notes(&mut out, plan, lang);
    let _ = writeln!(out);
    out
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
            "git diff   # review, then commit (undo: lockpick undo)",
            "git diff   # revise e faça o commit (desfazer: lockpick undo)",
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
                let _ = writeln!(out, "    {}", paint(place(), &f));
            }
        }
    }
    let _ = writeln!(out);
    out
}

/// What recovering interrupted fixes puts back (`lockpick fix --recover`),
/// shown before asking.
pub fn recovery_plan(pending: &[lockpick_engine::fix::Pending], lang: Lang) -> String {
    let mut out = String::new();
    if pending.is_empty() {
        let _ = writeln!(
            out,
            "  {}
",
            t(
                lang,
                "No interrupted fix to recover here.",
                "Não há correção interrompida para recuperar aqui."
            )
        );
        return out;
    }
    for p in pending {
        let _ = writeln!(
            out,
            "  {}",
            t(
                lang,
                &format!("Interrupted fix {}:", p.tx_id),
                &format!("Correção interrompida {}:", p.tx_id)
            )
        );
        if p.damaged {
            let _ = writeln!(
                out,
                "    {}",
                t(
                    lang,
                    "Its journal does not open (changed, or sealed with a key this machine no longer has). Nothing in it is used: it is set aside. Check the files of that fix by hand.",
                    "O registro dela não abre (foi alterado, ou selado com uma chave que esta máquina não tem mais). Nada nele é usado: ele é posto de lado. Confira à mão os arquivos daquela correção."
                )
            );
            continue;
        }
        let groups = [
            (
                &p.restore,
                "put back as before the fix",
                "volta a ser como antes da correção",
            ),
            (
                &p.remove,
                "created by the fix, deleted",
                "criado pela correção, apagado",
            ),
            (
                &p.conflicts,
                "edited since, left alone",
                "editado depois, não é mexido",
            ),
        ];
        for (files, en, pt) in groups {
            for f in files {
                let _ = writeln!(
                    out,
                    "    {}  {}",
                    paint(place(), &clean(f)),
                    t(lang, en, pt)
                );
            }
        }
    }
    let _ = writeln!(out);
    out
}

/// What `lockpick fix --recover` did.
pub fn recovered(done: &[lockpick_engine::fix::Recovered], lang: Lang) -> String {
    let mut out = String::new();
    let n: usize = done.iter().map(|r| r.restored.len()).sum();
    let _ = writeln!(
        out,
        "  {} {}",
        paint(green(), "✓"),
        t(
            lang,
            &format!("Recovered: {} put back.", plural(n, "file", "files")),
            &format!(
                "Recuperado: {} restaurado(s).",
                plural(n, "arquivo", "arquivos")
            ),
        )
    );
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

/// The page of a rule on the site (SW4).
pub fn rule_url(id: &str) -> String {
    format!("https://getlockpick.com/rules/{id}")
}

/// `lockpick explain <ID>` (CL8): the rule for every reader, in sections,
/// with its automatic fix (if any) and the link to its page.
pub fn explain(r: &CompiledRule, lang: Lang) -> String {
    let rule = &r.rule;
    let mut out = String::new();
    let pad = " ".repeat(COL);
    let _ = writeln!(out);
    let label = format!(
        "{} {}",
        glyph(rule.severity),
        rule.severity.label().get(lang)
    );
    let head = wrap(rule.title.get(lang), COL, bold());
    let mut lines = head.lines();
    let _ = writeln!(
        out,
        "  {}{}",
        paint(sev_style(rule.severity).bold(), &format!("{label:<12}")),
        lines.next().unwrap_or("").trim_start()
    );
    for l in lines {
        let _ = writeln!(out, "{l}");
    }
    let cat = lockpick_engine::model::Category::from_rule(&rule.category, &rule.id);
    let mut facts = vec![rule.id.clone(), cat.label().get(lang).to_lowercase()];
    facts.extend(rule.stack.iter().filter(|s| *s != "any").cloned());
    facts.extend(rule.cwe.iter().cloned());
    facts.extend(rule.owasp.iter().map(|o| format!("OWASP {o}")));
    if rule.lgpd {
        facts.push(t(lang, "personal data (LGPD)", "dados pessoais (LGPD)"));
    }
    out.push_str(&wrap(&facts.join(" · "), COL, dim()));

    let section = |out: &mut String, title: &str, text: &str| {
        if text.trim().is_empty() {
            return;
        }
        let _ = writeln!(out, "\n{pad}{}", paint(dim().bold(), &title.to_uppercase()));
        out.push_str(&wrap(text, COL, Style::new()));
    };
    section(
        &mut out,
        &t(lang, "What it means", "O que é"),
        rule.explanation.plain.get(lang),
    );
    section(
        &mut out,
        &t(lang, "In the code", "No código"),
        rule.explain.get(lang),
    );
    section(
        &mut out,
        &t(lang, "How it is attacked", "Como atacam"),
        rule.attack.get(lang),
    );
    section(
        &mut out,
        &t(lang, "How to fix it", "Como corrigir"),
        rule.fix.get(lang),
    );
    let _ = writeln!(out);
    if rule.autofix.is_some() {
        let _ = writeln!(
            out,
            "{pad}{} {}",
            paint(green(), "✓"),
            t(
                lang,
                "Lockpick can fix this and prove it with a re-scan:",
                "O Lockpick corrige isto e confere com uma nova varredura:"
            )
        );
        let _ = writeln!(
            out,
            "{pad}  {}",
            paint(
                brass(),
                &format!("lockpick fix --rule {} --dry-run", rule.id)
            )
        );
    } else {
        let _ = writeln!(
            out,
            "{pad}{}",
            paint(
                dim(),
                &t(
                    lang,
                    "No automatic fix: this one is fixed by hand.",
                    "Sem correção automática: esta se corrige à mão."
                )
            )
        );
    }
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "{pad}{}{}",
        paint(dim(), &format!("{:<7}", t(lang, "page", "página"))),
        paint(brass(), &rule_url(&rule.id))
    );
    for link in &rule.references {
        labelled(&mut out, &t(lang, "more", "mais"), dim(), link, dim());
    }
    let _ = writeln!(out);
    out
}

/// A coded error for stderr (C12): what happened, what to do next, the
/// technical detail and where it is documented.
pub fn error(e: &crate::errors::CliError, lang: Lang) -> String {
    let mut out = String::new();
    let pad = " ".repeat(COL);
    let head = wrap(e.message.get(lang), COL, bold());
    let mut lines = head.lines();
    let _ = writeln!(
        out,
        "\n  {} {}{}",
        paint(sev_style(Severity::Critical).bold(), "✗"),
        paint(sev_style(Severity::Critical), &format!("{:<10}", e.code)),
        lines.next().unwrap_or("").trim_start()
    );
    for l in lines {
        let _ = writeln!(out, "{l}");
    }
    if let Some(h) = &e.hint {
        out.push_str(&wrap(h.get(lang), COL, brass()));
    }
    if let Some(d) = &e.detail {
        let label = t(lang, "detail", "detalhe");
        out.push_str(&wrap(&format!("{label}: {d}"), COL, dim()));
    }
    let _ = writeln!(out, "{pad}{}", paint(dim(), &e.url()));
    let _ = writeln!(out);
    out
}

/// What `lockpick hook install` (and `init --hook`) did.
pub fn hook_installed(done: &lockpick_mcp::hook::InstallOutcome, lang: Lang) -> String {
    let mut out = String::new();
    let shown = |p: &Option<std::path::PathBuf>| {
        p.as_ref()
            .map(|p| clean(&p.display().to_string()).into_owned())
            .unwrap_or_default()
    };
    if let Some(snippet) = done.snippet {
        let _ = writeln!(
            out,
            "  {}\n\n{}",
            t(
                lang,
                "This repository uses lefthook: add this to lefthook.yml (Lockpick does not edit it):",
                "Este repositório usa lefthook: adicione isto ao lefthook.yml (o Lockpick não o edita):",
            ),
            snippet
                .lines()
                .map(|l| format!("    {l}\n"))
                .collect::<String>()
        );
    } else if done.already {
        let _ = writeln!(
            out,
            "  {} {} {}",
            paint(dim(), "·"),
            shown(&done.path),
            paint(
                dim(),
                &t(
                    lang,
                    "already runs lockpick, left as it was",
                    "já roda o lockpick, ficou como estava"
                )
            )
        );
    } else {
        let _ = writeln!(
            out,
            "  {} {} {}",
            paint(green(), "✓"),
            shown(&done.path),
            t(
                lang,
                "now runs lockpick on every commit",
                "agora roda o lockpick a cada commit"
            )
        );
    }
    out
}

/// What `lockpick hook uninstall` removed.
pub fn hook_removed(done: &lockpick_mcp::hook::UninstallOutcome, lang: Lang) -> String {
    let mut out = String::new();
    if done.paths.is_empty() {
        let _ = writeln!(
            out,
            "  {}",
            t(
                lang,
                "No Lockpick hook here: nothing changed.",
                "Não há hook do Lockpick aqui: nada mudou."
            )
        );
    }
    for p in &done.paths {
        let _ = writeln!(
            out,
            "  {} {} {}",
            paint(green(), "✓"),
            clean(&p.display().to_string()),
            t(lang, "no longer runs lockpick", "não roda mais o lockpick")
        );
    }
    out
}
