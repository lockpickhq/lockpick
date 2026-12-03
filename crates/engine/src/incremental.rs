// SPDX-License-Identifier: AGPL-3.0-only
//! Work shared by the project-wide analyzers of one scan (M-P1).
//!
//! The Supabase analyzers (RLS, policies, views, `SECURITY DEFINER`) and the
//! report stats each replay every migration. Splitting the SQL into
//! statements is the expensive part of a replay: the tree-sitter SQL
//! grammar is slow, and a project like R2 (98 migrations) used to be parsed
//! six times per scan, one file after the other. Here it is parsed once per
//! scan, all files in parallel, the first time any analyzer asks; every
//! later replay reuses the same statement ranges.
//!
//! Only byte ranges are kept, in memory, for the life of the [`Project`];
//! nothing here touches the disk. The ranges are exactly what the analyzers
//! computed on their own before, so results cannot change (tested below and
//! by `cache::equivalence`).

use crate::lang::{self, Grammar};
use crate::project::{FileKind, Project, SourceFile};
use rayon::prelude::*;
use std::sync::OnceLock;

/// Byte ranges of the statements of one SQL file.
type Ranges = Vec<(usize, usize)>;

/// Statement ranges of every migration, computed on first use.
#[derive(Default)]
pub struct SqlIndex {
    /// `(index in project.files, ranges)`, in path order.
    split: OnceLock<Vec<(usize, Ranges)>>,
}

impl SqlIndex {
    /// `(index in project.files, statement byte ranges)` for every SQL file
    /// outside build output, in path order (migration timestamps sort
    /// naturally, so this is replay order).
    pub fn statements<'p>(&self, project: &'p Project) -> Vec<(&'p SourceFile, &[(usize, usize)])> {
        // Not `get_or_init`: the split runs on rayon, and a worker waiting
        // for it may steal another analyzer that asks for the same index,
        // which would wait on itself. Two first callers at once may both
        // split; the first stored wins and the results are equal.
        let split = match self.split.get() {
            Some(s) => s,
            None => {
                let fresh = project
                    .files
                    .par_iter()
                    .enumerate()
                    .filter(|(_, f)| f.kind == FileKind::Sql && !f.in_bundle)
                    .map(|(i, f)| (i, split_sql(&f.content)))
                    .collect();
                let _ = self.split.set(fresh);
                self.split.get().expect("just set")
            }
        };
        split
            .iter()
            .map(|(i, ranges)| (&project.files[*i], ranges.as_slice()))
            .collect()
    }
}

/// Byte ranges of the statements in `src`, using the tree-sitter SQL
/// grammar, which copes with `$$` function bodies, strings and comments.
/// Ranges include the trailing `;` and may start with whitespace.
pub fn split_sql(src: &str) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let Some(tree) = lang::parse(Grammar::Sql, src) else {
        return ranges;
    };
    let root = tree.root_node();
    let mut cur = root.walk();
    // Start of an unparsed statement still waiting for its `;`: the
    // grammar can stop in the middle of one (`alter function f()`)
    // and parse the rest (`set search_path = x`) as a statement.
    let mut open: Option<usize> = None;
    for child in root.children(&mut cur) {
        if matches!(child.kind(), "comment" | "marginalia") {
            continue;
        }
        if child.kind() == ";" {
            if let Some(start) = open.take() {
                ranges.push((start, child.end_byte()));
            }
            continue;
        }
        if child.kind() == "ERROR" {
            // Unparsed region: fall back to splitting on `;`.
            let mut pos = child.start_byte();
            for piece in src[child.byte_range()].split_inclusive(';') {
                let start = open.take().unwrap_or(pos);
                pos += piece.len();
                if piece.ends_with(';') {
                    ranges.push((start, pos));
                } else {
                    open = Some(start);
                }
            }
        } else if open.is_none() {
            ranges.push((child.start_byte(), child.end_byte()));
        }
    }
    if let Some(start) = open {
        ranges.push((start, src.len()));
    }
    ranges
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::LoadOptions;

    #[test]
    fn splits_like_the_grammar_with_fallbacks() {
        let src = "create table a (id int);\n-- note\ncreate function f() returns int as $$ select 1; $$ language sql;\nalter function f() set search_path = '';\n";
        let parts: Vec<&str> = split_sql(src)
            .into_iter()
            .map(|(s, e)| src[s..e].trim().trim_end_matches(';').trim_end())
            .collect();
        assert_eq!(parts[0], "create table a (id int)");
        assert_eq!(parts.len(), 3);
        assert!(parts[1].starts_with("create function f()") && parts[1].ends_with("language sql"));
        assert_eq!(
            parts.last().unwrap(),
            &"alter function f() set search_path = ''"
        );
    }

    #[test]
    fn indexes_sql_files_once_in_path_order() {
        let dir = tempfile::tempdir().unwrap();
        let m = dir.path().join("supabase/migrations");
        std::fs::create_dir_all(&m).unwrap();
        std::fs::write(m.join("2_b.sql"), "create table b (id int);").unwrap();
        std::fs::write(m.join("1_a.sql"), "create table a (id int); drop table a;").unwrap();
        std::fs::write(dir.path().join("x.ts"), "export {}").unwrap();
        let p = Project::load(dir.path(), &LoadOptions::default()).unwrap();
        let idx = SqlIndex::default();
        let first = idx.statements(&p);
        let names: Vec<(&str, usize)> = first
            .iter()
            .map(|(f, r)| (f.rel.as_str(), r.len()))
            .collect();
        assert_eq!(
            names,
            [
                ("supabase/migrations/1_a.sql", 2),
                ("supabase/migrations/2_b.sql", 1)
            ]
        );
        // The second call reuses the first split.
        let again = idx.statements(&p);
        assert!(std::ptr::eq(first[0].1, again[0].1));
    }
}
