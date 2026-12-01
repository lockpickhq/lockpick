// SPDX-License-Identifier: AGPL-3.0-only
//! Environment variables: `.env` files with secrets that are (or will be)
//! committed to git, and secrets in variables that bundlers ship to browsers.

use crate::i18n::L;
use crate::model::Finding;
use crate::project::{FileKind, Project, SourceFile};
use crate::rule::CompiledRule;
use crate::scan::new_finding;
use crate::secrets;
use regex::Regex;
use std::sync::OnceLock;

/// Does this variable name usually hold a secret?
pub fn is_sensitive_name(name: &str) -> bool {
    static RES: OnceLock<(Regex, Regex, Regex)> = OnceLock::new();
    let (strong, weak, public) = RES.get_or_init(|| {
        (
            Regex::new(r"(?i)SECRET|PRIVATE|PASSWORD|PASSWD|SERVICE_ROLE|DATABASE_URL|_DSN|CREDENTIAL|ACCESS_KEY").unwrap(),
            Regex::new(r"(?i)TOKEN|API_?KEY|_KEY$").unwrap(),
            Regex::new(r"(?i)ANON|PUBLISHABLE|PUBLIC_KEY|FIREBASE|MAPBOX|SITE_KEY|GOOGLE_MAPS|MEASUREMENT|_URL$").unwrap(),
        )
    });
    strong.is_match(name) || (weak.is_match(name) && !public.is_match(name))
}

pub fn committed_env(rule: &CompiledRule, project: &Project) -> Vec<Finding> {
    let line_re =
        Regex::new(r"(?m)^\s*(?:export\s+)?([A-Za-z_][A-Za-z0-9_]*)\s*=\s*(.*)$").unwrap();
    let mut out = Vec::new();
    for f in project
        .files
        .iter()
        .filter(|f| f.kind == FileKind::Env && f.committed && !f.in_bundle)
    {
        let mut names = Vec::new();
        let mut first = None;
        for c in line_re.captures_iter(&f.content) {
            let name = &c[1];
            let value = c[2].trim().trim_matches(['"', '\'']);
            if value.len() < 8 || secrets::is_placeholder(value) || !is_sensitive_name(name) {
                continue;
            }
            first.get_or_insert(c.get(0).unwrap().start());
            names.push(name.to_string());
        }
        let Some(at) = first else { continue };
        let mut finding = new_finding(rule, f, at, None);
        let list = names.join(", ");
        finding.message = Some(L::new(
            format!("`{}` is committed to git with: {list}.", f.rel),
            format!("`{}` vai para o git com: {list}.", f.rel),
        ));
        finding.meta.insert("vars".into(), list);
        out.push(finding);
    }
    out
}

/// Bundlers inline variables with these prefixes into browser code.
const BROWSER_PREFIXES: &[&str] = &[
    "NEXT_PUBLIC_",
    "VITE_",
    "REACT_APP_",
    "EXPO_PUBLIC_",
    "NUXT_PUBLIC_",
    "GATSBY_",
];

/// Files that read or define environment variables.
const ENV_CODE_EXTS: &[&str] = &[
    "js", "jsx", "mjs", "cjs", "ts", "tsx", "mts", "cts", "vue", "svelte", "astro",
];

/// Words that name what a credential is.
const NOUNS: &[&str] = &[
    "KEY",
    "APIKEY",
    "TOKEN",
    "SECRET",
    "PASSWORD",
    "PASSWD",
    "PWD",
    "CREDENTIAL",
    "CREDENTIALS",
];

/// Words of a feature flag or of a setting about a secret (its minimum
/// length, the page to go back to after a reset...).
const FLAG_WORDS: &[&str] = &[
    "ENABLE", "ENABLED", "DISABLE", "DISABLED", "IS", "HAS", "USE", "SHOW", "HIDE", "FEATURE",
    "FLAG", "FLAGS", "TOGGLE", "MODE", "GATE", "ALLOW", "ALLOWED", "REQUIRE", "REQUIRED", "DEBUG",
    "MIN", "MAX", "LENGTH", "TIMEOUT", "TTL", "LIMIT", "RESET", "REDIRECT", "ROUTE", "PATH",
    "PAGE",
];

/// Paid APIs whose keys are billed per use.
const PAID_APIS: &[&str] = &[
    "OPENAI",
    "ANTHROPIC",
    "CLAUDE",
    "GROQ",
    "GEMINI",
    "REPLICATE",
    "MISTRAL",
    "DEEPSEEK",
    "OPENROUTER",
    "PERPLEXITY",
    "XAI",
    "COHERE",
    "ELEVENLABS",
    "HUGGINGFACE",
    "HF",
    "RESEND",
    "SENDGRID",
    "TWILIO",
];

/// Does a browser-prefixed variable name say it holds a secret?
///
/// Feature flags (`VITE_ENABLE_PRIVATE_GATE`) and public keys
/// (`NEXT_PUBLIC_SUPABASE_ANON_KEY`) do not.
pub fn secret_like_public_name(name: &str) -> bool {
    let Some(rest) = BROWSER_PREFIXES.iter().find_map(|p| name.strip_prefix(p)) else {
        return false;
    };
    let tokens: Vec<&str> = rest.split('_').filter(|t| !t.is_empty()).collect();
    let has = |w: &str| tokens.contains(&w);
    let pair = |a: &str, b: &[&str]| tokens.windows(2).any(|w| w[0] == a && b.contains(&w[1]));
    let noun = tokens.iter().any(|t| NOUNS.contains(t));
    if has("ANON") || has("PUBLISHABLE") || has("PUBLIC") {
        return false;
    }
    // `ENABLE_PRIVATE_GATE`, `PASSWORD_MIN_LENGTH`: a flag or a setting,
    // unless the name still ends in what a credential is (`ENABLE_SECRET_KEY`).
    let ends_in_noun = tokens.last().is_some_and(|t| NOUNS.contains(t));
    if !ends_in_noun && tokens.iter().any(|t| FLAG_WORDS.contains(t)) {
        return false;
    }
    has("SECRET")
        || has("PASSWORD")
        || has("PASSWD")
        || pair("SERVICE", &["ROLE"])
        || pair("DATABASE", &["URL"])
        || (has("PRIVATE") && noun)
        || pair("ADMIN", &["KEY", "TOKEN", "SDK"])
        || pair("AWS", &["ACCESS", "SECRET"])
        || pair("STRIPE", &["SK"])
        || (noun && tokens.iter().any(|t| PAID_APIS.contains(t)))
}

/// What an env file's value says about its variable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnvValue {
    /// Empty or a placeholder: says nothing.
    Unknown,
    /// A flag, a small number, a public URL, a mode name or the anon key.
    NotSecret,
    Secret,
}

/// A known secret format, whatever the variable is called.
fn known_secret_format(v: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(concat!(
            r"^(?:(?:sk|rk)_(?:live|test)_[0-9A-Za-z]{12,}|whsec_[A-Za-z0-9]{16,}",
            r"|sb_secret_[A-Za-z0-9_-]{12,}|sk-[A-Za-z0-9_-]{20,}",
            r"|gsk_[A-Za-z0-9]{20,}|xai-[A-Za-z0-9]{20,}|r8_[A-Za-z0-9]{20,}",
            r"|SG\.[A-Za-z0-9_-]{16,}\.[A-Za-z0-9_-]{16,}|(?:AKIA|ASIA)[0-9A-Z]{16})$",
        ))
        .unwrap()
    })
    .is_match(v)
        || (secrets::jwt_regex().is_match(v)
            && secrets::jwt_role(v).as_deref() == Some("service_role"))
}

/// A key made to be public: Stripe publishable, Supabase anon or
/// publishable, Firebase web API key.
fn known_public_format(v: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^(?:pk_(?:live|test)_[0-9A-Za-z]+|sb_publishable_[A-Za-z0-9_-]+|AIza[0-9A-Za-z_-]{35})$")
            .unwrap()
    })
    .is_match(v)
        || (secrets::jwt_regex().is_match(v) && secrets::jwt_role(v).as_deref() == Some("anon"))
}

/// Classifies the value of `NAME=value`.
pub fn classify_env_value(name: &str, value: &str) -> EnvValue {
    static RES: OnceLock<(Regex, Regex, Regex, Regex)> = OnceLock::new();
    let (number, url, url_secret, word) = RES.get_or_init(|| {
        (
            Regex::new(r"^-?\d{1,5}(?:\.\d+)?$").unwrap(),
            Regex::new(r"^https?://[^\s@/]+(?:/\S*)?$").unwrap(),
            Regex::new(r"(?i)[?&](?:key|apikey|api_key|token|secret|sig|signature|password)=")
                .unwrap(),
            Regex::new(r"^[a-z]{1,12}$").unwrap(),
        )
    });
    let v = value.trim();
    if v.is_empty() || secrets::is_placeholder(v) {
        return EnvValue::Unknown;
    }
    if known_secret_format(v) {
        return EnvValue::Secret;
    }
    if known_public_format(v) {
        return EnvValue::NotSecret;
    }
    let upper = name.to_ascii_uppercase();
    let password =
        upper.contains("PASSWORD") || upper.contains("PASSWD") || upper.ends_with("_PWD");
    let flag = matches!(
        v.to_ascii_lowercase().as_str(),
        "true" | "false" | "yes" | "no" | "on" | "off" | "enabled" | "disabled" | "null" | "none"
    );
    if flag
        || number.is_match(v)
        || (url.is_match(v) && !url_secret.is_match(v))
        || (word.is_match(v) && !password)
    {
        return EnvValue::NotSecret;
    }
    EnvValue::Secret
}

/// The right-hand side of an env line without quotes and comments.
fn env_value(raw: &str) -> &str {
    let v = raw.trim();
    for q in ['"', '\''] {
        if let Some(inner) = v.strip_prefix(q) {
            return inner.split(q).next().unwrap_or("");
        }
    }
    v.split(" #").next().unwrap_or("").trim()
}

/// Browser-prefixed variables that hold a secret, in env files and in code.
///
/// The name decides when nothing else is known. A value in a real `.env`
/// file overrides it, so `VITE_ENABLE_PRIVATE_GATE=false` is a flag, not a
/// leaked key, and `VITE_X=sk_live_...` is a key whatever it is called.
pub fn public_env_secrets(rule: &CompiledRule, project: &Project) -> Vec<Finding> {
    static RES: OnceLock<(Regex, Regex)> = OnceLock::new();
    let (def_re, name_re) = RES.get_or_init(|| {
        (
            Regex::new(r"(?m)^[ \t]*(?:export[ \t]+)?([A-Za-z_][A-Za-z0-9_]*)[ \t]*=(.*)$")
                .unwrap(),
            Regex::new(
                r"\b(?:NEXT_PUBLIC_|VITE_|REACT_APP_|EXPO_PUBLIC_|NUXT_PUBLIC_|GATSBY_)[A-Z0-9_]*[A-Z0-9]\b",
            )
            .unwrap(),
        )
    });

    // Every definition of a browser-prefixed variable, with what its value
    // says and whether it is a known secret format.
    let mut defs: Vec<(&SourceFile, usize, &str, EnvValue, bool)> = Vec::new();
    for f in project
        .files
        .iter()
        .filter(|f| matches!(f.kind, FileKind::Env | FileKind::EnvExample) && !f.in_bundle)
    {
        for c in def_re.captures_iter(&f.content) {
            let name = c.get(1).unwrap();
            if !BROWSER_PREFIXES
                .iter()
                .any(|p| name.as_str().starts_with(p))
            {
                continue;
            }
            let raw = env_value(&c[2]);
            let value = classify_env_value(name.as_str(), raw);
            defs.push((
                f,
                name.start(),
                name.as_str(),
                value,
                known_secret_format(raw),
            ));
        }
    }
    // Only a known format overrides the name: a random-looking value behind
    // `NEXT_PUBLIC_STRIPE_PUBLISHABLE_KEY` is not evidence of a secret.
    let secret_by_value = |name: &str| defs.iter().any(|d| d.2 == name && d.4);
    // Real `.env` files give it a value, and none of those values is a secret.
    let proven_not_secret = |name: &str| {
        let mut known = defs.iter().filter(|(f, _, n, v, _)| {
            *n == name && f.kind == FileKind::Env && *v != EnvValue::Unknown
        });
        let first = known.next();
        first.is_some_and(|d| d.3 == EnvValue::NotSecret)
            && known.all(|d| d.3 == EnvValue::NotSecret)
    };

    let mut out = Vec::new();
    let mut push = |f: &SourceFile, at: usize, var: &str| {
        let mut finding = new_finding(rule, f, at, None);
        finding.message = Some(L::new(
            format!("{var} is inlined into the JavaScript sent to every browser."),
            format!("{var} é embutida no JavaScript enviado a todo navegador."),
        ));
        finding.meta.insert("var".into(), var.to_string());
        out.push(finding);
    };
    for (f, at, name, value, known) in &defs {
        if *known || (*value != EnvValue::NotSecret && secret_like_public_name(name)) {
            push(f, *at, name);
        }
    }
    let code = project.files.iter().filter(|f| {
        !f.in_bundle
            && f.rel
                .rsplit_once('.')
                .is_some_and(|(_, ext)| ENV_CODE_EXTS.contains(&ext.to_ascii_lowercase().as_str()))
    });
    for f in code {
        for m in name_re.find_iter(&f.content) {
            let name = m.as_str();
            if secret_by_value(name) || (secret_like_public_name(name) && !proven_not_secret(name))
            {
                push(f, m.start(), name);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_names() {
        for n in [
            "NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY",
            "VITE_OPENAI_API_KEY",
            "VITE_GEMINI_API_KEY",
            "REACT_APP_STRIPE_SECRET_KEY",
            "VITE_ADMIN_PASSWORD",
            "EXPO_PUBLIC_DATABASE_URL",
            "VITE_FIREBASE_PRIVATE_KEY",
            "VITE_HF_TOKEN",
            "VITE_ENABLE_SECRET_KEY",
        ] {
            assert!(secret_like_public_name(n), "{n}");
        }
        for n in [
            "VITE_ENABLE_PRIVATE_GATE",
            "VITE_USE_SERVICE_ROLE",
            "NEXT_PUBLIC_SUPABASE_ANON_KEY",
            "NEXT_PUBLIC_STRIPE_PUBLISHABLE_KEY",
            "VITE_FIREBASE_API_KEY",
            "VITE_OPENAI_MODEL",
            "VITE_PRIVATE_ROUTES",
            "VITE_PASSWORD_MIN_LENGTH",
            "VITE_PASSWORD_RESET_REDIRECT",
            "VITE_ADMIN_TOKEN_TTL",
            "SUPABASE_SERVICE_ROLE_KEY",
        ] {
            assert!(!secret_like_public_name(n), "{n}");
        }
    }

    #[test]
    fn env_values() {
        let v = |n: &str, x: &str| classify_env_value(n, x);
        assert_eq!(v("VITE_ENABLE_PRIVATE_GATE", "false"), EnvValue::NotSecret);
        assert_eq!(v("VITE_SECRET_TIMEOUT", "3000"), EnvValue::NotSecret);
        assert_eq!(
            v("VITE_PRIVATE_API", "https://api.example.com/v1"),
            EnvValue::NotSecret
        );
        assert_eq!(v("VITE_STRIPE_SECRET_MODE", "test"), EnvValue::NotSecret);
        assert_eq!(v("VITE_OPENAI_API_KEY", ""), EnvValue::Unknown);
        assert_eq!(v("VITE_OPENAI_API_KEY", "your-key-here"), EnvValue::Unknown);
        assert_eq!(v("VITE_ADMIN_PASSWORD", "letmein"), EnvValue::Secret);
        assert_eq!(
            v("VITE_DATABASE_URL", "https://user:pass@db.example.com"),
            EnvValue::Secret
        );
        assert_eq!(
            v("VITE_MAPS", "https://maps.example.com/js?key=abc123"),
            EnvValue::Secret
        );
        assert_eq!(
            v("VITE_FLAG", &format!("sk_{}_51HxQ2kL9pZaBcDeF", "live")),
            EnvValue::Secret
        );
        assert_eq!(
            v(
                "VITE_SUPABASE_SERVICE_ROLE_KEY",
                &crate::testing::fake_jwt("anon")
            ),
            EnvValue::NotSecret
        );
        assert_eq!(
            v(
                "VITE_SUPABASE_KEY",
                &crate::testing::fake_jwt("service_role")
            ),
            EnvValue::Secret
        );
        assert_eq!(
            v("NEXT_PUBLIC_STRIPE_PUBLISHABLE_KEY", "pk_test_abc"),
            EnvValue::NotSecret
        );
        assert_eq!(
            v(
                "VITE_FIREBASE_API_KEY",
                "AIzaSyD4k9Qe2mXbV7pL1tR8wZc3nH6yJ0uF5sA"
            ),
            EnvValue::NotSecret
        );
        assert_eq!(env_value(r#""a b" # c"#), "a b");
        assert_eq!(env_value("false # off for now"), "false");
    }
}
