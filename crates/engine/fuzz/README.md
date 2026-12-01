# Fuzzing the Lockpick engine

Lockpick opens projects written by someone else and, when asked, writes to
them. Every parser that reads that project is attack surface, so each one has a
[cargo-fuzz](https://rust-fuzz.github.io/book/cargo-fuzz.html) target here.

| Target | What it feeds | Properties checked (besides "never panics") |
|---|---|---|
| `sql_replay` | one migration to the Supabase schema replay (RLS, policies, views) | findings point at real lines; snippets never show a `service_role` key |
| `lockfile` | npm, pnpm, yarn, bun lockfiles and `package.json` to the OSV lookup | same |
| `rule_loader` | a custom rule set as JSON (the bundled rules' format) to `RuleSet::from_rules` (validation, regexes, globs, tree-sitter queries), then runs it on a sample file | a rule set that compiles runs without panicking; seeds are the 27 bundled rules |
| `secrets` | the masking, entropy, JWT and env-name helpers | a mask keeps at most a third of a key; short keys are fully hidden; `mask_all` never leaves a `service_role` key |
| `safe_paths` | `safe_fs::check_rel`, the gate of every write | whatever it accepts is relative with no `..` and no NUL; on Windows also no `..` behind `\` and no drive (CI replays it there) |
| `scan_project` | a small multi-file project to every rule | same as `sql_replay` |
| `fix_plan` | a small project **on disk**: scan, plan, `apply_tx` with backup, plan again, undo | the transaction writes exactly the plan's files, leaves no pending journal and refuses a stale token; nothing outside the root changes; CRLF stays CRLF and a BOM stays first; planning right after a fix does not patch the same file for the same rule (idempotent); undo restores every byte |

The harnesses live in `src/lib.rs`; `fuzz_targets/*.rs` are one-line wrappers,
so the stable test below runs exactly what libFuzzer runs.

## Inputs

Inputs may use the fixture placeholders of `lockpick_engine::testing::expand`
(`{{JWT:service_role}}`, `{{FILL:40}}`, `{{PEM}}`), expanded before use. The
corpus therefore holds realistic keys without a single credential-shaped string
in git. Multi-file inputs (`scan_project`, `fix_plan`) look like this:

```text
=== supabase/migrations/0001_init.sql
create table public.notes (id uuid primary key);
=== lib/admin.ts
export const admin = createClient(url, "{{JWT:service_role}}");
```

`corpus/<target>/` keeps only named seeds: `hand-*` (written by hand, for edge
cases such as CRLF, BOM, dollar quotes), `rule-*` (generated from the bundled
rules' test cases) and `regress-*` (minimized reproducers of bugs we fixed).
Whatever libFuzzer adds is ignored by git.

## Running

On stable, no C++ toolchain needed (this is what every PR runs):

```sh
cd crates/engine/fuzz
cargo test --no-default-features                    # corpus + 40 mutations per target
LOCKPICK_FUZZ_ITERS=5000 cargo test --release --no-default-features mutation_smoke
cargo test --no-default-features -- --ignored write_seeds   # after changing rule tests
```

With libFuzzer (nightly, Linux or macOS):

```sh
cargo install cargo-fuzz
cd crates/engine
cargo +nightly fuzz run fix_plan -- -dict=fuzz/fuzz.dict -max_total_time=600
```

A crash lands in `fuzz/artifacts/<target>/`. Minimize it
(`cargo +nightly fuzz tmin <target> <file>`), copy it to
`corpus/<target>/regress-<short-name>`, fix the engine, and the stable replay
keeps it fixed.

## In CI

- Every PR: the stable replay and mutation pass on Linux and Windows (`fuzz replay`).
- Nightly: each target under libFuzzer for 10 minutes (`fuzz <target>`), with
  the corpus cached between nights. A crash fails the run and uploads the
  reproducer as an artifact; reproducers can hold expanded fixture keys only,
  never real ones.
