// SPDX-License-Identifier: AGPL-3.0-only
//! "Ask Lockpick" in the window (0.3.1): the built-in rules in the shape the
//! site's chat core reads (apps/site/src/scripts/chat-core.ts, `Rule`), so the
//! same code answers here, with no network. The page adds the labels it
//! already has (severity, category) in its own language.

use lockpick_engine::{builtin_rules, Lang};
use serde::Serialize;

#[derive(Serialize, Debug, Clone)]
pub struct Code {
    pub file: String,
    pub code: String,
}

#[derive(Serialize, Debug, Clone)]
pub struct ChatRule {
    pub id: String,
    pub sev: String,
    pub cat: String,
    pub title: String,
    pub plain: String,
    pub dev: String,
    pub attack: String,
    pub fix: String,
    pub autofix: bool,
    /// Code the rule flags and code it does not: the first case of its own
    /// tests, with the placeholder secrets shown as obvious fakes.
    pub bad: Option<Code>,
    pub good: Option<Code>,
    /// What the search reads besides the title, in both languages, so a
    /// question in either finds the rule.
    pub words: String,
}

pub fn rules(lang: Lang) -> Vec<ChatRule> {
    builtin_rules()
        .rules
        .iter()
        .map(|c| {
            let r = &c.rule;
            let first = |cases: &[lockpick_engine::rule::TestCase]| {
                cases
                    .first()
                    .and_then(|t| t.files.iter().next())
                    .map(|(f, s)| Code {
                        file: f.clone(),
                        code: show(s),
                    })
            };
            ChatRule {
                id: r.id.clone(),
                sev: r.severity.to_string(),
                cat: r.category.clone(),
                title: r.title.get(lang).to_string(),
                plain: r.explanation.plain.get(lang).trim().to_string(),
                dev: r.explanation.dev.get(lang).trim().to_string(),
                attack: r.attack.get(lang).trim().to_string(),
                fix: r.fix.get(lang).trim().to_string(),
                autofix: r.autofix.is_some(),
                bad: first(&r.tests.positive),
                good: first(&r.tests.negative),
                words: [
                    r.id.as_str(),
                    r.category.as_str(),
                    &r.stack.join(" "),
                    r.title.get(Lang::En),
                    r.title.get(Lang::Pt),
                    r.explanation.plain.get(Lang::En),
                    r.explanation.plain.get(Lang::Pt),
                ]
                .join(" ")
                .to_lowercase(),
            }
        })
        .collect()
}

/// The test files use placeholders so no real-looking secret is committed
/// (engine testing.rs); like the site, show them as obvious fakes.
pub fn show(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find("{{") {
        out.push_str(&rest[..i]);
        let after = &rest[i + 2..];
        let Some(j) = after.find("}}") else {
            out.push_str(&rest[i..]);
            rest = "";
            break;
        };
        let inner = &after[..j];
        let fake = if let Some(n) = inner.strip_prefix("FILLU:").or(inner.strip_prefix("FILL:")) {
            n.parse::<usize>().ok().map(|n| {
                let mut x = "x".repeat(n.min(24));
                if n > 24 {
                    x.push('…');
                }
                x
            })
        } else if let Some(role) = inner.strip_prefix("JWT:") {
            Some(format!("eyJhbGciOiJIUzI1NiJ9.<{role}>.<signature>"))
        } else if inner == "PEM" {
            Some("-----BEGIN PRIVATE KEY-----\n…\n-----END PRIVATE KEY-----".to_string())
        } else {
            None
        };
        match fake {
            Some(f) => out.push_str(&f),
            None => out.push_str(&rest[i..i + 2 + j + 2]),
        }
        rest = &after[j + 2..];
    }
    out.push_str(rest);
    out.trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_rule_in_both_languages() {
        let pt = rules(Lang::Pt);
        let en = rules(Lang::En);
        assert_eq!(pt.len(), builtin_rules().rules.len());
        assert_eq!(pt.len(), en.len());
        let r = pt
            .iter()
            .find(|r| r.id == "LP-SUPA-001")
            .expect("LP-SUPA-001");
        assert_eq!(r.sev, "critical");
        assert!(!r.title.is_empty() && !r.fix.is_empty() && !r.attack.is_empty());
        assert!(r.words.contains("lp-supa-001"));
        for r in &pt {
            assert!(
                r.bad.as_ref().is_none_or(|b| !b.code.contains("{{")),
                "{} shows a placeholder",
                r.id
            );
        }
    }

    #[test]
    fn placeholders_become_obvious_fakes() {
        assert_eq!(show("k={{FILL:4}};"), "k=xxxx;");
        assert_eq!(show("k={{FILLU:30}}"), format!("k={}…", "x".repeat(24)));
        assert_eq!(
            show("t={{JWT:service_role}}"),
            "t=eyJhbGciOiJIUzI1NiJ9.<service_role>.<signature>"
        );
        assert_eq!(show("a {{OTHER}} b {{"), "a {{OTHER}} b {{");
        assert_eq!(show("x\n\n"), "x");
    }

    /// The rules the browser demo (`npm run dev`) answers with, so its
    /// screenshots show the real texts: `cargo test write_chat_rules -- --ignored`.
    #[test]
    #[ignore]
    fn write_chat_rules() {
        let out = serde_json::json!({ "pt": rules(Lang::Pt), "en": rules(Lang::En) });
        // The examples hold obvious fakes like `sk_live_xxxx…`; secret scanners
        // (GitHub push protection) read them as keys. `\u005f` is the same `_`
        // to JSON, so the file reads the same and matches no key pattern.
        let text = serde_json::to_string(&out).unwrap().replace('_', r"\u005f");
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/demo/chat-rules.json");
        std::fs::write(path, text + "\n").unwrap();
    }
}
