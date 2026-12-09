// SPDX-License-Identifier: AGPL-3.0-only
//! The terminal theme of Lockpick, shared by the CLI and the TUI (CL4): the
//! color roles and glyphs of `packages/tokens` (`dist/ansi-v3.json`,
//! generated from `tokens-v3.json`), so the terminal, the desktop and the
//! site speak the same visual language. A test keeps these tables equal to
//! that file.
//!
//! Three depths, best first: truecolor (the same hex as the app, when the
//! terminal says it can), xterm-256, and the 16 basic colors. `NO_COLOR`
//! drops all of them and keeps the words and glyphs.
//!
//! Severity is always glyph + word + color: ■ critical, ◆ high, ▲ medium,
//! ● low, ○ info, ✓ ok. The glyphs have ASCII stand-ins for terminals that
//! cannot draw them.

use lockpick_engine::Severity;

/// What a color means; never only how it looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Fg,
    Dim,
    /// Keys, commands to type, the selection.
    Key,
    Critical,
    High,
    Medium,
    Low,
    Info,
    Ok,
    /// Removed lines in a diff.
    Del,
    /// Frames and rules: decoration, never text.
    Line,
}

impl Role {
    pub const ALL: [Role; 11] = [
        Role::Fg,
        Role::Dim,
        Role::Key,
        Role::Critical,
        Role::High,
        Role::Medium,
        Role::Low,
        Role::Info,
        Role::Ok,
        Role::Del,
        Role::Line,
    ];

    /// Its name in `ansi.json`.
    pub fn name(self) -> &'static str {
        match self {
            Role::Fg => "fg",
            Role::Dim => "dim",
            Role::Key => "key",
            Role::Critical => "critical",
            Role::High => "high",
            Role::Medium => "medium",
            Role::Low => "low",
            Role::Info => "info",
            Role::Ok => "ok",
            Role::Del => "del",
            Role::Line => "line",
        }
    }

    pub fn of(s: Severity) -> Role {
        match s {
            Severity::Critical => Role::Critical,
            Severity::High => Role::High,
            Severity::Medium => Role::Medium,
            Severity::Low => Role::Low,
            Severity::Info => Role::Info,
        }
    }
}

/// Which column of the palette a terminal gets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Palette {
    /// 256 colors on a dark background (the default).
    #[default]
    Dark,
    /// 256 colors on a light background.
    Light,
    /// The 16 basic colors, for terminals without 256.
    Basic,
}

impl Palette {
    /// `LOCKPICK_THEME` (`dark`, `light`, `16`), else `COLORFGBG` (set by
    /// many terminals: `15;0` is light text on dark), else `TERM=linux`
    /// (the 16-color console), else dark.
    pub fn detect(env: &dyn Fn(&str) -> Option<String>) -> Palette {
        match env("LOCKPICK_THEME").as_deref().map(str::trim) {
            Some("light") => return Palette::Light,
            Some("dark") => return Palette::Dark,
            Some("16") | Some("basic") => return Palette::Basic,
            _ => {}
        }
        if env("TERM").as_deref() == Some("linux") {
            return Palette::Basic;
        }
        let bg = env("COLORFGBG").and_then(|v| {
            v.rsplit(';')
                .next()
                .and_then(|b| b.trim().parse::<u8>().ok())
        });
        match bg {
            // 7 (light gray) and 9-15 (bright) are light backgrounds.
            Some(7) | Some(9..=15) => Palette::Light,
            _ => Palette::Dark,
        }
    }

    /// The color index of `role` (0-255; 0-15 for [`Palette::Basic`]).
    pub fn index(self, role: Role) -> u8 {
        // dark, light, basic: as in packages/tokens/dist/ansi-v3.json.
        let (dark, light, basic) = match role {
            Role::Fg => (252, 235, 7),
            Role::Dim => (245, 241, 8),
            Role::Key => (105, 62, 12),
            Role::Critical => (203, 160, 9),
            Role::High => (208, 130, 3),
            Role::Medium => (179, 94, 11),
            Role::Low => (248, 242, 7),
            Role::Info => (116, 24, 14),
            Role::Ok => (77, 28, 10),
            Role::Del => (203, 160, 9),
            Role::Line => (241, 244, 8),
        };
        match self {
            Palette::Dark => dark,
            Palette::Light => light,
            Palette::Basic => basic,
        }
    }

    /// The truecolor value of `role` (`true-dark` / `true-light` in
    /// ansi-v3.json): the same hex as the desktop app and the site. `None`
    /// for [`Palette::Basic`].
    pub fn rgb(self, role: Role) -> Option<(u8, u8, u8)> {
        let (dark, light): (u32, u32) = match role {
            Role::Fg => (0xd7dae0, 0x1f2430),
            Role::Dim => (0x8b919d, 0x5c6370),
            Role::Key => (0x8f97ff, 0x3b43d6),
            Role::Critical => (0xff7a70, 0xb0261b),
            Role::High => (0xff9f45, 0x9a4600),
            Role::Medium => (0xe2b852, 0x765600),
            Role::Low => (0xa3a8b2, 0x575d69),
            Role::Info => (0x6cc3dc, 0x1a5f7c),
            Role::Ok => (0x4cd47f, 0x0d6b32),
            Role::Del => (0xff7a70, 0xb0261b),
            Role::Line => (0x5a6070, 0x6b7280),
        };
        let v = match self {
            Palette::Dark => dark,
            Palette::Light => light,
            Palette::Basic => return None,
        };
        Some(((v >> 16) as u8, (v >> 8) as u8, v as u8))
    }
}

/// Whether the terminal draws 24-bit color: `LOCKPICK_TRUECOLOR` (`0`/`1`)
/// wins; else `COLORTERM=truecolor|24bit` (the common convention) or
/// Windows Terminal (`WT_SESSION`), which always can. Never for the 16-color
/// palette.
pub fn truecolor(palette: Palette, env: &dyn Fn(&str) -> Option<String>) -> bool {
    if palette == Palette::Basic {
        return false;
    }
    match env("LOCKPICK_TRUECOLOR").as_deref().map(str::trim) {
        Some("0") | Some("never") => return false,
        Some("1") | Some("always") => return true,
        _ => {}
    }
    env("COLORTERM").is_some_and(|v| {
        let v = v.to_ascii_lowercase();
        v == "truecolor" || v == "24bit"
    }) || env("WT_SESSION").is_some()
}

/// A shape with a meaning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    Critical,
    High,
    Medium,
    Low,
    Info,
    Ok,
    BarFull,
    BarEmpty,
}

impl Glyph {
    pub const ALL: [Glyph; 8] = [
        Glyph::Critical,
        Glyph::High,
        Glyph::Medium,
        Glyph::Low,
        Glyph::Info,
        Glyph::Ok,
        Glyph::BarFull,
        Glyph::BarEmpty,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Glyph::Critical => "critical",
            Glyph::High => "high",
            Glyph::Medium => "medium",
            Glyph::Low => "low",
            Glyph::Info => "info",
            Glyph::Ok => "ok",
            Glyph::BarFull => "bar-full",
            Glyph::BarEmpty => "bar-empty",
        }
    }

    pub fn of(s: Severity) -> Glyph {
        match s {
            Severity::Critical => Glyph::Critical,
            Severity::High => Glyph::High,
            Severity::Medium => Glyph::Medium,
            Severity::Low => Glyph::Low,
            Severity::Info => Glyph::Info,
        }
    }

    /// The shape, or its ASCII stand-in.
    pub fn text(self, ascii: bool) -> &'static str {
        let (utf8, plain) = match self {
            Glyph::Critical => ("■", "#"),
            Glyph::High => ("◆", "*"),
            Glyph::Medium => ("▲", "^"),
            Glyph::Low => ("●", "o"),
            Glyph::Info => ("○", "."),
            Glyph::Ok => ("✓", "+"),
            Glyph::BarFull => ("█", "#"),
            Glyph::BarEmpty => ("░", "-"),
        };
        if ascii {
            plain
        } else {
            utf8
        }
    }
}

/// Whether to draw the ASCII stand-ins: `LOCKPICK_ASCII=1`.
pub fn ascii(env: &dyn Fn(&str) -> Option<String>) -> bool {
    env("LOCKPICK_ASCII").is_some_and(|v| v != "0")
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

    /// The tables above are `packages/tokens/dist/ansi-v3.json`; rebuild the
    /// tokens and update them together. (Skipped when the crate is built
    /// outside the repository.)
    #[test]
    fn same_as_the_design_tokens() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../packages/tokens/dist/ansi-v3.json"
        );
        let Ok(text) = std::fs::read_to_string(path) else {
            return;
        };
        let doc: serde_json::Value = serde_json::from_str(&text).unwrap();
        for role in Role::ALL {
            let r = &doc["roles"][role.name()];
            for (palette, key) in [
                (Palette::Dark, "dark"),
                (Palette::Light, "light"),
                (Palette::Basic, "basic"),
            ] {
                assert_eq!(
                    u64::from(palette.index(role)),
                    r[key].as_u64().unwrap_or(999),
                    "{} {key}",
                    role.name()
                );
            }
            for (palette, key) in [(Palette::Dark, "true-dark"), (Palette::Light, "true-light")] {
                let (red, green, blue) = palette.rgb(role).unwrap();
                assert_eq!(
                    format!("#{red:02x}{green:02x}{blue:02x}"),
                    r[key].as_str().unwrap_or("?"),
                    "{} {key}",
                    role.name()
                );
            }
            assert_eq!(Palette::Basic.rgb(role), None);
        }
        for g in Glyph::ALL {
            let j = &doc["glyphs"][g.name()];
            assert_eq!(Some(g.text(false)), j["utf8"].as_str(), "{}", g.name());
            assert_eq!(Some(g.text(true)), j["ascii"].as_str(), "{}", g.name());
        }
    }

    #[test]
    fn palette_from_the_environment() {
        assert_eq!(Palette::detect(&env_of(&[])), Palette::Dark);
        assert_eq!(
            Palette::detect(&env_of(&[("LOCKPICK_THEME", "light")])),
            Palette::Light
        );
        assert_eq!(
            Palette::detect(&env_of(&[("LOCKPICK_THEME", "16")])),
            Palette::Basic
        );
        assert_eq!(
            Palette::detect(&env_of(&[("COLORFGBG", "0;15")])),
            Palette::Light
        );
        assert_eq!(
            Palette::detect(&env_of(&[("COLORFGBG", "15;default;0")])),
            Palette::Dark
        );
        assert_eq!(
            Palette::detect(&env_of(&[("TERM", "linux")])),
            Palette::Basic
        );
        assert!(ascii(&env_of(&[("LOCKPICK_ASCII", "1")])));
        assert!(!truecolor(Palette::Dark, &env_of(&[])));
        assert!(truecolor(
            Palette::Dark,
            &env_of(&[("COLORTERM", "truecolor")])
        ));
        assert!(truecolor(Palette::Light, &env_of(&[("WT_SESSION", "x")])));
        assert!(!truecolor(
            Palette::Basic,
            &env_of(&[("COLORTERM", "24bit")])
        ));
        assert!(!truecolor(
            Palette::Dark,
            &env_of(&[("COLORTERM", "truecolor"), ("LOCKPICK_TRUECOLOR", "0")])
        ));
        assert!(!ascii(&env_of(&[("LOCKPICK_ASCII", "0")])));
    }

    #[test]
    fn every_severity_has_its_own_shape() {
        let shapes: std::collections::BTreeSet<&str> = Severity::ALL_DESC
            .iter()
            .map(|s| Glyph::of(*s).text(false))
            .collect();
        assert_eq!(shapes.len(), Severity::ALL_DESC.len());
    }
}
