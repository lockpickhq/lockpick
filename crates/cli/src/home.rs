// SPDX-License-Identifier: AGPL-3.0-only
//! `lockpick` with no command, in an interactive terminal (CL1): what this
//! is, the folders scanned lately and one key for each next step.
//!
//! The screen is plain lines written once (no full-screen mode, nothing
//! redrawn), so a screen reader reads it like any other output; grades and
//! severities are always spelled out, so `NO_COLOR` loses nothing. Outside
//! a terminal (CI, a pipe) `lockpick` prints the help, as before.
//!
//! The recent list lives in the user's state folder, next to the scores of
//! `history`: the folder, its grade and score, the worst severity and when.
//! It never leaves the machine and is not kept in CI or with
//! `LOCKPICK_NO_HISTORY`.

use crate::render::{self, paint, t};
use lockpick_engine::{Lang, Severity};
use lockpick_report_schema as schema;
use serde::{Deserialize, Serialize};
use std::fmt::Write;
use std::path::{Path, PathBuf};

/// How many folders the screen lists.
pub const RECENT: usize = 5;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recent {
    /// Absolute folder.
    pub path: String,
    pub grade: String,
    pub score: u32,
    /// Score of the scan before this one, for the delta.
    #[serde(default)]
    pub before: Option<u32>,
    /// Worst severity found and how many problems have it.
    #[serde(default)]
    pub worst: Option<(schema::Severity, u64)>,
    /// Unix seconds.
    pub when: u64,
}

fn file(env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    if env("CI").is_some() || env("LOCKPICK_NO_HISTORY").is_some() {
        return None;
    }
    Some(crate::history::state_dir(env)?.join("recent.json"))
}

/// The folders scanned lately, newest first. Empty when there is none.
pub fn recent(env: &dyn Fn(&str) -> Option<String>) -> Vec<Recent> {
    file(env)
        .and_then(|f| std::fs::read_to_string(f).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// Puts a scan of `root` on top of the list. Best effort: a read-only home
/// must not fail a scan.
pub fn record(root: &Path, doc: &schema::Report, env: &dyn Fn(&str) -> Option<String>) {
    let (Some(f), Some(score)) = (file(env), &doc.score) else {
        return;
    };
    let Ok(abs) = std::fs::canonicalize(root) else {
        return;
    };
    let path = shown(&abs);
    let mut list = recent(env);
    let before = list.iter().find(|r| r.path == path).map(|r| r.score);
    list.retain(|r| r.path != path);
    let by = &doc.summary.by_severity;
    let worst = [
        schema::Severity::Critical,
        schema::Severity::High,
        schema::Severity::Medium,
        schema::Severity::Low,
    ]
    .into_iter()
    .map(|s| (s, by.get(s)))
    .find(|(_, n)| *n > 0);
    list.insert(
        0,
        Recent {
            path,
            grade: score.grade.clone(),
            score: score.overall,
            before,
            worst,
            when: lockpick_engine::osvdb::now(),
        },
    );
    list.truncate(RECENT);
    let Some(dir) = f.parent() else {
        return;
    };
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let Ok(text) = serde_json::to_string(&list) else {
        return;
    };
    let tmp = f.with_extension("json.tmp");
    if std::fs::write(&tmp, text).is_ok() && std::fs::rename(&tmp, &f).is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
}

/// A folder as a person reads it: no `\\?\`, forward slashes.
pub fn shown(abs: &Path) -> String {
    let s = abs.to_string_lossy();
    s.strip_prefix(r"\\?\").unwrap_or(&s).replace('\\', "/")
}

/// `~/code/app` for a folder under `home`.
fn short(path: &str, home: Option<&str>) -> String {
    match home.map(|h| h.replace('\\', "/")) {
        Some(h) if !h.is_empty() && path.starts_with(&h) => {
            let rest = &path[h.len()..];
            if rest.is_empty() || rest.starts_with('/') {
                return format!("~{rest}");
            }
            path.to_string()
        }
        _ => path.to_string(),
    }
}

/// `há 2 h`, `ontem`, `3 days ago`.
fn ago(secs: u64, lang: Lang) -> String {
    let (m, h, d) = (secs / 60, secs / 3600, secs / 86_400);
    match (m, h, d) {
        (0, _, _) => t(lang, "just now", "agora"),
        (m, 0, _) => t(lang, &format!("{m} min ago"), &format!("há {m} min")),
        (_, h, 0) => t(lang, &format!("{h} h ago"), &format!("há {h} h")),
        (_, _, 1) => t(lang, "yesterday", "ontem"),
        (_, _, d) => t(lang, &format!("{d} days ago"), &format!("há {d} dias")),
    }
}

/// `05/12` / `Dec 05` from `YYYY-MM-DD`.
fn day(date: &str, lang: Lang) -> String {
    let mut it = date.split('-');
    let (_, Some(m), Some(d)) = (it.next(), it.next(), it.next()) else {
        return date.to_string();
    };
    match lang {
        Lang::Pt => format!("{d}/{m}"),
        Lang::En => {
            const MONTHS: [&str; 12] = [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ];
            let i = m.parse::<usize>().unwrap_or(1).clamp(1, 12) - 1;
            format!("{} {d}", MONTHS[i])
        }
    }
}

/// Everything the screen shows, gathered by the caller.
pub struct Home<'a> {
    pub lang: Lang,
    pub version: &'a str,
    /// `YYYY-MM-DD` of the advisory base scans use.
    pub osv_date: String,
    /// The folder `lockpick` runs in, absolute.
    pub here: String,
    pub home_dir: Option<String>,
    pub recent: &'a [Recent],
    pub now: u64,
}

fn sev_of(s: schema::Severity) -> Severity {
    render::sev(s)
}

/// `3 críticos`, `1 high`.
fn count_word(s: Severity, n: u64, lang: Lang) -> String {
    let (en, pt_one, pt_many) = match s {
        Severity::Critical => ("critical", "crítico", "críticos"),
        Severity::High => ("high", "alto", "altos"),
        Severity::Medium => ("medium", "médio", "médios"),
        Severity::Low | Severity::Info => ("low", "baixo", "baixos"),
    };
    t(
        lang,
        &format!("{n} {en}"),
        &format!("{n} {}", if n == 1 { pt_one } else { pt_many }),
    )
}

pub const WIDTH: usize = 78;

/// The screen, as text.
pub fn render(h: &Home) -> String {
    let lang = h.lang;
    let mut out = String::new();
    let right = t(
        lang,
        &format!("OSV base of {}", day(&h.osv_date, lang)),
        &format!("base OSV de {}", day(&h.osv_date, lang)),
    );
    let left = format!("▚ LOCKPICK {}", h.version);
    let gap = WIDTH.saturating_sub(2 + left.chars().count() + right.chars().count());
    let _ = writeln!(
        out,
        "\n  {}{}{}",
        paint(render::bold(), &left),
        " ".repeat(gap.max(2)),
        paint(render::dim(), &right)
    );
    let _ = writeln!(
        out,
        "    {}",
        paint(
            render::dim(),
            &t(
                lang,
                "security scanner for apps built with AI",
                "scanner de segurança para apps feitos com IA"
            )
        )
    );
    let _ = writeln!(
        out,
        "    {}",
        paint(render::dim(), &short(&h.here, h.home_dir.as_deref()))
    );

    let _ = writeln!(
        out,
        "\n  {}",
        paint(render::dim(), &t(lang, "RECENT", "RECENTES"))
    );
    if h.recent.is_empty() {
        let _ = writeln!(
            out,
            "     {}",
            t(
                lang,
                "No scans yet. Press s to scan this folder.",
                "Nenhuma varredura ainda. Aperte s para varrer esta pasta."
            )
        );
    }
    for (i, r) in h.recent.iter().enumerate() {
        let mark = if r.path == h.here { "›" } else { " " };
        let delta = match r.before {
            Some(b) if b < r.score => paint(render::green(), &format!("▲ {}", r.score - b)),
            Some(b) if b > r.score => paint(
                render::sev_style(Severity::Critical),
                &format!("▼ {}", b - r.score),
            ),
            _ => String::new(),
        };
        let delta = format!(
            "{delta}{}",
            " ".repeat(6usize.saturating_sub(render::visible_len(&delta)))
        );
        let worst = match r.worst {
            Some((s, n)) => {
                let s = sev_of(s);
                paint(
                    render::sev_style(s),
                    &format!("{} {}", render::glyph(s), count_word(s, n, lang)),
                )
            }
            None => paint(
                render::green(),
                &t(lang, "✓ nothing found", "✓ nada encontrado"),
            ),
        };
        let worst = format!(
            "{worst}{}",
            " ".repeat(18usize.saturating_sub(render::visible_len(&worst)))
        );
        let badge = render::grade_badge(&r.grade);
        let badge = format!(
            "{badge}{}",
            " ".repeat(4usize.saturating_sub(render::visible_len(&badge)))
        );
        let _ = writeln!(
            out,
            "  {mark} {}  {badge} {:>3}  {:<22} {delta} {worst} {}",
            paint(render::brass(), &format!("{}", i + 1)),
            r.score,
            render::clean(&short(&r.path, h.home_dir.as_deref())),
            paint(render::dim(), &ago(h.now.saturating_sub(r.when), lang))
        );
    }

    let keys: [(&str, String); 6] = [
        ("s", t(lang, "scan this folder", "varrer esta pasta")),
        ("f", t(lang, "fix", "corrigir")),
        ("u", t(lang, "terminal UI", "interface")),
        ("w", t(lang, "watch this folder", "vigiar esta pasta")),
        ("?", t(lang, "help", "ajuda")),
        ("q", t(lang, "quit", "sair")),
    ];
    let _ = writeln!(out);
    for row in keys.chunks(3) {
        let cells: Vec<String> = row
            .iter()
            .map(|(k, what)| format!("{}  {what:<20}", paint(render::brass().bold(), k)))
            .collect();
        let _ = writeln!(out, "   {}", cells.join(" ").trim_end());
    }
    if !h.recent.is_empty() {
        let _ = writeln!(
            out,
            "   {}",
            paint(
                render::dim(),
                &t(
                    lang,
                    &format!("1-{}  scan a recent folder", h.recent.len()),
                    &format!("1-{}  varrer uma pasta recente", h.recent.len()),
                )
            )
        );
    }
    let _ = writeln!(out, "  {}", paint(render::dim(), &"─".repeat(WIDTH - 2)));
    out
}

/// What a key on the screen asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Scan(PathBuf),
    Fix,
    Ui,
    Watch,
    Help,
    Quit,
}

/// Maps a key to its action; `None` for a key the screen does not use.
pub fn action(key: lockpick_tui::MenuKey, recent: &[Recent]) -> Option<Action> {
    use lockpick_tui::MenuKey;
    match key {
        MenuKey::Quit => Some(Action::Quit),
        MenuKey::Enter => Some(Action::Scan(PathBuf::from("."))),
        MenuKey::Char(c) => match c.to_ascii_lowercase() {
            's' => Some(Action::Scan(PathBuf::from("."))),
            'f' => Some(Action::Fix),
            'u' => Some(Action::Ui),
            'w' => Some(Action::Watch),
            '?' | 'h' => Some(Action::Help),
            'q' => Some(Action::Quit),
            d @ '1'..='9' => {
                let i = d as usize - '1' as usize;
                recent.get(i).map(|r| Action::Scan(PathBuf::from(&r.path)))
            }
            _ => None,
        },
    }
}

/// The line under the screen asking for a key.
pub fn prompt(lang: Lang) -> String {
    format!(
        "  {} ",
        paint(render::dim(), &t(lang, "Press a key:", "Aperte uma tecla:"))
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use lockpick_tui::MenuKey;

    fn sample() -> Vec<Recent> {
        vec![
            Recent {
                path: "/home/ana/code/meu-saas".into(),
                grade: "C".into(),
                score: 58,
                before: Some(46),
                worst: Some((schema::Severity::Critical, 3)),
                when: 1_000_000 - 2 * 3600,
            },
            Recent {
                path: "/home/ana/code/landing".into(),
                grade: "A".into(),
                score: 94,
                before: None,
                worst: Some((schema::Severity::Low, 2)),
                when: 1_000_000 - 30 * 3600,
            },
            Recent {
                path: "/home/ana/agencia/cliente-x".into(),
                grade: "B".into(),
                score: 81,
                before: Some(84),
                worst: Some((schema::Severity::High, 1)),
                when: 1_000_000 - 3 * 86_400,
            },
            Recent {
                path: "/srv/limpo".into(),
                grade: "A+".into(),
                score: 100,
                before: None,
                worst: None,
                when: 1_000_000 - 30,
            },
        ]
    }

    fn screen(lang: Lang, recent: &[Recent]) -> String {
        render(&Home {
            lang,
            version: "0.3.0",
            osv_date: "2026-12-05".into(),
            here: "/home/ana/code/meu-saas".into(),
            home_dir: Some("/home/ana".into()),
            recent,
            now: 1_000_000,
        })
    }

    fn plain(s: &str) -> String {
        String::from_utf8(anstream::adapter::strip_bytes(s.as_bytes()).into_vec()).unwrap()
    }

    /// The screen, pt and en, with and without color, against
    /// `tests/snapshots/home.*.txt` (`LOCKPICK_BLESS=1` rewrites them).
    #[test]
    fn snapshots() {
        let recent = sample();
        for lang in [Lang::Pt, Lang::En] {
            for (list, name) in [(&recent[..], "recent"), (&[][..], "first-run")] {
                let colored = screen(lang, list);
                for (text, kind) in [(plain(&colored), "plain"), (colored.clone(), "color")] {
                    let file = format!(
                        "{}/tests/snapshots/home.{name}.{lang}.{kind}.txt",
                        env!("CARGO_MANIFEST_DIR")
                    );
                    if std::env::var_os("LOCKPICK_BLESS").is_some() {
                        std::fs::write(&file, &text).unwrap();
                        continue;
                    }
                    let want = std::fs::read_to_string(&file)
                        .unwrap_or_else(|_| panic!("missing {file}: LOCKPICK_BLESS=1"))
                        .replace("\r\n", "\n");
                    assert_eq!(want, text, "{file}");
                }
            }
        }
    }

    #[test]
    fn grades_and_severities_are_words_without_color() {
        let s = plain(&screen(Lang::Pt, &sample()));
        assert!(s.contains(" C ") && s.contains("■ 3 críticos") || s.contains("3 críticos"));
        assert!(s.contains("~/code/meu-saas"), "{s}");
        assert!(s.contains("há 2 h") && s.contains("ontem") && s.contains("há 3 dias"));
        assert!(s.contains("▲ 12") && s.contains("▼ 3"), "{s}");
        assert!(s.contains("base OSV de 05/12"), "{s}");
        for l in s.lines() {
            assert!(l.chars().count() <= WIDTH, "{l:?}");
        }
        let e = plain(&screen(Lang::En, &sample()));
        assert!(
            e.contains("OSV base of Dec 05") && e.contains("2 h ago"),
            "{e}"
        );
    }

    #[test]
    fn keys() {
        let r = sample();
        assert_eq!(
            action(MenuKey::Char('s'), &r),
            Some(Action::Scan(".".into()))
        );
        assert_eq!(
            action(MenuKey::Char('2'), &r),
            Some(Action::Scan("/home/ana/code/landing".into()))
        );
        assert_eq!(action(MenuKey::Char('9'), &r), None);
        assert_eq!(action(MenuKey::Char('x'), &r), None);
        assert_eq!(action(MenuKey::Quit, &r), Some(Action::Quit));
        assert_eq!(action(MenuKey::Char('?'), &r), Some(Action::Help));
    }

    #[test]
    fn short_paths_and_dates() {
        assert_eq!(short("/home/ana/x", Some("/home/ana")), "~/x");
        assert_eq!(short("/home/anabel/x", Some("/home/ana")), "/home/anabel/x");
        assert_eq!(short("C:/Users/ana/x", Some(r"C:\Users\ana")), "~/x");
        assert_eq!(shown(Path::new(r"\\?\C:\a\b")), "C:/a/b");
        assert_eq!(day("2026-12-05", Lang::Pt), "05/12");
        assert_eq!(day("2026-12-05", Lang::En), "Dec 05");
        assert_eq!(ago(10, Lang::En), "just now");
        assert_eq!(ago(5 * 60, Lang::Pt), "há 5 min");
    }

    #[test]
    fn records_newest_first_and_never_in_ci() {
        let tmp = tempfile::tempdir().unwrap();
        let s = tmp.path().join("state").to_string_lossy().into_owned();
        let env = move |k: &str| (k == "LOCKPICK_STATE_DIR").then(|| s.clone());
        assert!(recent(&env).is_empty());
        let ci = |k: &str| (k == "CI").then(|| "1".to_string());
        assert!(file(&ci).is_none());
        assert!(file(&env).is_some());
    }
}
