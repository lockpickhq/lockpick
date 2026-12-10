// SPDX-License-Identifier: AGPL-3.0-only
//! The Markdown report (GitHub-flavored), for pull requests, issues and
//! chat. Text from the report is escaped so it can never become a link, an
//! image, HTML or a heading; code goes in fences longer than any run of
//! backticks inside it.

use std::fmt::Write as _;

use crate::model::{Rich, View};

/// Escapes text so Markdown and inline HTML read it literally.
pub fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            // `.`, `-`, `+` and `!` only mean something at the start of a
            // line or before `[`, and escaped text never starts a line.
            '\\' | '`' | '*' | '_' | '{' | '}' | '[' | ']' | '(' | ')' | '#' | '|' | '~' | '>' => {
                out.push('\\');
                out.push(c);
            }
            '<' => out.push_str("&lt;"),
            '&' => out.push_str("&amp;"),
            '\n' | '\r' => out.push(' '),
            _ => out.push(c),
        }
    }
    out
}

/// Inline code that survives any backticks inside it.
fn code(s: &str) -> String {
    let s = s.replace(['\n', '\r'], " ");
    let longest = longest_run(&s, '`');
    let fence = "`".repeat(longest + 1);
    let pad = if s.starts_with('`') || s.ends_with('`') || s.starts_with(' ') && s.ends_with(' ') {
        " "
    } else {
        ""
    };
    format!("{fence}{pad}{s}{pad}{fence}")
}

fn longest_run(s: &str, ch: char) -> usize {
    let (mut best, mut cur) = (0, 0);
    for c in s.chars() {
        if c == ch {
            cur += 1;
            best = best.max(cur);
        } else {
            cur = 0;
        }
    }
    best
}

fn rich(r: &Rich) -> String {
    r.iter()
        .map(|s| if s.code { code(&s.text) } else { esc(&s.text) })
        .collect()
}

pub fn render(v: &View) -> String {
    let w = v.words;
    let mut m = String::new();
    let title = v.project.as_deref().unwrap_or(w.report);
    let _ = writeln!(m, "# {}\n", esc(title));
    let mut sub = vec![esc(w.report)];
    if let Some(d) = &v.date {
        sub.push(esc(d));
    }
    sub.push(esc(&v.tool));
    let _ = writeln!(m, "{}\n", sub.join(" · "));
    if let Some(b) = &v.brand {
        let mut line = format!("{} **{}**", esc(w.prepared_by), esc(&b.agency));
        if let Some(c) = &b.client {
            let _ = write!(line, " {} **{}**", esc(w.prepared_for), esc(c));
        }
        let _ = writeln!(m, "{line}\n");
    }

    let _ = writeln!(m, "## {}\n", esc(w.summary));
    if let Some(s) = &v.score {
        let _ = writeln!(
            m,
            "**{}: {}{} · {}/100**\n",
            esc(w.overall),
            esc(&s.grade),
            s.note
                .as_ref()
                .map(|x| format!(" {}", esc(x)))
                .unwrap_or_default(),
            s.overall
        );
    }
    let _ = writeln!(m, "> {}\n", esc(&v.verdict));
    for l in &v.lines {
        let _ = writeln!(m, "- {}", esc(l));
    }
    if !v.lines.is_empty() {
        m.push('\n');
    }

    if !v.empty && v.total > 0 {
        let head: Vec<String> = v.severities.iter().map(|s| esc(s.label)).collect();
        let vals: Vec<String> = v.severities.iter().map(|s| s.count.to_string()).collect();
        let _ = writeln!(m, "| {} |", head.join(" | "));
        let _ = writeln!(m, "|{}", "---:|".repeat(head.len()));
        let _ = writeln!(m, "| {} |\n", vals.join(" | "));
    }

    if !v.categories.is_empty() {
        let _ = writeln!(m, "## {}\n", esc(w.categories));
        let _ = writeln!(m, "| | {} | | |", esc(w.score));
        m.push_str("|---|---:|:---:|---|\n");
        for c in &v.categories {
            let worst = match c.worst_label {
                Some(l) => format!("{} · {}", c.findings, esc(&l.to_lowercase())),
                None => esc(w.no_findings),
            };
            let _ = writeln!(
                m,
                "| {} | {} | {} | {} |",
                esc(c.label),
                c.score,
                esc(&c.grade),
                worst
            );
        }
        m.push('\n');
    }

    if !v.groups.is_empty() {
        let _ = writeln!(m, "## {}\n", esc(w.findings));
        for g in &v.groups {
            let _ = writeln!(m, "### {} · {}\n", esc(&g.title), code(&g.rule_id));
            let mut tags = vec![
                format!("**{}**", esc(g.severity_label)),
                esc(g.category_label),
                esc(&g.count_label),
            ];
            if g.autofix {
                tags.push(esc(w.autofix));
            }
            let _ = writeln!(m, "{}\n", tags.join(" · "));
            let _ = writeln!(m, "**{}.** {}\n", esc(w.what), rich(&g.explain));
            let _ = writeln!(m, "**{}.** {}\n", esc(w.attack), rich(&g.attack));
            let _ = writeln!(m, "**{}.** {}\n", esc(w.fix), rich(&g.fix));
            for loc in &g.locations {
                let mut line = format!("- {}", code(&loc.at));
                if !loc.detail.is_empty() {
                    let _ = write!(line, ": {}", rich(&loc.detail));
                }
                let _ = writeln!(m, "{line}");
                if !loc.snippet.is_empty() {
                    let body: Vec<String> = loc
                        .snippet
                        .iter()
                        .map(|l| {
                            format!(
                                "{}{:>4}  {}",
                                if l.highlight { ">" } else { " " },
                                l.line,
                                l.text
                            )
                        })
                        .collect();
                    let body = body.join("\n");
                    let fence = "`".repeat(longest_run(&body, '`').max(2) + 1);
                    let _ = writeln!(m, "\n  {fence}text");
                    for l in body.lines() {
                        let _ = writeln!(m, "  {l}");
                    }
                    let _ = writeln!(m, "  {fence}\n");
                }
                if let Some(e) = &loc.evidence {
                    let _ = writeln!(m, "  {}: {}\n", esc(w.proof), rich(e));
                }
                if !loc.why.is_empty() {
                    let _ = writeln!(m, "  {}\n", esc(w.why_found));
                    for line in &loc.why {
                        let _ = writeln!(m, "  - {}", rich(line));
                    }
                    m.push('\n');
                }
            }
            let links: Vec<String> = g
                .references
                .iter()
                .filter(|r| r.link)
                .map(|r| format!("<{}>", r.url.replace(['<', '>'], "")))
                .collect();
            if !links.is_empty() {
                let _ = writeln!(m, "\n{}: {}\n", esc(w.refs), links.join(" · "));
            } else {
                m.push('\n');
            }
        }
    }

    if !v.fixed.is_empty() {
        let _ = writeln!(m, "## {}\n", esc(w.fixed));
        for f in &v.fixed {
            let mut line = format!("- {} {}", code(&f.rule_id), esc(&f.title));
            if let Some(file) = &f.file {
                let _ = write!(line, " · {}", code(file));
            }
            let _ = writeln!(m, "{line}");
        }
        m.push('\n');
    }

    let _ = writeln!(m, "## {}\n", esc(w.technical));
    for r in &v.technical {
        let value = if r.mono {
            code(&r.value)
        } else {
            esc(&r.value)
        };
        let _ = writeln!(m, "- {}: {}", esc(r.label), value);
    }
    if let Some(a) = &v.attestation {
        let _ = writeln!(m, "- {}: {}", esc(w.attestation), code(a));
    }
    if !v.skipped.is_empty() {
        let _ = writeln!(m, "\n{}\n", esc(w.skipped));
        for s in &v.skipped {
            let _ = writeln!(m, "- {} ({})", code(&s.path), esc(s.reason));
        }
    }
    if !v.hidden.is_empty() {
        let _ = writeln!(m, "\n{}\n\n{}\n", esc(w.hidden), esc(w.hidden_note));
        for x in &v.hidden {
            let _ = writeln!(m, "- {} ({}) {}", code(&x.what), esc(&x.count), esc(&x.why));
        }
    }
    if !v.notices.is_empty() {
        let _ = writeln!(m, "\n{}\n", esc(w.notices));
        for n in &v.notices {
            let _ = writeln!(m, "- {}", esc(n));
        }
    }
    if v.groups.is_empty() && !v.empty && v.hidden_total == 0 && v.notices.is_empty() {
        let _ = writeln!(m, "\n{}", esc(w.clean_note));
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_never_becomes_markup() {
        assert_eq!(
            esc("[x](javascript:a) <b> # ![i](u)"),
            "\\[x\\]\\(javascript:a\\) &lt;b\\> \\# !\\[i\\]\\(u\\)"
        );
        assert_eq!(code("a`b"), "``a`b``");
        assert_eq!(code("`x`"), "`` `x` ``");
    }
}
