// SPDX-License-Identifier: AGPL-3.0-only
//! `lockpick ask <rule> [question]`: answers the usual questions about one
//! rule from what the rule itself says. Offline and deterministic: the
//! question only picks which part of the rule to show, nothing is sent
//! anywhere and nothing is generated.

use crate::render::{bold, dim, green, paint, t, wrap, COL};
use anstyle::Style;
use lockpick_engine::model::Confidence;
use lockpick_engine::{osvdb, CompiledRule, Lang};
use std::fmt::Write as _;

/// The parts of a rule a question can be about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Topic {
    What,
    Code,
    Attack,
    Fix,
    FalsePositive,
}

const ALL: [Topic; 5] = [
    Topic::What,
    Topic::Code,
    Topic::Attack,
    Topic::Fix,
    Topic::FalsePositive,
];

/// Words that point at each topic, English and Portuguese, without accents
/// (the question is folded before matching). First match in this order wins,
/// so "how do I fix this false positive" is about false positives.
const WORDS: [(Topic, &[&str]); 5] = [
    (
        Topic::FalsePositive,
        &[
            "false",
            "wrong",
            "ignore",
            "exception",
            "mistake",
            "not a bug",
            "silence",
            "falso",
            "errado",
            "ignorar",
            "excecao",
            "engano",
            "nao e bug",
            "silenciar",
        ],
    ),
    (
        Topic::Attack,
        &[
            "attack", "exploit", "hack", "abuse", "risk", "danger", "ataca", "ataque", "explor",
            "invas", "risco", "perigo",
        ],
    ),
    (
        Topic::Fix,
        &[
            "fix", "solve", "repair", "patch", "how do i", "how to", "corrig", "resolv", "consert",
            "arrum", "como fa", "como eu",
        ],
    ),
    (
        Topic::Code,
        &[
            "code", "where", "detect", "find", "look", "match", "codigo", "onde", "detecta",
            "encontr", "procura",
        ],
    ),
    (
        Topic::What,
        &[
            "what",
            "why",
            "mean",
            "explain",
            "o que",
            "por que",
            "porque",
            "significa",
            "explica",
        ],
    ),
];

/// Lowercase, accents folded, so "exceção" matches "excecao".
fn fold(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'ê' | 'è' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

/// Which part of the rule a question is about; `None` when no word matches.
pub fn topic(question: &str) -> Option<Topic> {
    let q = fold(question);
    WORDS
        .iter()
        .find(|(_, words)| words.iter().any(|w| q.contains(w)))
        .map(|(t, _)| *t)
}

fn question(topic: Topic, lang: Lang) -> String {
    match topic {
        Topic::What => t(lang, "What does it mean?", "O que significa?"),
        Topic::Code => t(
            lang,
            "What does it look for in the code?",
            "O que ele procura no código?",
        ),
        Topic::Attack => t(
            lang,
            "How would someone attack it?",
            "Como alguém atacaria?",
        ),
        Topic::Fix => t(lang, "How do I fix it?", "Como eu corrijo?"),
        Topic::FalsePositive => t(
            lang,
            "What if it is a false positive?",
            "E se for um falso positivo?",
        ),
    }
}

/// The answer to one topic, wrapped for the terminal.
fn answer(r: &CompiledRule, topic: Topic, lang: Lang, today_plus_90: &str) -> String {
    let rule = &r.rule;
    let mut out = String::new();
    let pad = " ".repeat(COL);
    let _ = writeln!(
        out,
        "\n{pad}{}",
        paint(dim().bold(), &question(topic, lang))
    );
    match topic {
        Topic::What => out.push_str(&wrap(rule.explanation.plain.get(lang), COL, Style::new())),
        Topic::Code => out.push_str(&wrap(rule.explain.get(lang), COL, Style::new())),
        Topic::Attack => out.push_str(&wrap(rule.attack.get(lang), COL, Style::new())),
        Topic::Fix => {
            out.push_str(&wrap(rule.fix.get(lang), COL, Style::new()));
            if rule.autofix.is_some() {
                let _ = writeln!(
                    out,
                    "{pad}{} {}",
                    paint(green(), "✓"),
                    t(
                        lang,
                        &format!("Automatic fix: lockpick fix --rule {}", rule.id),
                        &format!("Correção automática: lockpick fix --rule {}", rule.id),
                    )
                );
            }
        }
        Topic::FalsePositive => {
            let sure = match rule.confidence {
                Confidence::High => t(lang, "high", "alta"),
                Confidence::Medium => t(lang, "medium", "média"),
                Confidence::Low => t(lang, "low", "baixa"),
            };
            out.push_str(&wrap(
                &t(
                    lang,
                    &format!(
                        "This rule's confidence is {sure}; in test, example and fixture files it is lowered. \
                         Run `lockpick scan --verbose` to see, under \"seen\", exactly what made each finding. \
                         If it is wrong, record an exception with a reason and an end date in lockpick.toml \
                         (it comes back in the report the day after it ends):"
                    ),
                    &format!(
                        "A confiança desta regra é {sure}; em arquivos de teste, exemplo e fixture ela é reduzida. \
                         Rode `lockpick scan --verbose` para ver, em \"visto\", exatamente o que gerou cada achado. \
                         Se estiver errado, registre uma exceção com motivo e data de fim no lockpick.toml \
                         (ela volta ao relatório no dia seguinte ao fim):"
                    ),
                ),
                COL,
                Style::new(),
            ));
            let reason = t(lang, "why this is safe here", "por que isto é seguro aqui");
            for line in [
                "[[exceptions]]".to_string(),
                format!("rule = \"{}\"", rule.id),
                "path = \"src/legacy/**\"".to_string(),
                format!("reason = \"{reason}\""),
                format!("expires = \"{today_plus_90}\""),
            ] {
                let _ = writeln!(out, "{pad}  {}", paint(dim(), &line));
            }
        }
    }
    out
}

/// The whole reply: the rule's title, then the answer to the question, or
/// every answer when the question is empty or matches nothing.
pub fn reply(r: &CompiledRule, q: &str, lang: Lang) -> String {
    let in_90 = osvdb::date(osvdb::now() + 90 * 86_400);
    let mut out = String::new();
    let _ = writeln!(
        out,
        "\n  {}  {}",
        paint(dim(), &r.rule.id),
        paint(bold(), r.rule.title.get(lang))
    );
    let picked = (!q.trim().is_empty()).then(|| topic(q)).flatten();
    if !q.trim().is_empty() && picked.is_none() {
        out.push_str(&wrap(
            &t(
                lang,
                "Lockpick answers from the rule itself, offline. It did not recognise that question, so here is everything it knows:",
                "O Lockpick responde a partir da própria regra, sem internet. Ele não reconheceu a pergunta, então aqui está tudo o que sabe:",
            ),
            COL,
            dim(),
        ));
    }
    match picked {
        Some(topic) => out.push_str(&answer(r, topic, lang, &in_90)),
        None => {
            for topic in ALL {
                out.push_str(&answer(r, topic, lang, &in_90));
            }
        }
    }
    let _ = writeln!(out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn questions_pick_a_topic_in_both_languages() {
        assert_eq!(topic("how do I fix this?"), Some(Topic::Fix));
        assert_eq!(topic("Como eu corrijo?"), Some(Topic::Fix));
        assert_eq!(topic("como atacam isso"), Some(Topic::Attack));
        assert_eq!(
            topic("is this a false positive"),
            Some(Topic::FalsePositive)
        );
        assert_eq!(topic("E se for EXCEÇÃO?"), Some(Topic::FalsePositive));
        assert_eq!(topic("o que significa"), Some(Topic::What));
        assert_eq!(topic("where does it look"), Some(Topic::Code));
        assert_eq!(topic("bom dia"), None);
    }

    #[test]
    fn every_rule_answers_every_topic() {
        let rules = lockpick_engine::builtin_rules();
        for r in &rules.rules {
            for lang in [Lang::En, Lang::Pt] {
                let all = reply(r, "", lang);
                assert!(all.contains(&r.rule.id));
                assert!(all.contains("[[exceptions]]"), "{}", r.rule.id);
                let one = reply(r, "how to fix", lang);
                assert!(one.len() < all.len(), "{}", r.rule.id);
            }
        }
    }
}
