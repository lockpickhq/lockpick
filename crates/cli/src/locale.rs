// SPDX-License-Identifier: AGPL-3.0-only
//! Which language to talk in: `--lang`, then `LOCKPICK_LANG`, the POSIX
//! locale variables, and on Windows the user's display locale (C12: a
//! Windows terminal has no `LANG`, so pt-BR users used to get English).

use lockpick_engine::Lang;

/// The language from the environment, or `None` when nothing says.
pub fn from_env() -> Option<Lang> {
    for var in ["LOCKPICK_LANG", "LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(v) = std::env::var(var) {
            // "C" and "POSIX" say nothing about the language.
            if let Ok(l) = v.parse::<Lang>() {
                return Some(l);
            }
        }
    }
    system()
}

/// Resolves the language: an explicit choice wins, English is the fallback.
pub fn detect(flag: Option<Lang>) -> Lang {
    flag.or_else(from_env).unwrap_or(Lang::En)
}

#[cfg(windows)]
fn system() -> Option<Lang> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetUserDefaultLocaleName(name: *mut u16, len: i32) -> i32;
    }
    const LOCALE_NAME_MAX_LENGTH: usize = 85;
    let mut buf = [0u16; LOCALE_NAME_MAX_LENGTH];
    // SAFETY: the buffer is valid for `buf.len()` UTF-16 units and the call
    // writes at most that many, returning how many it wrote (0 on failure).
    let n = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
    let n = usize::try_from(n).ok()?.checked_sub(1)?; // drop the NUL
    String::from_utf16(buf.get(..n)?).ok()?.parse().ok()
}

#[cfg(not(windows))]
fn system() -> Option<Lang> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_choice_wins() {
        assert_eq!(detect(Some(Lang::Pt)), Lang::Pt);
        assert_eq!(detect(Some(Lang::En)), Lang::En);
    }

    #[test]
    fn locale_names_parse() {
        for (name, lang) in [
            ("pt_BR.UTF-8", Lang::Pt),
            ("pt-BR", Lang::Pt),
            ("pt_PT", Lang::Pt),
            ("en_US.UTF-8", Lang::En),
            ("en-GB", Lang::En),
        ] {
            assert_eq!(name.parse::<Lang>().ok(), Some(lang), "{name}");
        }
        assert!("C".parse::<Lang>().is_err());
        assert!("POSIX".parse::<Lang>().is_err());
    }
}
