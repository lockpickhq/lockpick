// SPDX-License-Identifier: AGPL-3.0-only
//! Agency branding (D21): name, client, logo and accent color on the report.
//!
//! Everything here comes from the user (the desktop's "clients" screen), so it
//! is validated before it reaches a template: names are plain text with no
//! control characters, the color is exactly `#rrggbb`, and the logo is a
//! PNG, JPEG or SVG of bounded size whose bytes match its declared format.
//! The logo is never fetched from anywhere: the caller hands over the bytes.

use crate::Error;

/// Longest agency or client name, in characters.
pub const MAX_NAME: usize = 80;
/// Largest logo, in bytes.
pub const MAX_LOGO: usize = 512 * 1024;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Brand {
    /// The agency signing the report. Required.
    pub agency: String,
    /// The client the report is for.
    pub client: Option<String>,
    pub logo: Option<Logo>,
    /// `#rrggbb`. Marks the report (the top rule, the cover band, bars):
    /// never text, so any color keeps the text readable.
    pub accent: Option<String>,
    /// Leaves Lockpick's mark out of the header and the cover. The technical
    /// appendix still names the tool and version that produced the findings.
    pub white_label: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Logo {
    pub format: LogoFormat,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogoFormat {
    Png,
    Jpeg,
    Svg,
}

impl LogoFormat {
    pub fn mime(self) -> &'static str {
        match self {
            LogoFormat::Png => "image/png",
            LogoFormat::Jpeg => "image/jpeg",
            LogoFormat::Svg => "image/svg+xml",
        }
    }

    pub fn ext(self) -> &'static str {
        match self {
            LogoFormat::Png => "png",
            LogoFormat::Jpeg => "jpg",
            LogoFormat::Svg => "svg",
        }
    }
}

impl Logo {
    /// Detects the format from the bytes themselves.
    pub fn sniff(bytes: Vec<u8>) -> Result<Logo, Error> {
        let format = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            LogoFormat::Png
        } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
            LogoFormat::Jpeg
        } else if looks_like_svg(&bytes) {
            LogoFormat::Svg
        } else {
            return Err(Error::Brand("the logo must be a PNG, JPEG or SVG".into()));
        };
        let logo = Logo { format, bytes };
        logo.check()?;
        Ok(logo)
    }

    fn check(&self) -> Result<(), Error> {
        if self.bytes.len() > MAX_LOGO {
            return Err(Error::Brand(format!(
                "the logo has {} bytes; the limit is {MAX_LOGO}",
                self.bytes.len()
            )));
        }
        let ok = match self.format {
            LogoFormat::Png => self.bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
            LogoFormat::Jpeg => self.bytes.starts_with(&[0xFF, 0xD8, 0xFF]),
            LogoFormat::Svg => looks_like_svg(&self.bytes) && svg_is_self_contained(&self.bytes),
        };
        if !ok {
            return Err(Error::Brand(format!(
                "the logo is not a valid {} file, or it loads something from outside",
                self.format.ext().to_uppercase()
            )));
        }
        Ok(())
    }
}

fn looks_like_svg(bytes: &[u8]) -> bool {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return false;
    };
    let head = text.trim_start_matches('\u{feff}').trim_start();
    (head.starts_with("<svg") || head.starts_with("<?xml")) && text.contains("<svg")
}

/// An SVG logo may not script, embed HTML or point anywhere but at itself.
/// Inside `<img>` and in the PDF none of that would run, but the report is a
/// document people forward: it should not carry anything that could.
fn svg_is_self_contained(bytes: &[u8]) -> bool {
    // Lowercase, without whitespace: `HREF = "x"` reads as `href="x"`.
    let text: String = String::from_utf8_lossy(bytes)
        .to_ascii_lowercase()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    const BANNED: [&str; 6] = [
        "<script",
        "<foreignobject",
        "<!entity",
        "<!doctype",
        "javascript:",
        "@import",
    ];
    if BANNED.iter().any(|b| text.contains(b)) {
        return false;
    }
    // href / xlink:href / url(...) may only point inside the file (`#id`) or
    // at inline data.
    for key in ["href=", "url("] {
        let mut rest = text.as_str();
        while let Some(i) = rest.find(key) {
            rest = &rest[i + key.len()..];
            let target = rest.trim_start_matches(['"', '\'', ' ']);
            if !(target.starts_with('#') || target.starts_with("data:image/")) {
                return false;
            }
        }
    }
    true
}

/// A brand that passed validation.
#[derive(Clone, Debug)]
pub(crate) struct Checked {
    pub agency: String,
    pub client: Option<String>,
    pub logo: Option<Logo>,
    pub accent: Option<String>,
    pub white_label: bool,
}

impl Brand {
    pub(crate) fn check(&self) -> Result<Checked, Error> {
        let agency = name("agency", &self.agency)?
            .ok_or_else(|| Error::Brand("the agency name is empty".into()))?;
        let client = match &self.client {
            Some(c) => name("client", c)?,
            None => None,
        };
        let accent = match &self.accent {
            Some(a) => Some(color(a)?),
            None => None,
        };
        if let Some(logo) = &self.logo {
            logo.check()?;
        }
        Ok(Checked {
            agency,
            client,
            logo: self.logo.clone(),
            accent,
            white_label: self.white_label,
        })
    }
}

fn name(what: &str, s: &str) -> Result<Option<String>, Error> {
    let s = s.trim();
    if s.is_empty() {
        return Ok(None);
    }
    if s.chars().count() > MAX_NAME {
        return Err(Error::Brand(format!(
            "the {what} name is longer than {MAX_NAME} characters"
        )));
    }
    // Control characters and the bidi overrides that could make a name read
    // differently from what it is.
    let bad = |c: char| {
        c.is_control()
            || matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{200E}' | '\u{200F}')
    };
    if s.chars().any(bad) {
        return Err(Error::Brand(format!(
            "the {what} name has control characters"
        )));
    }
    Ok(Some(s.to_string()))
}

/// `#RRGGBB` or `#rrggbb`, normalized to lowercase.
fn color(s: &str) -> Result<String, Error> {
    let s = s.trim();
    let ok = s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit());
    if !ok {
        return Err(Error::Brand(format!(
            "the accent color must look like #1f6feb, not {s:?}"
        )));
    }
    Ok(s.to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brand() -> Brand {
        Brand {
            agency: "Estúdio Exemplo".into(),
            ..Brand::default()
        }
    }

    #[test]
    fn names_and_colors() {
        assert!(brand().check().is_ok());
        let mut b = brand();
        b.agency = "  ".into();
        assert!(b.check().is_err());
        b.agency = "a\u{202E}b".into();
        assert!(b.check().is_err());
        b.agency = "x".repeat(81);
        assert!(b.check().is_err());
        let mut b = brand();
        b.accent = Some("#1F6FEB".into());
        assert_eq!(b.check().unwrap().accent.as_deref(), Some("#1f6feb"));
        for bad in ["red", "#fff", "#12345g", "#1f6feb;}body{", "url(x)"] {
            b.accent = Some(bad.into());
            assert!(b.check().is_err(), "{bad}");
        }
    }

    #[test]
    fn logos() {
        assert_eq!(
            Logo::sniff(b"\x89PNG\r\n\x1a\nrest".to_vec())
                .unwrap()
                .format,
            LogoFormat::Png
        );
        assert_eq!(
            Logo::sniff(b"<svg xmlns='http://www.w3.org/2000/svg'><rect/></svg>".to_vec())
                .unwrap()
                .format,
            LogoFormat::Svg
        );
        assert!(Logo::sniff(b"GIF89a".to_vec()).is_err());
        assert!(Logo::sniff(vec![0x89; MAX_LOGO + 1]).is_err());
        for bad in [
            "<svg><script>alert(1)</script></svg>",
            "<svg><image href='https://tracker.example/p.png'/></svg>",
            "<svg><use xlink:href=\"file:///etc/passwd#x\"/></svg>",
            "<svg><style>@import 'https://x.example/a.css';</style></svg>",
            "<svg><rect style=\"fill:url(https://x.example/a)\"/></svg>",
            "<svg><image HREF = 'https://x.example/a.png'/></svg>",
            "<?xml version='1.0'?><!DOCTYPE svg [<!ENTITY x SYSTEM 'file:///etc/passwd'>]><svg>&x;</svg>",
        ] {
            assert!(Logo::sniff(bad.as_bytes().to_vec()).is_err(), "{bad}");
        }
        assert!(Logo::sniff(
            b"<svg><defs><linearGradient id='g'/></defs><rect fill='url(#g)'/><use href='#g'/></svg>"
                .to_vec()
        )
        .is_ok());
        // A PNG declared as SVG (or the reverse) is refused.
        let fake = Logo {
            format: LogoFormat::Svg,
            bytes: b"\x89PNG\r\n\x1a\n".to_vec(),
        };
        let mut b = brand();
        b.logo = Some(fake);
        assert!(b.check().is_err());
    }
}
