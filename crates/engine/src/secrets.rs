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
        Some(c)
            if crate::builtin::is_sensitive_name(&c[2])
                && !c[3].contains('…')
                && !c[3].contains(crate::fix::HIDDEN_OPEN) =>
        {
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

/// The JWT secret of every local Supabase (`supabase start`), published in
/// Supabase's docs. Only a database on localhost accepts tokens signed
/// with it.
pub const SUPABASE_DEMO_JWT_SECRET: &[u8] =
    b"super-secret-jwt-token-with-at-least-32-characters-long";

/// HMAC-SHA256 (RFC 2104).
pub fn hmac_sha256(key: &[u8], msg: &[u8]) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    let mut k = [0u8; 64];
    if key.len() > 64 {
        k[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        k[..key.len()].copy_from_slice(key);
    }
    let pad = |b: u8| k.iter().map(|x| x ^ b).collect::<Vec<u8>>();
    let inner = Sha256::new()
        .chain_update(pad(0x36))
        .chain_update(msg)
        .finalize();
    Sha256::new()
        .chain_update(pad(0x5c))
        .chain_update(inner)
        .finalize()
        .into()
}

/// The well-known keys `supabase start` prints for local development
/// (`"iss": "supabase-demo"`). They are the same on every machine, are
/// published in Supabase's docs and only open a database on localhost.
/// Found in the hunt on real apps (a migration seeding the local key).
///
/// The claim alone proves nothing (anyone can write `"iss":
/// "supabase-demo"` into a real project's token), so the signature must
/// check out with the public demo secret: a token signed with any other
/// secret is reported.
pub fn is_local_demo_jwt(token: &str) -> bool {
    let mut parts = token.split('.');
    let (Some(header), Some(payload), Some(sig), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    if !token.starts_with("eyJ") || jwt_claim(token, "iss").as_deref() != Some("supabase-demo") {
        return false;
    }
    let decode = |s: &str| {
        base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(s.trim_end_matches('='))
            .ok()
    };
    let alg = decode(header)
        .and_then(|h| serde_json::from_slice::<serde_json::Value>(&h).ok())
        .and_then(|h| h.get("alg")?.as_str().map(str::to_string));
    if alg.as_deref() != Some("HS256") {
        return false;
    }
    let Some(sig) = decode(sig) else {
        return false;
    };
    let mac = hmac_sha256(
        SUPABASE_DEMO_JWT_SECRET,
        format!("{header}.{payload}").as_bytes(),
    );
    sig == mac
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
    fn hmac_matches_rfc_4231() {
        // RFC 4231, test case 2.
        let mac = hmac_sha256(b"Jefe", b"what do ya want for nothing?");
        let hex: String = mac.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(
            hex,
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }

    #[test]
    fn a_demo_issuer_with_another_signature_is_a_real_key() {
        // QA: a production service_role key with "iss": "supabase-demo"
        // written into it passed as the local demo key.
        let demo = crate::testing::fake_jwt_from("supabase-demo", "service_role");
        let mut parts: Vec<&str> = demo.split('.').collect();
        let forged = "bG9ja3BpY2stdGVzdC1maXh0dXJlLW5vdC1hLXJlYWwtc2lnbmF0dXJl";
        parts[2] = forged;
        let forged = parts.join(".");
        assert!(!is_local_demo_jwt(&forged));
        assert!(!is_placeholder(&forged));
        // Signed with another secret: also real.
        let other =
            crate::testing::sign_jwt(&parts[..2].join("."), b"a-real-project-secret-0123456789");
        assert!(!is_local_demo_jwt(&other));
        // Not HS256: no.
        assert!(!is_local_demo_jwt(&format!("{}.", parts[..2].join("."))));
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
