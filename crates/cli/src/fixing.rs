// SPDX-License-Identifier: AGPL-3.0-only
//! `lockpick fix` patch by patch (C8), like `git add -p`: each file's diff,
//! then `y` take it, `n` skip it, `a` take it and every one after, `d` skip
//! it and every one after, `q` quit without writing anything.
//!
//! The patches taken become one plan, re-verified on its own (a patch can
//! depend on another), then written in one transaction with a backup.

use lockpick_engine::fix::FixPlan;
use lockpick_engine::{Lang, Report};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Yes,
    No,
    All,
    Done,
    Quit,
}

/// One answer as typed; `None` asks again. Portuguese letters work too
/// (`s` sim, `t` todos).
pub fn parse(input: &str) -> Option<Answer> {
    match input.trim().to_lowercase().as_str() {
        "y" | "yes" | "s" | "sim" => Some(Answer::Yes),
        "n" | "no" | "não" | "nao" => Some(Answer::No),
        "a" | "all" | "t" | "todos" => Some(Answer::All),
        "d" | "done" => Some(Answer::Done),
        "q" | "quit" | "sair" => Some(Answer::Quit),
        _ => None,
    }
}

/// The patches taken (by index), after asking about each one. `None`: the
/// user quit, so nothing is written.
pub fn choose(
    total: usize,
    mut ask: impl FnMut(usize) -> std::io::Result<Answer>,
) -> std::io::Result<Option<Vec<usize>>> {
    let mut taken = Vec::new();
    let mut i = 0;
    while i < total {
        match ask(i)? {
            Answer::Yes => taken.push(i),
            Answer::No => {}
            Answer::All => {
                taken.extend(i..total);
                break;
            }
            Answer::Done => break,
            Answer::Quit => return Ok(None),
        }
        i += 1;
    }
    Ok(Some(taken))
}

/// The plan with only the patches taken: their notes, the findings their
/// rules target, and their conflicts.
pub fn subset(plan: &FixPlan, taken: &[usize], before: &Report) -> FixPlan {
    let patches: Vec<_> = taken
        .iter()
        .filter_map(|&i| plan.patches.get(i).cloned())
        .collect();
    let rules: BTreeSet<&str> = patches
        .iter()
        .flat_map(|p| p.rules.iter().map(String::as_str))
        .collect();
    let files: BTreeSet<&str> = patches.iter().map(|p| p.file.as_str()).collect();
    let targeted = before
        .findings
        .iter()
        .filter(|f| plan.targeted.contains(&f.fingerprint) && rules.contains(f.rule_id.as_str()))
        .map(|f| f.fingerprint.clone())
        .collect();
    FixPlan {
        secrets: plan.secrets.clone(),
        notes: plan
            .notes
            .iter()
            .filter(|n| rules.contains(n.rule_id.as_str()))
            .cloned()
            .collect(),
        conflicts: plan
            .conflicts
            .iter()
            .filter(|c| files.contains(c.file.as_str()))
            .cloned()
            .collect(),
        targeted,
        patches,
    }
}

/// Targeted findings still there after the fix (exit 1 when any are).
pub fn left(plan: &FixPlan, after: &Report) -> usize {
    after
        .findings
        .iter()
        .filter(|f| plan.targeted.contains(&f.fingerprint))
        .count()
}

/// The question under each patch.
pub fn prompt(i: usize, total: usize, lang: Lang) -> String {
    use crate::render::{brass, dim, paint, t};
    format!(
        "  {} {} {} ",
        paint(brass(), "?"),
        paint(dim(), &format!("[{}/{total}]", i + 1)),
        t(
            lang,
            "Take this patch? [y,n,a,d,q,?]",
            "Aplicar este patch? [s,n,t,d,q,?]"
        )
    )
}

pub fn help(lang: Lang) -> String {
    crate::render::t(
        lang,
        "    y take this patch · n skip it · a take it and all after · d skip it and all after · q quit, write nothing\n",
        "    s aplicar este · n pular · t aplicar este e os seguintes · d pular este e os seguintes · q sair sem gravar nada\n",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(answers: &[Answer], total: usize) -> Option<Vec<usize>> {
        let mut it = answers.iter();
        choose(total, |_| Ok(*it.next().expect("asked too often"))).unwrap()
    }

    #[test]
    fn answers_like_git_add_p() {
        use Answer::*;
        assert_eq!(run(&[Yes, No, Yes], 3), Some(vec![0, 2]));
        assert_eq!(run(&[No, All], 4), Some(vec![1, 2, 3]));
        assert_eq!(run(&[Yes, Done], 4), Some(vec![0]));
        assert_eq!(run(&[Yes, Quit], 4), None);
        assert_eq!(run(&[], 0), Some(vec![]));
    }

    #[test]
    fn parses_both_languages() {
        assert_eq!(parse(" Y\n"), Some(Answer::Yes));
        assert_eq!(parse("s"), Some(Answer::Yes));
        assert_eq!(parse("t"), Some(Answer::All));
        assert_eq!(parse("q"), Some(Answer::Quit));
        assert_eq!(parse(""), None);
        assert_eq!(parse("?"), None);
    }
}
