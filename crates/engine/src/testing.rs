// SPDX-License-Identifier: AGPL-3.0-only
//! Helpers for rule test cases.
//!
//! Test fixtures must never contain strings that look like real credentials
//! (GitHub push protection and other scanners would flag the repository).
//! They use placeholders that are expanded only at test time:
//!
//! - `{{FILL:N}}`: N pseudo-random letters and digits (`{{FILLU:N}}`: uppercase);
//! - `{{JWT:role}}`: a fake, unsigned-looking JWT whose payload has `role`;
//! - `{{DEMOJWT:role}}`: the same, issued by `supabase-demo` (the local
//!   `supabase start` keys);
//! - `{{PEM}}`: the `-----BEGIN PRIVATE KEY-----` header line.

use base64::Engine;
use regex::Regex;

pub fn fake_jwt(role: &str) -> String {
    fake_jwt_from("supabase", role)
}

/// A fake JWT. One from `supabase-demo` is signed with the public local
/// secret, like the keys `supabase start` prints; any other has a dummy
/// signature.
pub fn fake_jwt_from(iss: &str, role: &str) -> String {
    let b = |s: &str| base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(s);
    let signed = format!(
        "{}.{}",
        b(r#"{"alg":"HS256","typ":"JWT"}"#),
        b(&format!(
            r#"{{"iss":"{iss}","ref":"lockpickfixture0000","role":"{role}","iat":1700000000,"exp":2000000000}}"#
        )),
    );
    if iss == "supabase-demo" {
        sign_jwt(&signed, crate::secrets::SUPABASE_DEMO_JWT_SECRET)
    } else {
        format!("{signed}.bG9ja3BpY2stdGVzdC1maXh0dXJlLW5vdC1hLXJlYWwtc2lnbmF0dXJl")
    }
}

/// `header.payload` signed with HS256.
pub fn sign_jwt(signed: &str, secret: &[u8]) -> String {
    let mac = crate::secrets::hmac_sha256(secret, signed.as_bytes());
    format!(
        "{signed}.{}",
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(mac)
    )
}

pub fn fill(n: usize, seed: usize) -> String {
    const CHARS: &[u8] = b"aB3dE5gH7jK9mN2pQ4sT6vW8yZ1cF0hL";
    let mut x = (seed as u64)
        .wrapping_mul(2862933555777941757)
        .wrapping_add(3037000493);
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            CHARS[(x % CHARS.len() as u64) as usize] as char
        })
        .collect()
}

/// Expands fixture placeholders.
pub fn expand(src: &str) -> String {
    let re = Regex::new(r"\{\{(FILLU|FILL|DEMOJWT|JWT|PEM)(?::([A-Za-z0-9_]+))?\}\}").unwrap();
    let mut seed = 0;
    re.replace_all(src, |c: &regex::Captures| {
        seed += 1;
        match &c[1] {
            "FILLU" => fill(
                c.get(2).and_then(|m| m.as_str().parse().ok()).unwrap_or(16),
                seed,
            )
            .to_ascii_uppercase(),
            "FILL" => fill(
                c.get(2).and_then(|m| m.as_str().parse().ok()).unwrap_or(32),
                seed,
            ),
            "JWT" => fake_jwt(c.get(2).map(|m| m.as_str()).unwrap_or("anon")),
            "DEMOJWT" => fake_jwt_from(
                "supabase-demo",
                c.get(2).map(|m| m.as_str()).unwrap_or("anon"),
            ),
            _ => format!("-----BEGIN {} KEY-----", "PRIVATE"),
        }
    })
    .into_owned()
}
