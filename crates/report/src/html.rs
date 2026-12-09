// SPDX-License-Identifier: AGPL-3.0-only
//! The HTML report: one file, no scripts, nothing loaded from outside.
//!
//! Every value from the report goes through [`esc`]. The stylesheet is the
//! design tokens (`assets/tokens.css`, a copy of `packages/tokens`) plus
//! `assets/report.css`, with the fonts inlined as `data:` URLs. The Content
//! Security Policy allows exactly that stylesheet, by its SHA-256, and
//! `data:` fonts and images; anything else (a script, a remote image, a form)
//! is blocked by the browser even if it ever slipped into the markup.

use std::fmt::Write as _;

use base64::Engine as _;
use sha2::{Digest, Sha256};

use crate::model::{CodeLine, GroupView, Rich, View};

const TOKENS: &str = include_str!("../assets/tokens.css");
const CSS: &str = include_str!("../assets/report.css");
const LOCKUP: &str = include_str!("../assets/lockup.svg");

/// Geist and Geist Mono (OFL-1.1, `fonts/OFL.txt`), the Latin subsets the
/// desktop app uses, with the same `unicode-range` as `@fontsource-variable`.
const FONTS: [(&str, &[u8], &str); 4] = [
    (
        "Geist Variable",
        include_bytes!("../fonts/geist-latin-wght-normal.woff2"),
        LATIN,
    ),
    (
        "Geist Variable",
        include_bytes!("../fonts/geist-latin-ext-wght-normal.woff2"),
        LATIN_EXT,
    ),
    (
        "Geist Mono Variable",
        include_bytes!("../fonts/geist-mono-latin-wght-normal.woff2"),
        LATIN,
    ),
    (
        "Geist Mono Variable",
        include_bytes!("../fonts/geist-mono-latin-ext-wght-normal.woff2"),
        LATIN_EXT,
    ),
];
const LATIN: &str = "U+0000-00FF,U+0131,U+0152-0153,U+02BB-02BC,U+02C6,U+02DA,U+02DC,U+0304,U+0308,U+0329,U+2000-206F,U+20AC,U+2122,U+2191,U+2193,U+2212,U+2215,U+FEFF,U+FFFD";
const LATIN_EXT: &str = "U+0100-02BA,U+02BD-02C5,U+02C7-02CC,U+02CE-02D7,U+02DD-02FF,U+0304,U+0308,U+0329,U+1D00-1DBF,U+1E00-1E9F,U+1EF2-1EFF,U+2020,U+20A0-20AB,U+20AD-20C0,U+2113,U+2C60-2C7F,U+A720-A7FF";

/// Escapes text for element content and quoted attribute values.
pub fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

fn b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

fn rich(r: &Rich) -> String {
    let mut out = String::new();
    for s in r {
        if s.code {
            let _ = write!(out, "<code>{}</code>", esc(&s.text));
        } else {
            out.push_str(&esc(&s.text));
        }
    }
    out
}

/// The light theme's values, reused for paper: printing follows the light
/// theme whatever the screen uses. Taken from the tokens so it never drifts.
fn print_tokens() -> String {
    let start = TOKENS
        .find(":root[data-theme=\"light\"] {")
        .expect("tokens.css has a light theme");
    let body_start = start + TOKENS[start..].find('{').unwrap_or(0) + 1;
    let body_end = body_start + TOKENS[body_start..].find('}').unwrap_or(0);
    format!(
        "@media print {{\n  :root, :root:not([data-theme]) {{{}  }}\n}}\n",
        &TOKENS[body_start..body_end]
    )
}

fn stylesheet(view: &View) -> String {
    let mut css = String::with_capacity(160 * 1024);
    for (family, bytes, range) in FONTS {
        let _ = writeln!(
            css,
            "@font-face{{font-family:\"{family}\";font-style:normal;font-display:swap;font-weight:100 900;src:url(data:font/woff2;base64,{}) format(\"woff2\");unicode-range:{range}}}",
            b64(bytes)
        );
    }
    css.push_str(TOKENS);
    css.push_str(&print_tokens());
    css.push_str(CSS);
    if let Some(accent) = view.brand.as_ref().and_then(|b| b.accent.as_deref()) {
        // Validated as #rrggbb in brand.rs.
        let _ = writeln!(css, ":root{{--accent:{accent}}}");
    }
    // Browsers turn CRLF into LF before they hash a <style> for the CSP, and
    // a Windows checkout may have CRLF in the assets: hash what they hash.
    css.retain(|c| c != '\r');
    css
}

fn csp(style: &str) -> String {
    let hash = b64(&Sha256::digest(style.as_bytes()));
    format!(
        "default-src 'none'; style-src 'sha256-{hash}'; img-src data:; font-src data:; base-uri 'none'; form-action 'none'"
    )
}

pub fn render(v: &View) -> String {
    let style = stylesheet(v);
    let w = v.words;
    let mut h = String::with_capacity(style.len() + 64 * 1024);
    let _ = writeln!(
        h,
        "<!doctype html>\n<html lang=\"{lang}\">\n<head>\n<meta charset=\"utf-8\">\n\
<meta http-equiv=\"Content-Security-Policy\" content=\"{csp}\">\n\
<meta name=\"referrer\" content=\"no-referrer\">\n\
<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
<meta name=\"color-scheme\" content=\"dark light\">\n\
<meta name=\"generator\" content=\"{tool}\">\n\
<title>{title}</title>\n<style>{style}</style>\n</head>\n<body>\n\
<a class=\"skip\" href=\"#findings\">{skip}</a>",
        lang = v.lang,
        // Only constants and base64: nothing to escape.
        csp = csp(&style),
        tool = esc(&v.tool),
        title = esc(&v.doc_title),
        skip = esc(w.findings),
    );

    header(&mut h, v);
    h.push_str("<main>\n");
    hero(&mut h, v);
    if !v.empty {
        categories(&mut h, v);
        if !v.groups.is_empty() {
            findings(&mut h, v);
        }
    }
    fixed(&mut h, v);
    appendix(&mut h, v);
    h.push_str("</main>\n");
    footer(&mut h, v);
    h.push_str("</body>\n</html>\n");
    h
}

fn lockup() -> String {
    // The site's lockup, colored by CSS instead of its fixed dark ink.
    LOCKUP
        .trim()
        .replacen(" color=\"#0b0b0b\"", "", 1)
        .replacen(
            "<svg ",
            "<svg class=\"lockup\" role=\"img\" aria-label=\"Lockpick\" ",
            1,
        )
}

fn header(h: &mut String, v: &View) {
    h.push_str("<header class=\"top\">\n<div class=\"wrap top-in\">\n");
    match &v.brand {
        Some(b) => {
            h.push_str("<div class=\"agency\">");
            if let (Some(logo), Some(_)) = (&b.logo, b.logo_ext) {
                let _ = write!(
                    h,
                    "<img class=\"logo\" src=\"data:{};base64,{}\" alt=\"{}\">",
                    logo.format.mime(),
                    b64(&logo.bytes),
                    esc(&b.agency)
                );
            } else {
                let _ = write!(h, "<span class=\"agency-name\">{}</span>", esc(&b.agency));
            }
            h.push_str("</div>\n");
            if !b.white_label {
                let _ = writeln!(h, "<div class=\"with\">{}</div>", lockup());
            }
        }
        None => {
            let _ = writeln!(h, "<div class=\"brand\">{}</div>", lockup());
        }
    }
    let _ = write!(h, "<div class=\"top-meta\">{}", esc(&v.tool));
    if let Some(d) = &v.date {
        let _ = write!(
            h,
            " · <time datetime=\"{}\">{}</time>",
            esc(v.date_iso.as_deref().unwrap_or("")),
            esc(d)
        );
    }
    h.push_str("</div>\n</div>\n</header>\n");
}

fn cells(score: u32) -> String {
    // 20 squares, one per 5 points: the score read at a glance, on paper too.
    let on = (score.min(100) + 2) / 5;
    let mut s = String::from(
        "<svg class=\"cells\" viewBox=\"0 0 257 10\" aria-hidden=\"true\" focusable=\"false\">",
    );
    for i in 0..20u32 {
        let _ = write!(
            s,
            "<rect x=\"{}\" width=\"10\" height=\"10\" class=\"{}\"/>",
            i * 13 + 4,
            if i < on { "on" } else { "off" }
        );
    }
    s.push_str("</svg>");
    s
}

fn hero(h: &mut String, v: &View) {
    let w = v.words;
    h.push_str(
        "<section class=\"hero wrap\" aria-labelledby=\"title\">\n<div class=\"hero-main\">\n",
    );
    let _ = write!(h, "<p class=\"eyebrow\">{}", esc(w.report));
    if let Some(d) = &v.date {
        let _ = write!(h, " · {}", esc(d));
    }
    h.push_str("</p>\n");
    let _ = writeln!(
        h,
        "<h1 id=\"title\">{}</h1>",
        esc(v.project.as_deref().unwrap_or(w.report))
    );
    if let Some(b) = &v.brand {
        let _ = write!(
            h,
            "<p class=\"prepared\">{} <b>{}</b>",
            esc(w.prepared_by),
            esc(&b.agency)
        );
        if let Some(c) = &b.client {
            let _ = write!(h, " {} <b>{}</b>", esc(w.prepared_for), esc(c));
        }
        h.push_str("</p>\n");
    }
    let _ = writeln!(
        h,
        "<p class=\"verdict v-{}\">{}</p>",
        v.verdict_level,
        esc(&v.verdict)
    );
    if !v.lines.is_empty() {
        h.push_str("<ul class=\"lines\">");
        for l in &v.lines {
            let _ = write!(h, "<li>{}</li>", esc(l));
        }
        h.push_str("</ul>\n");
    }
    if !v.priorities.is_empty() {
        let _ = write!(
            h,
            "<div class=\"start\"><h2 class=\"label\">{}</h2><ol>",
            esc(w.start_here)
        );
        for (i, p) in v.priorities.iter().enumerate() {
            let _ = write!(
                h,
                "<li><span class=\"num\">{:02}</span><a href=\"#{}\"><span class=\"t\">{}</span><span class=\"m\"><span class=\"s-{}\">{}</span> · {} · ×{}</span></a></li>",
                i + 1,
                p.anchor,
                esc(&p.title),
                p.severity,
                esc(p.severity_label),
                esc(&p.rule_id),
                p.count
            );
        }
        h.push_str("</ol></div>\n");
    }
    h.push_str("</div>\n");

    // The score panel.
    h.push_str("<aside class=\"panel\" aria-label=\"");
    h.push_str(&esc(w.overall));
    h.push_str("\">\n");
    match &v.score {
        Some(s) => {
            let _ = writeln!(
                h,
                "<p class=\"label\">{}</p>\n<div class=\"grade g-{}\"><span class=\"letter\">{}</span><span class=\"of\"><b>{}</b>/100</span></div>\n<div class=\"g-{}\">{}</div>",
                esc(w.overall),
                s.tone,
                esc(&s.grade),
                s.overall,
                s.tone,
                cells(s.overall)
            );
            if let Some(note) = &s.note {
                let _ = writeln!(h, "<p class=\"grade-note s-critical\">{}</p>", esc(note));
            }
        }
        None => {
            let _ = writeln!(
                h,
                "<p class=\"label\">{}</p>\n<div class=\"grade g-none\"><span class=\"letter\">—</span></div>",
                esc(w.overall)
            );
        }
    }
    if !v.empty {
        let _ = write!(
            h,
            "<p class=\"label sev-label\">{}</p>\n<ul class=\"sevs\">",
            esc(w.severities)
        );
        for s in &v.severities {
            let _ = write!(
                h,
                "<li class=\"{}\"><i class=\"sq b-{}\"></i><span>{}</span><b>{}</b></li>",
                if s.count == 0 { "zero" } else { "" },
                s.id,
                esc(s.label),
                s.count
            );
        }
        h.push_str("</ul>\n");
        if v.total > 0 {
            stacked(h, v);
        }
    }
    h.push_str("</aside>\n</section>\n");
}

/// One bar split by severity, proportional to the counts.
fn stacked(h: &mut String, v: &View) {
    let total = v.total.max(1) as f64;
    h.push_str("<svg class=\"stack\" viewBox=\"0 0 1000 6\" preserveAspectRatio=\"none\" aria-hidden=\"true\" focusable=\"false\">");
    let mut x = 0.0;
    for s in v.severities.iter().filter(|s| s.count > 0) {
        let wdt = 1000.0 * s.count as f64 / total;
        let _ = write!(
            h,
            "<rect x=\"{x:.1}\" width=\"{:.1}\" height=\"6\" class=\"f-{}\"/>",
            (wdt - 4.0).max(1.0),
            s.id
        );
        x += wdt;
    }
    h.push_str("</svg>\n");
}

fn section_head(h: &mut String, num: &str, id: &str, title: &str) {
    let _ = writeln!(
        h,
        "<div class=\"sh\"><p class=\"eyebrow\">{num}</p><h2 id=\"{id}\">{}</h2></div>",
        esc(title)
    );
}

fn categories(h: &mut String, v: &View) {
    if v.categories.is_empty() {
        return;
    }
    let w = v.words;
    h.push_str("<section class=\"sec wrap\" aria-labelledby=\"scores\">\n");
    section_head(h, "01", "scores", w.categories);
    h.push_str("<ul class=\"cats\">\n");
    for c in &v.categories {
        let _ = write!(
            h,
            "<li class=\"cat\">\n<div class=\"cat-top\"><span class=\"cat-name\"><i class=\"sq c-{id}\"></i>{label}</span><span class=\"tag g-{tone}\">{grade}</span></div>\n<p class=\"cat-blurb\">{blurb}</p>\n<p class=\"cat-score\"><b>{score}</b><span>/100</span></p>\n<svg class=\"bar\" viewBox=\"0 0 1000 4\" preserveAspectRatio=\"none\" aria-hidden=\"true\" focusable=\"false\"><rect width=\"1000\" height=\"4\" class=\"track\"/><rect width=\"{bar}\" height=\"4\" class=\"f-c-{id}\"/></svg>\n<p class=\"cat-foot\">",
            id = c.id,
            label = esc(c.label),
            tone = c.tone,
            grade = esc(&c.grade),
            blurb = esc(c.blurb),
            score = c.score,
            bar = c.tenths.min(1000),
        );
        match (c.worst, c.worst_label) {
            (Some(id), Some(label)) => {
                let _ = write!(
                    h,
                    "{} · <span class=\"s-{id}\">{}</span>",
                    c.findings,
                    esc(&label.to_lowercase())
                );
            }
            _ => h.push_str(&esc(w.no_findings)),
        }
        h.push_str("</p>\n</li>\n");
    }
    h.push_str("</ul>\n");
    let _ = writeln!(
        h,
        "<div class=\"method\"><h3 class=\"label\">{}</h3><p>{}</p></div>",
        esc(w.method),
        esc(v.method_note)
    );
    h.push_str("</section>\n");
}

fn findings(h: &mut String, v: &View) {
    let w = v.words;
    h.push_str("<section class=\"sec wrap\" aria-labelledby=\"findings\">\n");
    section_head(h, "02", "findings", w.findings);

    // The index: one row per rule.
    let _ = writeln!(
        h,
        "<nav class=\"index\" aria-label=\"{}\"><ol>",
        esc(w.index)
    );
    for g in &v.groups {
        let _ = writeln!(
            h,
            "<li><a href=\"#{}\"><span class=\"sev s-{}\">{}</span><span class=\"rid\">{}</span><span class=\"t\">{}</span><span class=\"n\">×{}</span></a></li>",
            g.anchor,
            g.severity,
            esc(g.severity_label),
            esc(&g.rule_id),
            esc(&g.title),
            g.count
        );
    }
    h.push_str("</ol></nav>\n");

    for g in &v.groups {
        group(h, v, g);
    }
    h.push_str("</section>\n");
}

fn group(h: &mut String, v: &View, g: &GroupView) {
    let w = v.words;
    let _ = writeln!(
        h,
        "<article class=\"group\" id=\"{}\" aria-labelledby=\"{}-t\">\n<div class=\"meta\"><span class=\"tag sev-tag s-{}\">{}</span><span class=\"tag\">{}</span><span class=\"tag\"><i class=\"sq c-{}\"></i>{}</span><span class=\"tag\">{}</span>{}</div>\n<h3 id=\"{}-t\">{}</h3>",
        g.anchor,
        g.anchor,
        g.severity,
        esc(g.severity_label),
        esc(&g.rule_id),
        g.category,
        esc(g.category_label),
        esc(&g.count_label),
        if g.autofix {
            format!("<span class=\"tag ok\">{}</span>", esc(w.autofix))
        } else {
            String::new()
        },
        g.anchor,
        esc(&g.title),
    );
    let _ = writeln!(
        h,
        "<div class=\"three\">\n<div><h4>{}</h4><p>{}</p></div>\n<div><h4>{}</h4><p>{}</p></div>\n<div><h4>{}</h4><p>{}</p></div>\n</div>",
        esc(w.what),
        rich(&g.explain),
        esc(w.attack),
        rich(&g.attack),
        esc(w.fix),
        rich(&g.fix),
    );

    let _ = writeln!(
        h,
        "<h4 class=\"where\">{} · {}</h4>",
        esc(w.where_),
        esc(&g.count_label)
    );
    for loc in &g.locations {
        h.push_str("<figure class=\"pane\">\n<figcaption>");
        let _ = write!(
            h,
            "<span class=\"path\">{}</span><span class=\"pm\">",
            esc(&loc.at)
        );
        if loc.client_exposed {
            let _ = write!(h, "<span class=\"warn\">{}</span> · ", esc(w.browser));
        }
        let _ = writeln!(h, "{}</span></figcaption>", esc(loc.confidence));
        if !loc.detail.is_empty() {
            let _ = writeln!(h, "<p class=\"detail\">{}</p>", rich(&loc.detail));
        }
        if !loc.snippet.is_empty() {
            code(h, &loc.snippet);
        }
        if let Some(e) = &loc.evidence {
            let _ = writeln!(
                h,
                "<div class=\"proof\"><h4>{}</h4><p>{}</p></div>",
                esc(w.proof),
                rich(e)
            );
        }
        if !loc.why.is_empty() {
            let _ = write!(
                h,
                "<div class=\"proof why\"><h4>{}</h4><ul>",
                esc(w.why_found)
            );
            for line in &loc.why {
                let _ = write!(h, "<li>{}</li>", rich(line));
            }
            h.push_str("</ul></div>\n");
        }
        h.push_str("</figure>\n");
    }
    if !g.references.is_empty() {
        let _ = write!(h, "<p class=\"refs\"><span>{}</span>", esc(w.refs));
        for r in &g.references {
            if r.link {
                let _ = write!(
                    h,
                    "<a href=\"{}\" rel=\"noopener noreferrer\">{}</a>",
                    esc(&r.url),
                    esc(&r.label)
                );
            } else {
                let _ = write!(h, "<code>{}</code>", esc(&r.label));
            }
        }
        h.push_str("</p>\n");
    }
    h.push_str("</article>\n");
}

fn code(h: &mut String, lines: &[CodeLine]) {
    let width = lines
        .iter()
        .map(|l| l.line)
        .max()
        .unwrap_or(0)
        .to_string()
        .len();
    h.push_str("<pre class=\"code\"><code>");
    for l in lines {
        let _ = write!(
            h,
            "<span class=\"ln{}\"><span class=\"no\">{:>width$}</span>{}</span>",
            if l.highlight { " hl" } else { "" },
            l.line,
            esc(&l.text),
        );
    }
    h.push_str("</code></pre>\n");
}

fn fixed(h: &mut String, v: &View) {
    if v.fixed.is_empty() {
        return;
    }
    let w = v.words;
    h.push_str("<section class=\"sec wrap\" aria-labelledby=\"fixed\">\n");
    section_head(h, "03", "fixed", w.fixed);
    let _ = write!(
        h,
        "<p class=\"note\">{}</p>\n<ul class=\"fixed\">",
        esc(w.fixed_note)
    );
    for f in &v.fixed {
        let _ = write!(
            h,
            "<li><svg class=\"check\" viewBox=\"0 0 16 16\" aria-hidden=\"true\" focusable=\"false\"><path d=\"M3 8.5l3 3 7-7\"/></svg><span class=\"rid\">{}</span><span class=\"t\">{}</span>",
            esc(&f.rule_id),
            esc(&f.title)
        );
        if let Some(file) = &f.file {
            let _ = write!(h, "<span class=\"path\">{}</span>", esc(file));
        }
        h.push_str("</li>");
    }
    h.push_str("</ul>\n</section>\n");
}

fn appendix(h: &mut String, v: &View) {
    let w = v.words;
    h.push_str("<section class=\"sec wrap\" aria-labelledby=\"appendix\">\n");
    section_head(
        h,
        if v.fixed.is_empty() { "03" } else { "04" },
        "appendix",
        w.appendix,
    );
    let _ = write!(
        h,
        "<h3 class=\"label\">{}</h3>\n<dl class=\"tech\">",
        esc(w.technical)
    );
    for r in &v.technical {
        let _ = write!(
            h,
            "<dt>{}</dt><dd{}>{}</dd>",
            esc(r.label),
            if r.mono { " class=\"mono\"" } else { "" },
            esc(&r.value)
        );
    }
    h.push_str("</dl>\n");
    if let Some(a) = &v.attestation {
        let _ = writeln!(
            h,
            "<h3 class=\"label\">{}</h3>\n<p class=\"note\">{}</p>\n<p class=\"hash\">{}</p>",
            esc(w.attestation),
            esc(w.attestation_note),
            esc(a)
        );
    }
    if !v.skipped.is_empty() {
        let _ = write!(
            h,
            "<h3 class=\"label\">{}</h3>\n<p class=\"note\">{}</p>\n<ul class=\"skipped\">",
            esc(w.skipped),
            esc(w.skipped_note)
        );
        for s in &v.skipped {
            let _ = write!(
                h,
                "<li><span class=\"path\">{}</span><span>{}</span></li>",
                esc(&s.path),
                esc(s.reason)
            );
        }
        h.push_str("</ul>\n");
    }
    if !v.hidden.is_empty() {
        let _ = write!(
            h,
            "<h3 class=\"label\">{}</h3>\n<p class=\"note\">{}</p>\n<ul class=\"skipped\">",
            esc(w.hidden),
            esc(w.hidden_note)
        );
        for x in &v.hidden {
            let _ = write!(
                h,
                "<li><span class=\"path\">{}</span><span>{} · {}</span></li>",
                esc(&x.what),
                esc(&x.count),
                esc(&x.why)
            );
        }
        h.push_str("</ul>\n");
    }
    if !v.notices.is_empty() {
        let _ = write!(
            h,
            "<h3 class=\"label\">{}</h3>\n<ul class=\"notices\">",
            esc(w.notices)
        );
        for n in &v.notices {
            let _ = write!(h, "<li class=\"note\">{}</li>", esc(n));
        }
        h.push_str("</ul>\n");
    }
    if v.groups.is_empty() && !v.empty && v.hidden_total == 0 && v.notices.is_empty() {
        let _ = writeln!(h, "<p class=\"note\">{}</p>", esc(w.clean_note));
    }
    h.push_str("</section>\n");
}

fn footer(h: &mut String, v: &View) {
    let _ = writeln!(
        h,
        "<footer class=\"foot\"><div class=\"wrap foot-in\"><span>{} {}</span><span>lockpick.report.v1</span></div></footer>",
        esc(v.words.generated),
        esc(&v.tool)
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_everything_that_matters() {
        assert_eq!(
            esc("<img src=x onerror='a'>&\""),
            "&lt;img src=x onerror=&#39;a&#39;&gt;&amp;&quot;"
        );
    }

    #[test]
    fn print_uses_the_light_theme() {
        let p = print_tokens();
        assert!(p.starts_with("@media print"));
        assert!(p.contains("--bg: #fafaf9"));
    }

    #[test]
    fn score_cells() {
        let count = |s: &str| s.matches("class=\"on\"").count();
        assert_eq!(count(&cells(0)), 0);
        assert_eq!(count(&cells(28)), 6);
        assert_eq!(count(&cells(100)), 20);
    }
}
