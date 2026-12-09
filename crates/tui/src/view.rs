// SPDX-License-Identifier: AGPL-3.0-only
//! Drawing: header, the three panels, the status line and the key hints.
//! Nothing here depends on color to be understood.

use crate::app::{App, Pane, Preview};
use crate::t;
use crate::theme::{Glyph, Palette, Role};
use lockpick_engine::{builtin_rules, Finding, Lang, Severity};
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, BorderType, Borders, Clear, List, ListItem, ListState, Paragraph, Wrap,
};
use ratatui::Frame;

/// Below this width the panels stack.
const WIDE: u16 = 100;
/// Width of the category sidebar.
const SIDEBAR: u16 = 26;

struct Paint {
    on: bool,
    palette: Palette,
    truecolor: bool,
}

impl Paint {
    fn style(&self, s: Style) -> Style {
        if self.on {
            s
        } else {
            Style::default()
        }
    }

    fn fg(&self, c: Color) -> Style {
        self.style(Style::default().fg(c))
    }

    /// The color of a role of the shared theme (packages/tokens).
    fn role(&self, r: Role) -> Style {
        match self.palette.rgb(r).filter(|_| self.truecolor) {
            Some((red, green, blue)) => self.fg(Color::Rgb(red, green, blue)),
            None => self.fg(Color::Indexed(self.palette.index(r))),
        }
    }

    fn bold(&self) -> Style {
        self.style(Style::default().add_modifier(Modifier::BOLD))
    }

    fn dim(&self) -> Style {
        self.style(Style::default().add_modifier(Modifier::DIM))
    }

    fn severity(&self, s: Severity) -> Style {
        self.role(Role::of(s))
    }
}

pub(crate) fn draw(f: &mut Frame<'_>, app: &App<'_>) {
    let paint = Paint {
        on: app.color,
        palette: app.palette,
        truecolor: app.truecolor,
    };
    // Plain arithmetic instead of ratatui's Layout: its constraint solver
    // costs more binary size than these few rectangles are worth (C15).
    let area = f.area();
    let rows = stack(area, &[1, 0, 2, 1]);
    header(f, rows[0], app, &paint);

    let mut body = rows[1];
    // The category sidebar, on screens wide enough for it.
    if body.width >= WIDE + SIDEBAR {
        let side = Rect::new(body.x, body.y, SIDEBAR, body.height);
        sidebar(f, side, app, &paint);
        body = Rect::new(body.x + SIDEBAR, body.y, body.width - SIDEBAR, body.height);
    }
    let (list, detail, diff) = if body.width >= WIDE {
        let (left, right) = split_h(body, 40);
        let (top, bottom) = split_v(right, 55);
        (left, top, bottom)
    } else {
        let (top, rest) = split_v(body, 35);
        let (mid, bottom) = split_v(rest, 54);
        (top, mid, bottom)
    };
    let cursor_list = findings(f, list, app, &paint);
    let cursor_detail = text_pane(
        f,
        detail,
        app,
        &paint,
        Pane::Detail,
        detail_lines(app, &paint),
        app.detail_scroll,
    );
    let cursor_diff = text_pane(
        f,
        diff,
        app,
        &paint,
        Pane::Diff,
        diff_lines(app, &paint),
        app.diff_scroll,
    );

    let status_style = if app.alert {
        paint.role(Role::Medium).add_modifier(Modifier::BOLD)
    } else {
        Style::default()
    };
    let mark = if app.alert { "! " } else { "" };
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(
            format!("{mark}{}", app.status),
            paint.style(status_style),
        )))
        .wrap(Wrap { trim: true }),
        rows[2],
    );
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(hints(app), paint.dim()))),
        rows[3],
    );

    // The cursor marks the focus, so screen readers and magnifiers follow it.
    let cursor = match app.focus {
        Pane::List => cursor_list,
        Pane::Detail => cursor_detail,
        Pane::Diff => cursor_diff,
    };
    if app.help {
        let at = help(f, f.area(), app, &paint);
        f.set_cursor_position(at);
    } else {
        f.set_cursor_position(cursor);
    }
}

/// Rows of fixed heights from the top; the one height 0 takes what is left.
fn stack(area: Rect, heights: &[u16]) -> Vec<Rect> {
    let fixed: u16 = heights.iter().sum();
    let flex = area.height.saturating_sub(fixed);
    let mut y = area.y;
    let mut out = Vec::with_capacity(heights.len());
    for &h in heights {
        let h = if h == 0 { flex } else { h };
        let h = h.min(area.bottom().saturating_sub(y));
        out.push(Rect::new(area.x, y, area.width, h));
        y += h;
    }
    out
}

/// Left `pct` percent and the rest.
fn split_h(area: Rect, pct: u16) -> (Rect, Rect) {
    let w = (u32::from(area.width) * u32::from(pct) / 100) as u16;
    (
        Rect::new(area.x, area.y, w, area.height),
        Rect::new(area.x + w, area.y, area.width - w, area.height),
    )
}

/// Top `pct` percent and the rest.
fn split_v(area: Rect, pct: u16) -> (Rect, Rect) {
    let h = (u32::from(area.height) * u32::from(pct) / 100) as u16;
    (
        Rect::new(area.x, area.y, area.width, h),
        Rect::new(area.x, area.y + h, area.width, area.height - h),
    )
}

fn header(f: &mut Frame<'_>, area: Rect, app: &App<'_>, paint: &Paint) {
    let n = app.findings().len();
    let lang = app.lang;
    let count = match (lang, n) {
        (Lang::En, 1) => "1 finding".to_string(),
        (Lang::En, n) => format!("{n} findings"),
        (Lang::Pt, 1) => "1 achado".to_string(),
        (Lang::Pt, n) => format!("{n} achados"),
    };
    let line = Line::from(vec![
        Span::styled("lockpick", paint.bold()),
        Span::raw(format!(" · {} · {count}", app.root.display())),
        Span::styled(format!("   {}", t(lang, "? help", "? ajuda")), paint.dim()),
    ]);
    f.render_widget(Paragraph::new(line), area);
}

/// The categories, worst first, with their score; the filter (`c`) is
/// marked with `>` so it shows without color.
fn sidebar(f: &mut Frame<'_>, area: Rect, app: &App<'_>, paint: &Paint) {
    let lang = app.lang;
    let filter = app.filter();
    let mut lines = vec![Line::from(vec![
        Span::styled(
            if filter.is_none() { "> " } else { "  " },
            paint.role(Role::Key),
        ),
        Span::styled(
            format!(
                "{:<14}{:>4}",
                t(lang, "All", "Todas"),
                app.report.findings.len()
            ),
            if filter.is_none() {
                paint.bold()
            } else {
                Style::default()
            },
        ),
    ])];
    for r in app.categories() {
        let on = filter == Some(r.category);
        let role = match r.score {
            90.. => Role::Ok,
            75.. => Role::Info,
            60.. => Role::Medium,
            40.. => Role::High,
            _ => Role::Critical,
        };
        let mut name: String = r.category.label().get(lang).chars().take(13).collect();
        name = format!("{name:<14}");
        lines.push(Line::from(vec![
            Span::styled(if on { "> " } else { "  " }, paint.role(Role::Key)),
            Span::styled(name, if on { paint.bold() } else { Style::default() }),
            Span::styled(format!("{:>4}", r.score), paint.role(role)),
        ]));
    }
    lines.push(Line::default());
    lines.push(Line::from(Span::styled(
        t(lang, "c / C category", "c / C categoria"),
        paint.dim(),
    )));
    let b = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(paint.role(Role::Line))
        .title(format!(" {} ", t(lang, "Categories", "Categorias")));
    f.render_widget(Paragraph::new(lines).block(b), area);
}

/// A panel's frame: a `*` and the key color when focused.
fn block(app: &App<'_>, paint: &Paint, pane: Pane) -> Block<'static> {
    let lang = app.lang;
    let (n, name) = match pane {
        Pane::List => (1, t(lang, "Findings", "Achados")),
        Pane::Detail => (2, t(lang, "Detail", "Detalhe")),
        Pane::Diff => (3, t(lang, "Fix", "Correção")),
    };
    let focused = app.focus == pane;
    let title = if focused {
        format!(" * {n} {name} ")
    } else {
        format!(" {n} {name} ")
    };
    // Rounded frames (tokens v3). Focus: the `*`, the key color and a bold
    // title, so it still shows without color.
    let b = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .title(title);
    if focused {
        b.border_style(paint.role(Role::Key))
            .title_style(paint.bold())
    } else {
        b.border_style(paint.role(Role::Line))
    }
}

/// Draws the list; returns where the selected row starts.
fn findings(f: &mut Frame<'_>, area: Rect, app: &App<'_>, paint: &Paint) -> Position {
    let lang = app.lang;
    let b = block(app, paint, Pane::List);
    let inner = b.inner(area);
    if app.findings().is_empty() {
        f.render_widget(
            Paragraph::new(t(lang, "No problems found.", "Nenhum problema encontrado."))
                .block(b)
                .wrap(Wrap { trim: false }),
            area,
        );
        return Position::new(inner.x, inner.y);
    }
    let items: Vec<ListItem<'_>> = app
        .findings()
        .iter()
        .map(|x| {
            ListItem::new(Line::from(vec![
                Span::styled(
                    format!(
                        "{} {:<8} ",
                        Glyph::of(x.severity).text(false),
                        x.severity.label().get(lang)
                    ),
                    paint.severity(x.severity),
                ),
                Span::raw(format!("{}:{} ", x.file, x.line)),
                Span::styled(x.rule_id.clone(), paint.dim()),
            ]))
        })
        .collect();
    let list = List::new(items)
        .block(b)
        .highlight_symbol("> ")
        .highlight_style(paint.style(Style::default().add_modifier(Modifier::REVERSED)));
    let mut state = ListState::default().with_selected(Some(app.selected));
    f.render_stateful_widget(list, area, &mut state);
    let row = app.selected.saturating_sub(state.offset()) as u16;
    Position::new(inner.x, inner.y + row.min(inner.height.saturating_sub(1)))
}

fn text_pane(
    f: &mut Frame<'_>,
    area: Rect,
    app: &App<'_>,
    paint: &Paint,
    pane: Pane,
    lines: Vec<Line<'static>>,
    scroll: u16,
) -> Position {
    let b = block(app, paint, pane);
    let inner = b.inner(area);
    f.render_widget(
        Paragraph::new(lines)
            .block(b)
            .wrap(Wrap { trim: false })
            .scroll((scroll, 0)),
        area,
    );
    Position::new(inner.x, inner.y)
}

fn heading(text: String, paint: &Paint) -> Line<'static> {
    Line::from(Span::styled(text, paint.bold()))
}

fn detail_lines(app: &App<'_>, paint: &Paint) -> Vec<Line<'static>> {
    let lang = app.lang;
    let Some(x) = app.selected() else {
        return vec![Line::from(t(
            lang,
            "Nothing to show: the scan found no problems.",
            "Nada para mostrar: a varredura não achou problemas.",
        ))];
    };
    let rule = builtin_rules().get(&x.rule_id).map(|r| &r.rule);
    let mut out = Vec::new();
    let title = rule
        .map(|r| r.title.get(lang).to_string())
        .unwrap_or_default();
    let title = match &x.message {
        Some(m) if !title.is_empty() => format!("{title}: {}", m.get(lang)),
        Some(m) => m.get(lang).to_string(),
        None => title,
    };
    out.push(heading(title, paint));
    out.push(Line::from(vec![
        Span::styled(
            format!(
                "{} {}",
                Glyph::of(x.severity).text(false),
                x.severity.label().get(lang)
            ),
            paint.severity(x.severity).add_modifier(Modifier::BOLD),
        ),
        Span::raw(format!(
            " · {} · {}:{}:{}",
            x.rule_id, x.file, x.line, x.column
        )),
    ]));
    if x.client_exposed {
        out.push(Line::from(t(
            lang,
            "Ships to every visitor's browser.",
            "Vai para o navegador de todo visitante.",
        )));
    }
    snippet(&mut out, x, paint);
    if let Some(e) = &x.evidence {
        out.push(Line::default());
        out.push(heading(t(lang, "Proof", "Prova"), paint));
        out.push(Line::from(e.get(lang).to_string()));
    }
    attack_path(&mut out, x, app, paint);
    if let Some(r) = rule {
        out.push(Line::default());
        out.push(heading(
            t(
                lang,
                "What an attacker can do",
                "O que um atacante consegue",
            ),
            paint,
        ));
        out.push(Line::from(r.attack.get(lang).to_string()));
        out.push(Line::default());
        out.push(heading(t(lang, "How to fix", "Como corrigir"), paint));
        out.push(Line::from(r.fix.get(lang).to_string()));
        out.push(Line::default());
        out.push(Line::from(if r.autofix.is_some() {
            t(
                lang,
                "f previews an automatic fix, proved by a re-scan before anything is written.",
                "f mostra uma correção automática, provada por uma revarredura antes de gravar qualquer coisa.",
            )
        } else {
            t(
                lang,
                "No automatic fix for this rule: fix it by hand.",
                "Sem correção automática para esta regra: corrija à mão.",
            )
        }));
    }
    out
}

/// The attacker's path of the report (`findings[].path`), in words: one
/// numbered step per line, the hole marked, and where to break it.
fn attack_path(out: &mut Vec<Line<'static>>, x: &Finding, app: &App<'_>, paint: &Paint) {
    use lockpick_engine::attack_path::{get, StepKind};
    let lang = app.lang;
    let steps = get(x);
    if steps.is_empty() {
        return;
    }
    out.push(Line::default());
    out.push(heading(t(lang, "Attack path", "Caminho do invasor"), paint));
    for (i, s) in steps.iter().enumerate() {
        let (word, style) = match s.kind {
            StepKind::Entry => (t(lang, "entry", "entrada"), Style::default()),
            StepKind::Weakness => (
                t(lang, "hole", "brecha"),
                paint.severity(x.severity).add_modifier(Modifier::BOLD),
            ),
            StepKind::Impact => (t(lang, "impact", "impacto"), Style::default()),
        };
        let place = match (&s.file, s.line) {
            (Some(f), Some(l)) => format!("  ({f}:{l})"),
            (Some(f), None) => format!("  ({f})"),
            _ => String::new(),
        };
        out.push(Line::from(vec![
            Span::styled(format!("{}. {word:<9}", i + 1), paint.dim()),
            Span::styled(s.text.get(lang).to_string(), style),
            Span::styled(place, paint.dim()),
        ]));
    }
    let fixable = builtin_rules()
        .get(&x.rule_id)
        .is_some_and(|r| r.rule.autofix.is_some());
    if fixable {
        out.push(Line::from(Span::styled(
            t(
                lang,
                "Break it at the hole: f previews the fix.",
                "Quebre na brecha: f mostra a correção.",
            ),
            paint.role(Role::Key),
        )));
    }
}

fn snippet(out: &mut Vec<Line<'static>>, x: &Finding, paint: &Paint) {
    if x.snippet.is_empty() {
        return;
    }
    out.push(Line::default());
    let width = x
        .snippet
        .iter()
        .map(|s| s.line.to_string().len())
        .max()
        .unwrap_or(1);
    for s in &x.snippet {
        let mark = if s.highlight { ">" } else { " " };
        let style = if s.highlight {
            paint.bold()
        } else {
            paint.dim()
        };
        out.push(Line::from(vec![
            Span::styled(format!("{mark} {:>width$} │ ", s.line), paint.dim()),
            Span::styled(s.text.clone(), style),
        ]));
    }
}

fn diff_lines(app: &App<'_>, paint: &Paint) -> Vec<Line<'static>> {
    let lang = app.lang;
    let Some(p) = &app.preview else {
        let has_fix = app
            .selected()
            .and_then(|x| builtin_rules().get(&x.rule_id))
            .is_some_and(|r| r.rule.autofix.is_some());
        return vec![Line::from(if app.selected().is_none() {
            String::new()
        } else if has_fix {
            t(
                lang,
                "Press f to preview the fix for this finding.",
                "Aperte f para ver a correção deste achado.",
            )
        } else {
            t(
                lang,
                "No automatic fix for this finding.",
                "Sem correção automática para este achado.",
            )
        })];
    };
    preview_lines(p, lang, paint)
}

fn preview_lines(p: &Preview, lang: Lang, paint: &Paint) -> Vec<Line<'static>> {
    let mut out = Vec::new();
    if let Some((before, after)) = &p.grades {
        out.push(heading(
            format!(
                "{} {before} → {after}",
                t(lang, "Fix everything: grade", "Corrigir tudo: nota")
            ),
            paint,
        ));
    }
    out.push(heading(
        format!(
            "{} {}/{}",
            t(
                lang,
                "Re-scan with this fix closes",
                "A revarredura com esta correção fecha"
            ),
            p.closed,
            p.targeted
        ),
        paint,
    ));
    if p.new > 0 {
        out.push(Line::from(Span::styled(
            format!(
                "! {} {}",
                p.new,
                t(
                    lang,
                    "new finding(s) would appear.",
                    "achado(s) novo(s) apareceria(m)."
                )
            ),
            paint.role(Role::Medium),
        )));
    }
    for n in &p.plan.notes {
        out.push(Line::from(format!(
            "{} {}: {}",
            t(lang, "Still on you:", "Ainda com você:"),
            n.rule_id,
            n.text.get(lang)
        )));
    }
    out.push(Line::from(Span::styled(
        t(lang, "y apply · n cancel", "s aplicar · n cancelar"),
        paint.bold(),
    )));
    for patch in &p.plan.patches {
        out.push(Line::default());
        for l in patch.diff().lines() {
            let style = if l.starts_with("+++") || l.starts_with("---") {
                paint.bold()
            } else if l.starts_with('+') {
                paint.role(Role::Ok)
            } else if l.starts_with('-') {
                paint.role(Role::Del)
            } else if l.starts_with("@@") {
                paint.role(Role::Dim)
            } else {
                Style::default()
            };
            out.push(Line::from(Span::styled(l.to_string(), style)));
        }
    }
    out
}

fn hints(app: &App<'_>) -> String {
    let lang = app.lang;
    if app.help {
        return t(
            lang,
            "any key closes the help",
            "qualquer tecla fecha a ajuda",
        );
    }
    if app.previewing() {
        return t(
            lang,
            "y apply · n cancel · j/k scroll · Tab panel · q quit",
            "s aplicar · n cancelar · j/k rolar · Tab painel · q sair",
        );
    }
    t(
        lang,
        "j/k move · Tab panel · f fix · F fix all · c category · u undo · ? help · q quit",
        "j/k mover · Tab painel · f corrigir · F tudo · c categoria · u desfazer · ? ajuda · q sair",
    )
}

const KEYS: &[(&str, &str, &str)] = &[
    (
        "j k ↓ ↑",
        "next / previous (scrolls in Detail and Fix)",
        "próximo / anterior (rola em Detalhe e Correção)",
    ),
    (
        "n N",
        "next / previous finding from any panel",
        "próximo / anterior achado de qualquer painel",
    ),
    ("g G", "first / last", "primeiro / último"),
    ("Ctrl-d Ctrl-u", "page down / up", "página abaixo / acima"),
    ("Tab h l 1 2 3", "change panel", "trocar de painel"),
    ("Enter", "open the detail", "abrir o detalhe"),
    (
        "f",
        "preview the fix: diff and re-scan, nothing written",
        "prévia da correção: diff e revarredura, nada gravado",
    ),
    (
        "F",
        "fix everything: every fix in one plan, with the grade it leads to",
        "corrigir tudo: todas as correções num plano, com a nota prevista",
    ),
    (
        "c C",
        "next / previous category (the sidebar)",
        "próxima / anterior categoria (a lateral)",
    ),
    (
        "y / n",
        "apply / cancel the previewed fix",
        "aplicar / cancelar a correção mostrada",
    ),
    (
        "u",
        "undo the last fix (lockpick undo)",
        "desfazer a última correção (lockpick undo)",
    ),
    ("r", "scan again", "varrer de novo"),
    ("q Esc Ctrl-C", "quit", "sair"),
];

/// The help over everything; returns where its first line starts.
fn help(f: &mut Frame<'_>, area: Rect, app: &App<'_>, paint: &Paint) -> Position {
    let lang = app.lang;
    let w = area.width.min(76);
    let h = area.height.min(KEYS.len() as u16 + 4);
    let r = Rect::new(
        area.x + (area.width - w) / 2,
        area.y + (area.height - h) / 2,
        w,
        h,
    );
    let lines: Vec<Line<'_>> = KEYS
        .iter()
        .map(|(k, en, pt)| {
            Line::from(vec![
                Span::styled(format!("{k:<14}"), paint.bold()),
                Span::raw(match lang {
                    Lang::En => *en,
                    Lang::Pt => *pt,
                }),
            ])
        })
        .collect();
    let b = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(paint.role(Role::Key))
        .title(format!(" {} ", t(lang, "Keys", "Teclas")));
    let inner = b.inner(r);
    f.render_widget(Clear, r);
    f.render_widget(Paragraph::new(lines).block(b).wrap(Wrap { trim: false }), r);
    Position::new(inner.x, inner.y)
}
