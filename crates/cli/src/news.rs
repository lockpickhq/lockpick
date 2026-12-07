// SPDX-License-Identifier: AGPL-3.0-only
//! What is new in this version (CL9): `lockpick news`, and one line on
//! stderr the first time lockpick runs after an update.
//!
//! The last version seen is kept in `last-version` in the user's config
//! folder (`LOCKPICK_CONFIG_DIR`, else `$XDG_CONFIG_HOME/lockpick`,
//! `~/.config/lockpick`, or `%APPDATA%\lockpick` on Windows). The line never
//! shows in CI, outside a terminal or with machine output (`--json`,
//! `--sarif`, ...), and only once.

use crate::render::{self, paint, t};
use lockpick_engine::Lang;
use std::fmt::Write;
use std::path::{Path, PathBuf};

/// The release the news below are about.
pub const NEWS_FOR: &str = "0.3";

/// One item of the news: a headline and how to try it.
struct Item {
    en: &'static str,
    pt: &'static str,
    try_it: &'static str,
}

const ITEMS: &[Item] = &[
    Item {
        en: "Start screen: `lockpick` alone shows your recent folders and one key per next step.",
        pt: "Tela inicial: `lockpick` sozinho mostra as pastas recentes e uma tecla para cada próximo passo.",
        try_it: "lockpick",
    },
    Item {
        en: "Fix everything: every verified fix in one command, reviewed file by file, with the grade it leads to.",
        pt: "Corrigir tudo: todas as correções verificadas num comando, revisadas arquivo por arquivo, com a nota prevista.",
        try_it: "lockpick fix --all",
    },
    Item {
        en: "Attack path: how an attacker gets from the outside to your data, step by step, and where to break it.",
        pt: "Caminho do invasor: como alguém de fora chega aos seus dados, passo a passo, e onde quebrar.",
        try_it: "lockpick ui",
    },
    Item {
        en: "Scan steps and score cards: what runs, how long it takes, and each category with its worst problem in words.",
        pt: "Etapas e cartões de nota: o que roda, quanto leva, e cada categoria com o pior problema por escrito.",
        try_it: "lockpick scan",
    },
    Item {
        en: "Explain a rule: what it means, the attack, the fix and the rule's page.",
        pt: "Explicar uma regra: o que é, o ataque, a correção e a página da regra.",
        try_it: "lockpick explain LP-SUPA-001",
    },
];

/// `lockpick news`.
pub fn render(lang: Lang) -> String {
    let mut out = String::new();
    render::brand_line(
        &mut out,
        lang,
        &t(
            lang,
            &format!("new in {NEWS_FOR}"),
            &format!("novo na {NEWS_FOR}"),
        ),
    );
    let _ = writeln!(out);
    for item in ITEMS {
        let text = t(lang, item.en, item.pt);
        let body = render::wrap(&text, 4, anstyle::Style::new());
        let mut lines = body.lines();
        let _ = writeln!(
            out,
            "  {} {}",
            paint(render::brass(), "•"),
            lines.next().unwrap_or("").trim_start()
        );
        for l in lines {
            let _ = writeln!(out, "{l}");
        }
        let _ = writeln!(out, "    {}", paint(render::brass(), item.try_it));
    }
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "  {}",
        paint(
            render::dim(),
            &t(
                lang,
                "Everything: https://getlockpick.com/changelog",
                "Tudo: https://getlockpick.com/changelog"
            )
        )
    );
    let _ = writeln!(out);
    out
}

/// The one line shown after an update.
pub fn notice(lang: Lang) -> String {
    format!(
        "  {} {}  {}\n",
        paint(
            render::brass().bold(),
            &t(
                lang,
                &format!("new in {NEWS_FOR}"),
                &format!("novo na {NEWS_FOR}")
            )
        ),
        t(
            lang,
            "start screen, fix everything, attack paths",
            "tela inicial, corrigir tudo, caminho do invasor"
        ),
        paint(render::dim(), "→ lockpick news")
    )
}

/// `0.3` of `0.3.1`.
fn minor(v: &str) -> Option<(u32, u32)> {
    let mut it = v.trim().split('.');
    Some((it.next()?.parse().ok()?, it.next()?.parse().ok()?))
}

/// Whether to show the line, from the version seen last (`None`: no file)
/// and whether lockpick was used before (state from an older version).
pub fn due(last_seen: Option<&str>, used_before: bool, current: &str) -> bool {
    let (Some(now), Some(news)) = (minor(current), minor(NEWS_FOR)) else {
        return false;
    };
    if now != news {
        return false;
    }
    match last_seen.map(minor) {
        Some(Some(seen)) => seen < now,
        // An unreadable file: say nothing, it is rewritten below.
        Some(None) => false,
        // No file: an update from a version that did not keep one, or a
        // fresh install (nothing to announce).
        None => used_before,
    }
}

pub fn config_dir(env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    if let Some(d) = env("LOCKPICK_CONFIG_DIR") {
        return Some(PathBuf::from(d));
    }
    let base = if cfg!(windows) {
        PathBuf::from(env("APPDATA")?)
    } else {
        env("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| env("HOME").map(|h| PathBuf::from(h).join(".config")))?
    };
    Some(base.join("lockpick"))
}

/// Checks and records the version; returns the line to show, if any.
/// Best effort: a read-only config folder shows nothing and fails nothing.
pub fn check(env: &dyn Fn(&str) -> Option<String>, lang: Lang) -> Option<String> {
    if env("CI").is_some() || env("LOCKPICK_NO_NEWS").is_some() {
        return None;
    }
    let dir = config_dir(env)?;
    let file = dir.join("last-version");
    let seen = std::fs::read_to_string(&file).ok();
    let current = lockpick_engine::VERSION;
    if seen.as_deref().map(str::trim) == Some(current) {
        return None;
    }
    let used_before = crate::history::state_dir(env).is_some_and(|d| used(&d));
    let show = due(seen.as_deref(), used_before, current);
    if std::fs::create_dir_all(&dir).is_err() || std::fs::write(&file, current).is_err() {
        // Could not remember it: better never than on every run.
        return None;
    }
    show.then(|| notice(lang))
}

/// Whether an earlier lockpick left state behind.
fn used(state: &Path) -> bool {
    state.join("scores").is_dir()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_once_after_an_update_to_the_news_release() {
        assert!(due(Some("0.2.4"), false, "0.3.0"));
        assert!(due(Some("0.2.4\n"), true, "0.3.1"));
        assert!(!due(Some("0.3.0"), true, "0.3.1"), "same release");
        assert!(!due(Some("0.4.0"), true, "0.3.0"), "downgrade");
        assert!(!due(None, false, "0.3.0"), "fresh install");
        assert!(
            due(None, true, "0.3.0"),
            "update from 0.2, which kept no file"
        );
        assert!(!due(Some("garbage"), true, "0.3.0"));
        assert!(
            !due(Some("0.2.0"), true, "0.4.0"),
            "news are about 0.3 only"
        );
    }

    #[test]
    fn records_the_version_and_stays_quiet_in_ci() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = tmp.path().join("cfg");
        std::fs::create_dir_all(&cfg).unwrap();
        std::fs::write(cfg.join("last-version"), "0.2.0").unwrap();
        let c = cfg.to_string_lossy().into_owned();
        let env = move |k: &str| (k == "LOCKPICK_CONFIG_DIR").then(|| c.clone());
        let first = check(&env, Lang::En);
        let written = std::fs::read_to_string(cfg.join("last-version")).unwrap();
        assert_eq!(written, lockpick_engine::VERSION);
        assert_eq!(
            first.is_some(),
            due(Some("0.2.0"), false, lockpick_engine::VERSION)
        );
        assert_eq!(check(&env, Lang::En), None, "only once");

        std::fs::write(cfg.join("last-version"), "0.2.0").unwrap();
        let c = cfg.to_string_lossy().into_owned();
        let ci = move |k: &str| match k {
            "CI" => Some("true".into()),
            "LOCKPICK_CONFIG_DIR" => Some(c.clone()),
            _ => None,
        };
        assert_eq!(check(&ci, Lang::En), None);
        assert_eq!(
            std::fs::read_to_string(cfg.join("last-version")).unwrap(),
            "0.2.0",
            "CI leaves it alone"
        );
    }

    #[test]
    fn the_line_keeps_its_words_without_color() {
        for lang in [Lang::Pt, Lang::En] {
            let plain = String::from_utf8(
                anstream::adapter::strip_bytes(notice(lang).as_bytes()).into_vec(),
            )
            .unwrap();
            assert_eq!(plain.lines().count(), 1, "{plain}");
            assert!(plain.contains("lockpick news"), "{plain}");
        }
        let pt = String::from_utf8(
            anstream::adapter::strip_bytes(notice(Lang::Pt).as_bytes()).into_vec(),
        )
        .unwrap();
        assert_eq!(
            pt,
            "  novo na 0.3 tela inicial, corrigir tudo, caminho do invasor  → lockpick news\n"
        );
    }
}
