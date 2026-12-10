# Contributing to Lockpick

Thanks for helping pick locks before attackers do. The most valuable
contribution is a **new rule** for a mistake you have seen in a real
AI-built app. This guide shows how to write one in about 15 minutes.

_Português: as regras seguem o mesmo formato; escreva os textos `en` e `pt`._

## Before your first pull request: the CLA

Lockpick is AGPL-3.0 with a commercial option, so every contributor signs
the [Contributor License Agreement](CLA.md). You keep the copyright; the CLA
lets the project also offer a commercial license, and promises your
contribution stays open source. On your first pull request a bot comment
asks you to sign with one reply comment; the `CLA` check turns green after. Contributors under 18 sign together with
a parent or guardian.

How the check runs, and why it may wait on a first pull request:

- On every push to a pull request, the `CLA (pull request)` workflow runs and
  hands over to the `CLA` workflow, which checks the authors. GitHub holds a
  **first-time contributor's** workflow runs until a maintainer clicks
  "Approve and run", so on your very first pull request the bot comment and
  the `CLA` status only appear after that approval.
- Comments need no approval: posting the signing phrase, or `recheck`, runs
  the check at once, even while that approval is pending.
- Who must sign: you (the account that opened the pull request) and the
  GitHub account of every commit's author. A commit's author account comes
  from its email, which anyone can set, so an unsigned (unverified) commit
  naming a maintainer still needs that person's signature; sign your commits
  or author them yourself.
- A pull request with 250 commits or more cannot be checked (GitHub lists at
  most 250): squash it or split it.

Security problems in Lockpick itself: see [SECURITY.md](SECURITY.md), never
a public issue.

## Setup

```sh
git clone https://github.com/lockpickhq/lockpick && cd lockpick
cargo test --workspace          # all rule test cases, examples, CLI
cargo run -- scan examples/next-supabase-vulnerable
```

[rustup](https://rustup.rs) and a C compiler (for the tree-sitter grammars)
are all you need: rustup installs the exact compiler pinned in
`rust-toolchain.toml` on the first build.

## Anatomy of a rule

Rules live in [`crates/engine/rules/`](crates/engine/rules), one YAML file
per rule, named after its id. They are compiled into the binary, so the CLI
works offline.

```yaml
# SPDX-License-Identifier: AGPL-3.0-only
id: LP-FB-003                # LP-<AREA>-<NNN>, never reused
name: realtime-database-rules-open
severity: critical           # critical | high | medium | low | info
category: firebase
confidence: high             # high (default) | medium | low
title:                       # one plain sentence, no jargon
  en: Firebase Realtime Database open to everyone
  pt: Firebase Realtime Database aberto para todo mundo
explain:                     # what an attacker can do, for a non-programmer
  en: >
    ...
  pt: >
    ...
fix:                         # concrete steps, with the exact code or command
  en: >
    ...
  pt: >
    ...
references:
  - https://firebase.google.com/docs/database/security
autofix: enable-rls          # optional, only for rules with a fixer in fix.rs
detect:
  - kind: regex
    files: ['**/database.rules.json']
    pattern: '"\.(?P<op>read|write)"\s*:\s*(?:true|"true")'
    message:                 # optional; {name} inserts a named capture
      en: "Anyone can {op} the database."
      pt: "Qualquer pessoa pode fazer {op} no banco."
tests:
  vulnerable:                # each case MUST produce a finding of this rule
    - files:
        database.rules.json: |
          { "rules": { ".read": true } }
  safe:                      # each case MUST NOT produce one
    - files:
        database.rules.json: |
          { "rules": { ".read": "auth != null" } }
```

### Detector kinds

| kind | use it for | key fields |
|---|---|---|
| `regex` | config files, rules files, simple code patterns | `pattern`, `mask`, `message`, `once_per_file` |
| `secret` | API keys and tokens | `pattern` with a `(?P<secret>...)` group, `jwt_role`, `min_entropy`, `env_name` |
| `query` | code structure (JS/TS/TSX), via [tree-sitter queries](https://tree-sitter.github.io/tree-sitter/using-parsers/queries/) | `query` with a `@report` capture; `unless`, a query run inside the `@body` capture that drops the match (a `@used` capture there must be read again later) |
| `builtin` | checks that need the whole project (SQL migrations, lockfiles, headers) | `name` (see `BUILTINS` in `rule.rs`) |

All kinds except `builtin` accept file filters:

- `files` / `exclude`: globs on the path relative to the scanned folder;
- `file_must_match` / `file_must_not_match`: regexes on the whole file (cheap
  pre-filters; always add one before a `query` so most files are not parsed);
- `scope: client | server | any`: `client` means code that reaches the
  browser (build output, `"use client"` files, Vite `src/`);
- `include_bundles`: also look in `dist/`, `.next/static/` (secrets always do);
- `committed_only`: skip files git ignores.

Secret detectors automatically: skip placeholders (`your-key-here`, `xxxx`),
skip git-ignored `.env` files (the right place for secrets), raise severity to
critical when the file ships to the browser, and mask the key in every output.

### Test fixtures must never contain real-looking credentials

Write placeholders that are expanded only at test time, so GitHub push
protection and other scanners never see a key in this repository:

- `{{FILL:N}}` / `{{FILLU:N}}`: N random letters and digits (uppercase);
- `{{JWT:service_role}}`: a fake JWT with that `role` claim;
- `{{PEM}}`: the `-----BEGIN PRIVATE KEY-----` line.

Example: `apiKey: "sk-proj-{{FILL:64}}"`.

## Checklist for a new rule

1. Copy a similar rule file, give it the next free id in its area.
2. Write `title`, `explain` and `fix` in **both** English and Portuguese, for
   someone who has never heard of RLS. Say what an attacker can do, not
   "vulnerability detected". Never promise an app is "100% secure".
3. Add at least one `vulnerable` and one `safe` test case. Add a safe case
   for every false positive you can imagine.
4. `cargo test --workspace` (runs every case of every rule, and checks that
   the `*-safe` example apps still have zero findings).
5. `cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings`.
6. If the rule reproduces a pattern from a real app, add a case to the
   precision benchmark too ([`bench/`](bench/README.md)), so its precision
   and recall are tracked from day one.

No time to write the rule? Open a
[new rule issue](https://github.com/lockpickhq/lockpick/issues/new?template=new-rule.yml)
with a vulnerable and a safe snippet; that is most of the work.

## False positives and missed problems

A finding that is wrong (false positive) or a real hole Lockpick did not see
(false negative) is a bug in a rule, and the fix is always a test first:

1. Reduce the case to the smallest files that still show it. Fake keys only
   (see the placeholders above).
2. Open a [false positive issue](https://github.com/lockpickhq/lockpick/issues/new?template=false-positive.yml)
   with the rule id (`LP-...`), the snippet and why it is safe, or a
   [bug report](https://github.com/lockpickhq/lockpick/issues/new?template=bug.yml)
   for a missed problem.
3. In the fix, add the snippet to the rule's `tests:` (a `safe` case for a
   false positive, a `vulnerable` case for a miss), then change the rule
   until `cargo test --workspace` passes. The case stays, so the bug cannot
   come back.
4. Prefer narrowing the rule (a `file_must_not_match`, a tighter query) over
   lowering its `confidence`; lower it only when the pattern really is
   ambiguous without running the app.

To keep a finding you have reviewed out of your own reports without changing
the rule, use a `lockpick-ignore` comment or `.lockpickignore` (see the
README, "Usage").

## Other contributions

- **Fixers** (`crates/engine/src/fix.rs`): a fixer builds a patch and the CLI
  re-scans with it applied; a fixer is only accepted with a test that proves
  the finding closes (see `crates/engine/tests/examples.rs`).
- **Advisories**: `crates/engine/data/osv/` holds a small offline OSV snapshot.
  Add an entry only with its official GHSA/CVE id and exact ranges.
- **Examples**: `examples/` holds intentionally vulnerable apps and their
  fixed twins. Fake keys only.

## Style

Match the surrounding code. Every source file starts with
`// SPDX-License-Identifier: AGPL-3.0-only` (or `#` in YAML). Commits: short
imperative subject in English.

By contributing you agree to follow the [Code of Conduct](CODE_OF_CONDUCT.md).
