// SPDX-License-Identifier: AGPL-3.0-only
//! Helpers for secret detection: masking, entropy, JWT claims, placeholders.

use base64::Engine;
use regex::Regex;
use std::sync::OnceLock;

/// Keeps the start and end of a secret so the owner can recognise it,
/// without printing a usable key into terminals and CI logs.
pub fn mask(secret: &str) -> String {
    let chars: Vec<char> = secret.chars().collect();
    if chars.len() <= 12 {
        return "•".repeat(chars.len().max(4));
    }
    let head = chars.len().min(10).min(chars.len() / 3);
    let head: String = chars[..head].iter().collect();
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("{head}…{tail}")
}

/// Masks every known key format, and the values of sensitive `NAME=value`
/// assignments, in a line shown to the user.
pub fn mask_all(line: &str) -> String {
    static RES: OnceLock<(Regex, Regex)> = OnceLock::new();
    let (keys, assign) = RES.get_or_init(|| {
        (
            Regex::new(concat!(
                r"eyJ[A-Za-z0-9_-]{10,}\.eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}",
                r"|\b(?:sk|rk)_(?:live|test)_[0-9a-zA-Z]{12,}",
                r"|\bwhsec_[A-Za-z0-9]{16,}",
                r"|\bsb_secret_[A-Za-z0-9_-]{12,}",
                r"|\bsk-[A-Za-z0-9_-]{20,}",
                r"|\bgsk_[A-Za-z0-9]{20,}|\bxai-[A-Za-z0-9]{20,}",
                r"|\b(?:AKIA|ASIA)[0-9A-Z]{16}\b",
                r"|-----BEGIN [A-Z ]*PRIVATE KEY-----[A-Za-z0-9+/=\\n]*",
            ))
            .unwrap(),
            Regex::new(r#"^(\s*(?:export\s+)?([A-Za-z_][A-Za-z0-9_]*)\s*=\s*["']?)([^"'\s#]{6,})"#)
                .unwrap(),
        )
    });
    let line = keys.replace_all(line, |c: &regex::Captures| mask(&c[0]));
    match assign.captures(&line) {
        Some(c) if crate::builtin::is_sensitive_name(&c[2]) && !c[3].contains('…') => {
            format!(
                "{}{}{}",
                &c[1],
                mask(&c[3]),
                &line[c.get(3).unwrap().end()..]
            )
        }
        _ => line.into_owned(),
    }
}

/// Shannon entropy in bits per character.
pub fn entropy(s: &str) -> f64 {
    let mut counts = [0usize; 256];
    let bytes = s.as_bytes();
    for &b in bytes {
        counts[b as usize] += 1;
    }
    let n = bytes.len() as f64;
    if n == 0.0 {
        return 0.0;
    }
    counts
        .iter()
        .filter(|&&c| c > 0)
        .map(|&c| {
            let p = c as f64 / n;
            -p * p.log2()
        })
        .sum()
}

/// Values that are obviously not real keys (`your-key-here`, `xxxx`, `<KEY>`).
pub fn is_placeholder(value: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(
            r"(?i)(your[_-]?|replace[_-]?me|changeme|placeholder|<[^>]*>|\$\{|\{\{|x{6,}|\*{4,}|\.{4,}|redacted|dummy|insert[_-]?here)",
        )
        .unwrap()
    });
    if re.is_match(value) || is_local_demo_jwt(value) {
        return true;
    }
    // A single repeated character, e.g. "aaaaaaaaaaaaaaaa".
    let mut chars = value.chars().filter(|c| c.is_ascii_alphanumeric());
    match chars.next() {
        Some(first) => chars.all(|c| c == first),
        None => true,
    }
}

/// Decodes a JWT payload (without verifying it) and returns its `role` claim.
pub fn jwt_role(token: &str) -> Option<String> {
    jwt_claim(token, "role")
}

/// Decodes a JWT payload (without verifying it) and returns one string claim.
pub fn jwt_claim(token: &str, claim: &str) -> Option<String> {
    let payload = token.split('.').nth(1)?;
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload.trim_end_matches('='))
        .ok()?;
    let v: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    v.get(claim)?.as_str().map(|s| s.to_string())
}

/// The well-known keys `supabase start` prints for local development
/// (`"iss": "supabase-demo"`). They are the same on every machine, are
/// published in Supabase's docs and only open a database on localhost.
/// Found in the hunt on real apps (a migration seeding the local key).
pub fn is_local_demo_jwt(token: &str) -> bool {
    token.starts_with("eyJ") && jwt_claim(token, "iss").as_deref() == Some("supabase-demo")
}

/// `https://<ref>.supabase.co` URLs found in a text.
pub fn supabase_url(text: &str) -> Option<String> {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"https://[a-z0-9]{15,30}\.supabase\.co").unwrap())
        .find(text)
        .map(|m| m.as_str().to_string())
}

/// Matches JSON Web Tokens.
pub fn jwt_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"eyJ[A-Za-z0-9_-]{10,}\.eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}").unwrap()
    })
}

/// Environment-variable prefixes that bundlers inline into browser code.
pub const PUBLIC_PREFIXES: &[&str] = &[
    "NEXT_PUBLIC_",
    "VITE_",
    "REACT_APP_",
    "EXPO_PUBLIC_",
    "NUXT_PUBLIC_",
    "GATSBY_",
    "PUBLIC_",
];

/// Strips a public prefix: `NEXT_PUBLIC_STRIPE_SECRET` -> `STRIPE_SECRET`.
pub fn strip_public_prefix(name: &str) -> Option<&str> {
    PUBLIC_PREFIXES
        .iter()
        .find_map(|p| name.strip_prefix(p))
        .filter(|rest| !rest.is_empty())
}

/// For `NAME=value` env lines: does NAME have a public prefix?
pub fn env_line_is_public(line: &str) -> bool {
    let name = line
        .trim_start()
        .trim_start_matches("export ")
        .split(['=', ':'])
        .next()
        .unwrap_or("")
        .trim();
    strip_public_prefix(name).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks() {
        assert_eq!(
            mask("sk_live_abcdefghijklmnopqrstuvwxyz"),
            "sk_live_ab…wxyz"
        );
        assert_eq!(mask("short"), "•••••");
    }

    #[test]
    fn masks_known_formats() {
        let jwt = "eyJhbGciOiJIUzI1NiJ9.eyJyb2xlIjoiYW5vbiJ9.c2lnbmF0dXJlMTIz";
        assert!(!mask_all(&format!("const k = \"{jwt}\";")).contains(jwt));
        let db = "postgres://u:p@host/db";
        assert_eq!(
            mask_all(&format!("DATABASE_URL={db}")),
            format!("DATABASE_URL={}", mask(db))
        );
        assert_eq!(
            mask_all("SITE_URL=https://example.com"),
            "SITE_URL=https://example.com"
        );
    }

    #[test]
    fn supabase_demo_keys_are_placeholders() {
        let demo = crate::testing::fake_jwt_from("supabase-demo", "service_role");
        let real = crate::testing::fake_jwt_from("supabase", "service_role");
        assert!(is_placeholder(&demo));
        assert!(!is_placeholder(&real));
    }

    #[test]
    fn placeholders() {
        assert!(is_placeholder("your-openai-key"));
        assert!(is_placeholder("sk_live_xxxxxxxxxxxxxxxxx"));
        assert!(is_placeholder("aaaaaaaaaaaaaaaa"));
        assert!(!is_placeholder("sk_live_51HxQ2kL9pZ"));
    }

    #[test]
    fn jwt() {
        // {"alg":"HS256"} . {"role":"anon"} . sig
        let t = "eyJhbGciOiJIUzI1NiJ9.eyJyb2xlIjoiYW5vbiJ9.c2lnbmF0dXJl";
        assert_eq!(jwt_role(t).as_deref(), Some("anon"));
        assert!(env_line_is_public("NEXT_PUBLIC_X=1"));
        assert!(!env_line_is_public("X=1"));
        assert_eq!(strip_public_prefix("VITE_OPENAI_KEY"), Some("OPENAI_KEY"));
    }
}
