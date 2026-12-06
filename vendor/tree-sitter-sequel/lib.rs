//! The SQL grammar of [tree-sitter-sequel] 0.3.13, with the parse tables
//! compacted (C15). Only [`LANGUAGE`] is kept: the engine uses nothing else.
//!
//! [tree-sitter-sequel]: https://crates.io/crates/tree-sitter-sequel

use tree_sitter_language::LanguageFn;

extern "C" {
    fn tree_sitter_sql() -> *const ();
}

/// The tree-sitter [`LanguageFn`] for this grammar.
pub const LANGUAGE: LanguageFn = unsafe { LanguageFn::from_raw(tree_sitter_sql) };
