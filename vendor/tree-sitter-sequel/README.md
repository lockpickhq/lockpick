# tree-sitter-sequel, compacted

The SQL grammar Lockpick parses migrations with: [tree-sitter-sequel]
0.3.13 (MIT, Derek Stride), with the generated parse tables rewritten to
take a third of the space. The root `Cargo.toml` swaps it in for the
crates.io crate with `[patch.crates-io]`, so every build from this
repository (the release binaries, CI) uses it. `cargo install lockpick-cli`
from crates.io gets the upstream crate: same parses, a binary about 8 MB
larger.

Why (C15): the upstream `parser.c` stores 6,237 parse states as full rows,
one `u16` per grammar symbol (820), almost all zero. That table alone is
10 MB, about half of the CLI. `compact.py` turns all but the first 600 rows
into tree-sitter's "small state" form (only the non-zero entries, grouped by
value), which the tree-sitter runtime already reads. The SQL tables go from
12.4 MB to 4.3 MB.

What changes and what does not:

- Every lookup returns the same value, so every tree is the same. Checked
  on 25,486 inputs (the upstream test corpus, Supabase migrations, and
  truncated or garbled copies of them; 18,034 with syntax errors): 0
  different trees.
- Parsing SQL is about 2% slower (a small state is a short scan instead of
  an index). The 600 rows kept large are the first ones, the busiest.
- `src/scanner.c`, `src/tree_sitter/parser.h` and `LICENSE` are the
  upstream files, unchanged. `lib.rs` exposes only `LANGUAGE`.

`src/parser.c` is generated. Do not edit it; run

```sh
sh vendor/tree-sitter-sequel/regen.sh          # rewrite it
sh vendor/tree-sitter-sequel/regen.sh --check  # CI: it matches upstream
```

which downloads the crate from crates.io, checks its SHA-256 (the one
`Cargo.lock` had) and runs `compact.py`.

[tree-sitter-sequel]: https://crates.io/crates/tree-sitter-sequel
