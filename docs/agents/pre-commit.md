# Pre-commit hook

```sh
lockpick hook install     # in your repository
lockpick hook uninstall   # removes only what install added
```

On every `git commit`, `lockpick hook run` checks **what is about to be
committed**: the project as it is on disk with each staged file replaced by
its staged content, reporting only findings in staged files. Project-wide
rules (the Supabase migration replay, for example) still see the whole
project, so a staged migration that creates a table without RLS is caught.

A critical or high finding blocks the commit (exit code 1). Anything lower
is listed and the commit goes through.

## What install does

| Your repository has | `install` |
|---|---|
| nothing special | writes `.git/hooks/pre-commit` (respects `core.hooksPath` inside the repository) |
| `.husky/` | adds a marked block to `.husky/pre-commit` |
| `lefthook.yml` | prints the lines to add; it does not edit your YAML |

It never overwrites a hook it did not write: if `.git/hooks/pre-commit`
already exists, add `lockpick hook run || exit 1` to it yourself. It also
refuses a `core.hooksPath` outside the repository (a global hooks folder),
since that would change every repository on the machine.

### Husky

```sh
# .husky/pre-commit (what install adds)
# >>> lockpick (added by `lockpick hook install`)
lockpick hook run || exit 1
# <<< lockpick
```

### lefthook

```yaml
# lefthook.yml
pre-commit:
  commands:
    lockpick:
      run: lockpick hook run
```

## The `<lockpick-fix>` block

When the commit is blocked, the output ends with a block written for an
agent to act on:

```text
lockpick: commit blocked: 4 finding(s) in staged files

  CRITICAL LP-SEC-001  Supabase service_role key exposed
           .env:2
           1) In Supabase, go to Project Settings > API keys and roll (rotate) the service_role / secret key now. …

  CRITICAL LP-SEC-009  Secret stored in a public (browser) environment variable: NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY is inlined into the JavaScript sent to every browser.
           .env:2
           lib/admin.ts:2
           Rename the variable without the public prefix (lockpick fix does it), rotate the key because it was already published, …

  HIGH     LP-SEC-010  .env file with secrets goes into git: `.env` is committed to git with: NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY.
           .env:2
           Add `.env*` (and `!.env.example`) to .gitignore, run `git rm --cached <file>`, rotate every key listed, …

<lockpick-fix version="1">
apply: lockpick fix --rule LP-SEC-009 --yes && git add -- .env lib/admin.ts
files: .env, lib/admin.ts
manual: .env:2: move this key to a server-only environment variable and call the provider from a server route.
manual: NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY was renamed to SUPABASE_SERVICE_ROLE_KEY, so the bundler stops putting it in the browser. Rotate the key (it was already published), then rebuild and redeploy.
diff (secret values masked; run the apply command rather than copying masked lines):
--- a/.env
+++ b/.env
@@ -1,2 +1,2 @@
 NEXT_PUBLIC_SUPABASE_URL=https://lkpkdemoexample00000.supabase.co
-NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY=eyJhbGciOi…lYWw
+SUPABASE_SERVICE_ROLE_KEY=eyJhbGciOi…lYWw
--- a/lib/admin.ts
+++ b/lib/admin.ts
@@ -1,2 +1,2 @@
 import { createClient } from '@supabase/supabase-js'
-export const admin = createClient(process.env.NEXT_PUBLIC_SUPABASE_URL!, process.env.NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY!)
+export const admin = createClient(process.env.NEXT_PUBLIC_SUPABASE_URL!, process.env.SUPABASE_SERVICE_ROLE_KEY!)
then: git commit again; the hook re-checks the staged files
</lockpick-fix>

Fix the findings and commit again. Bypassing the hook (--no-verify) commits the hole.
```

This is the real output for a commit that stages a `.env` with
`NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY` and a file that reads it (from the
crate's end-to-end test; the fix hints are cut here with `…`).

Lines, in order:

| Line | Meaning |
|---|---|
| `apply:` | The command that writes the verified fix and stages it, or `none (…)` with the reason |
| `files:` | Files the fix changes |
| `manual:` | What only a person can do (rotate a key, redeploy). One line each |
| `diff …:` | The patch, secrets masked: for review, not for copying |
| `explain:` | When there is no automatic fix: the command that explains how to fix by hand |
| `then:` | Commit again |

No patch is offered when a blocking file has unstaged changes (the patch is
built from the file on disk, which is not what is being committed): stage or
stash those changes and commit again.

## Speed

The hook reads staged content with git plumbing calls and scans with the
bundled rules: the end-to-end test above runs in about 300 ms on a debug
build. The incremental cache (C6) is what brings big repositories under the
300 ms target.

## Safety

The hook runs git only through plumbing commands that never touch the work
tree (`diff-index --cached`, `ls-files --stage`, `cat-file --batch`), with
`core.fsmonitor` off, so no filter, textconv, external diff or pager
configured in the repository runs.
