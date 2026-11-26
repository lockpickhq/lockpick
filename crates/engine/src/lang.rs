// SPDX-License-Identifier: AGPL-3.0-only
//! tree-sitter grammars and per-thread parsers.

use std::cell::RefCell;
use tree_sitter::{Language, Parser, Tree};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Grammar {
    JavaScript,
    TypeScript,
    Tsx,
    Sql,
}

impl Grammar {
    /// Grammars used by code (`query`) detectors.
    pub const CODE: [Grammar; 3] = [Grammar::JavaScript, Grammar::TypeScript, Grammar::Tsx];

    pub fn language(self) -> Language {
        match self {
            Grammar::JavaScript => tree_sitter_javascript::LANGUAGE.into(),
            Grammar::TypeScript => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            Grammar::Tsx => tree_sitter_typescript::LANGUAGE_TSX.into(),
            Grammar::Sql => tree_sitter_sequel::LANGUAGE.into(),
        }
    }

    pub fn for_path(rel: &str) -> Option<Grammar> {
        let ext = rel.rsplit('.').next()?.to_ascii_lowercase();
        Some(match ext.as_str() {
            "js" | "jsx" | "mjs" | "cjs" => Grammar::JavaScript,
            "ts" | "mts" | "cts" => Grammar::TypeScript,
            "tsx" => Grammar::Tsx,
            "sql" => Grammar::Sql,
            _ => return None,
        })
    }
}

thread_local! {
    static PARSERS: RefCell<Vec<(Grammar, Parser)>> = const { RefCell::new(Vec::new()) };
}

/// Parses `src` with a cached parser for this thread.
pub fn parse(g: Grammar, src: &str) -> Option<Tree> {
    PARSERS.with(|cell| {
        let mut parsers = cell.borrow_mut();
        let idx = match parsers.iter().position(|(pg, _)| *pg == g) {
            Some(i) => i,
            None => {
                let mut p = Parser::new();
                p.set_language(&g.language()).ok()?;
                parsers.push((g, p));
                parsers.len() - 1
            }
        };
        parsers[idx].1.parse(src, None)
    })
}
