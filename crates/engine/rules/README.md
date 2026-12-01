# Rule format 2

Every `LP-*.yaml` file here is one rule, embedded into the engine at build
time. The engine refuses to load a rule that misses a required field, so a
broken rule fails `cargo test` and CI.

```yaml
# SPDX-License-Identifier: AGPL-3.0-only
format: 2                      # the only format this engine reads
id: LP-SUPA-007                # LP-<AREA>-<NNN>, never reused
name: kebab-case-name
severity: critical | high | medium | low | info
category: data | secrets | auth | payments | dependencies | config | ai-cost | privacy | other
confidence: high               # optional: high (default), medium, low
stack: [supabase, postgres]    # or [any]; see STACKS in src/rule.rs
cwe: [CWE-426]                 # at least one
owasp: [A01:2021]              # Top 10 2021 (A01..A10) or API Top 10 2023 (API1..API10)
lgpd: false                    # true when a finding can expose personal data
title: { en: ..., pt: ... }
explain:
  plain: { en: ..., pt: ... }  # for someone who does not code
  dev:   { en: ..., pt: ... }  # what the code does wrong and how to fix it
  audit: { en: ..., pt: ... }  # weakness, preconditions, what Lockpick checks and misses
attack: { en: ..., pt: ... }   # how an attacker uses it, one or two sentences
fix: { en: ..., pt: ... }
references: [https://...]      # https only
autofix: fixer-name            # optional
detect:
  - kind: builtin              # or regex, secret, query (see src/rule.rs)
    name: postgres-definer-search-path
tests:
  positive:                    # each case must produce a finding of this rule
    - name: short description
      files:
        path/in/project.sql: |
          ...
  negative:                    # no case may produce a finding of this rule
    - files: { ... }
```

Rules for writing them:

- The three explanation levels are written for different readers and must
  differ. `plain` has no jargon; `audit` says what is not checked.
- Every rule has at least one positive and one negative case. A false
  positive found in a real project becomes a negative case.
- Test files may use `{{FILL:N}}`, `{{FILLU:N}}`, `{{JWT:role}}` and
  `{{PEM}}` so that no real-looking secret is committed (see
  `src/testing.rs`).
