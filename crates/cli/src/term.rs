// SPDX-License-Identifier: AGPL-3.0-only
//! What the terminal can do: OSC 8 hyperlinks for `file:line` (C1), so a
//! click opens the finding in the editor.
//!
//! The link target is built here, from the scanned root and a relative path
//! the engine produced; every byte outside a small safe set is
//! percent-encoded, so nothing from the project can end the escape sequence
//! early or smuggle another one in (the visible text goes through
//! `render::clean` like all project text).

use std::path::{Path, PathBuf};

/// How `file:line` links are written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Links {
    Off,
    /// `{path}`, `{line}` and `{col}` are replaced; `{path}` is absolute,
    /// with `/` separators and percent-encoded.
    Template(String),
}

/// Editors that register a URL scheme for "open this file at this line".
fn editor_template(name: &str) -> Option<String> {
    let t = match name.to_ascii_lowercase().as_str() {
        "vscode" | "code" => "vscode://file{path}:{line}:{col}",
        "vscode-insiders" => "vscode-insiders://file{path}:{line}:{col}",
        "cursor" => "cursor://file{path}:{line}:{col}",
        "windsurf" => "windsurf://file{path}:{line}:{col}",
        "zed" => "zed://file{path}:{line}:{col}",
        "idea" | "jetbrains" => "idea://open?file={path}&line={line}",
        "file" => "file://{path}",
        custom if custom.contains("{path}") => return Some(name.to_string()),
        _ => return None,
    };
    Some(t.to_string())
}

/// Terminals known to render OSC 8 links.
fn terminal_supports_links(env: &dyn Fn(&str) -> Option<String>) -> bool {
    if env("WT_SESSION").is_some()
        || env("KITTY_WINDOW_ID").is_some()
        || env("WEZTERM_EXECUTABLE").is_some()
        || env("KONSOLE_VERSION").is_some()
    {
        return true;
    }
    if let Some(p) = env("TERM_PROGRAM") {
        if matches!(
            p.as_str(),
            "iTerm.app" | "vscode" | "WezTerm" | "ghostty" | "Hyper" | "Tabby" | "rio"
        ) {
            return true;
        }
    }
    if env("VTE_VERSION")
        .and_then(|v| v.parse::<u32>().ok())
        .is_some_and(|v| v >= 5000)
    {
        return true;
    }
    env("TERM").is_some_and(|t| {
        t.contains("kitty") || t.contains("alacritty") || t.contains("ghostty") || t == "foot"
    })
}

/// Decides how to link, from `LOCKPICK_HYPERLINKS` (`0`/`1`),
/// `LOCKPICK_EDITOR` (an editor name or a template) and the terminal.
/// `colors` is whether styled output goes to a terminal at all.
pub fn links(colors: bool, env: &dyn Fn(&str) -> Option<String>) -> Links {
    let forced = env("LOCKPICK_HYPERLINKS");
    match forced.as_deref() {
        Some("0") | Some("never") => return Links::Off,
        Some("1") | Some("always") => {}
        _ => {
            if !colors || env("CI").is_some() || !terminal_supports_links(env) {
                return Links::Off;
            }
        }
    }
    let editor = env("LOCKPICK_EDITOR").and_then(|e| editor_template(&e));
    let default = if env("TERM_PROGRAM").as_deref() == Some("vscode") {
        // The integrated terminal of VS Code and its forks: open in the editor.
        editor_template("vscode")
    } else {
        editor_template("file")
    };
    match editor.or(default) {
        Some(t) => Links::Template(t),
        None => Links::Off,
    }
}

/// `C:\a b\x` (or `\\?\C:\a b\x`) -> `/C:/a%20b/x`; `/home/x` stays.
pub fn url_path(abs: &Path) -> String {
    let s = abs.to_string_lossy();
    let s = s.strip_prefix(r"\\?\").unwrap_or(&s);
    let s = s.replace('\\', "/");
    let s = if s.starts_with('/') {
        s
    } else {
        format!("/{s}")
    };
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"/-._~:@!$&'()*+,;=".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Wraps `text` (already cleaned and styled) in an OSC 8 link to
/// `root/rel` at `line:col`.
pub fn link(links: &Links, root: &Path, rel: &str, line: usize, col: usize, text: &str) -> String {
    let Links::Template(t) = links else {
        return text.to_string();
    };
    let abs: PathBuf = root.join(rel);
    let url = t
        .replace("{path}", &url_path(&abs))
        .replace("{line}", &line.to_string())
        .replace("{col}", &col.max(1).to_string());
    // A template from the environment could hold control characters too.
    if url.chars().any(|c| c.is_control()) {
        return text.to_string();
    }
    format!("\x1b]8;;{url}\x1b\\{text}\x1b]8;;\x1b\\")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env_of(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let v: Vec<(String, String)> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        move |k| v.iter().find(|(a, _)| a == k).map(|(_, b)| b.clone())
    }

    #[test]
    fn only_capable_terminals_get_links() {
        assert_eq!(links(true, &env_of(&[])), Links::Off);
        assert_eq!(links(false, &env_of(&[("WT_SESSION", "x")])), Links::Off);
        assert_eq!(
            links(true, &env_of(&[("WT_SESSION", "x"), ("CI", "true")])),
            Links::Off
        );
        assert_eq!(
            links(true, &env_of(&[("WT_SESSION", "x")])),
            Links::Template("file://{path}".into())
        );
        assert_eq!(
            links(true, &env_of(&[("TERM_PROGRAM", "vscode")])),
            Links::Template("vscode://file{path}:{line}:{col}".into())
        );
        assert_eq!(
            links(
                false,
                &env_of(&[("LOCKPICK_HYPERLINKS", "1"), ("LOCKPICK_EDITOR", "cursor")])
            ),
            Links::Template("cursor://file{path}:{line}:{col}".into())
        );
        assert_eq!(
            links(
                true,
                &env_of(&[("WT_SESSION", "x"), ("LOCKPICK_HYPERLINKS", "0")])
            ),
            Links::Off
        );
    }

    #[test]
    fn urls_are_encoded_so_nothing_escapes() {
        assert_eq!(
            url_path(Path::new(r"\\?\C:\Users\ana\meu app\x.ts")),
            "/C:/Users/ana/meu%20app/x.ts"
        );
        assert_eq!(
            url_path(Path::new("/home/ana/ação.ts")),
            "/home/ana/a%C3%A7%C3%A3o.ts"
        );
        let hostile = "a\u{1b}]8;;evil\u{7}.ts";
        let l = link(
            &Links::Template("file://{path}".into()),
            Path::new("/p"),
            hostile,
            3,
            1,
            "a.ts:3",
        );
        let url = l.split('\u{1b}').nth(1).unwrap();
        assert!(!url.contains('\u{7}'), "{l:?}");
        assert_eq!(l.matches('\u{1b}').count(), 4, "{l:?}");
        // A template with a control character is ignored.
        let l = link(
            &Links::Template("x\u{7}{path}".into()),
            Path::new("/p"),
            "a",
            1,
            1,
            "t",
        );
        assert_eq!(l, "t");
    }
}
