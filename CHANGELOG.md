# Changelog

All notable changes to Lockpick are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow
[Semantic Versioning](https://semver.org/). Until 1.0, minor versions may
change rule ids, output formats or flags; every such change is listed here.

## [Unreleased]

## [0.5.0] - 2026-12-29

### Added

- **Desktop: "Ask your AI to fix it"**: every problem has a text to paste
  into the AI tool the app was built with, and "Check again" tells a fix
  from a hidden problem.
- **Desktop: "Can I publish?"**: a short checklist on the overview, with what
  was checked and what was not.
- **Desktop installer for Windows**: per user, no admin, in English or
  Portuguese, with a first-run question about network access and a notice
  when the version is old.

### Changed

- **Desktop: new look for every screen**, a darker dark theme, plain words,
  and a new logo in the app, its icons and the reports.

### Security

- Desktop security fixes (S1 to S8): secrets are masked before they reach the
  window, and the window's permissions are narrower.
- `zbus` updated (RUSTSEC-2026-0724); yanked `field-offset` replaced.

### Fixed

- **Desktop: updates can be installed from the app.** 0.3.1 said a newer
  version was available but had no button to install it. From 0.3.1,
  download and run the 0.5.0 installer once (your data stays); from 0.5.0
  on, use "Update and restart".
- **Desktop: "Fix all" counts what it really fixes.** The button, the
  sidebar and the screen now say the same number of places; a key that is
  already in `.env` is no longer shown as fixed automatically.
- **Desktop: long project names** end in an ellipsis instead of pushing
  the sidebar and the lists sideways.
- **Desktop, big windows**: bigger text and wider columns.
- **Plain words for the dependency finding** (the attack path and how to
  fix it), in every output.
- **Desktop: the predicted score** after fixing no longer leaves out the
  categories that had nothing open, so it agrees with the current score.
- **Desktop, smallest window**: the filter menu, the sidebar and the diff are
  no longer cut.
- **`lockpick init --workflow` wrote a workflow that could not run**: it
  called `npx @lockpickhq/cli@<version>`, and npm has no version after
  0.1.2. The workflow now runs the official action
  (`lockpickhq/lockpick-action`, pinned to a commit), which downloads this
  same version from the releases and checks its signature and SHA-256 first.
  Workflows written before keep failing: run `lockpick init --workflow`
  again after deleting `.github/workflows/lockpick.yml`.

## [0.3.1] - 2026-12-09

### Added

Most of this release follows a community user's suggestion.

- **"Why is this a finding?" and a confidence level on every finding**, in
  the terminal, HTML, Markdown, PDF and JSON reports.
  `scan --min-confidence medium` hides the unsure ones.
- **`scan --git-history`** looks for secrets in every old version of every
  file, on all branches and tags. A key that was deleted is still readable
  there; the finding says which commit added it. Git is only read, with
  every setting that could run a command turned off (`core.fsmonitor`,
  `gpg.program` with `log.showSignature`...). A shallow clone, or a
  history past 20,000 versions, 256 MiB or 2 minutes
  (`--git-history-timeout <seconds>` changes the time), is said in the
  report (JSON `notices` too) and on stderr (`fetch-depth: 0` in CI): the
  newest versions are read first, and the notice says how many were read
  and that older ones were not checked.
- **Exceptions that expire**: `[[exceptions]]` in `lockpick.toml` with a
  reason and an `expires` date, at most a year away. The report and
  `lockpick doctor` warn two weeks before one ends; after that the finding
  is back. A critical or secret rule can only be waived for a `path` or a
  `fingerprint`, never for the whole project. Every exception, and how many
  findings it hid, is in every output (terminal, JSON `hidden`, SARIF,
  Markdown, HTML, PDF): a report with hidden findings never reads as clean,
  and `lockpick ci` warns that a pull request can edit `lockpick.toml`.
  When an exception or a `[paths] ignore` glob hides a critical finding,
  the grade itself says so in every format, the README badge and the
  website chat: `A+ (with 1 critical finding hidden by an exception)`, or
  `hidden by lockpick.toml` for a glob (JSON: `hidden[].critical`).
- **`lockpick ask <rule> "<question>"`** answers what a rule means, how it
  is attacked, how to fix it and what to do about a false positive, from
  the rule itself, offline.
- **`lockpick completions <shell>`** for bash, zsh, fish, PowerShell and
  elvish, and `lockpick fix --interactive` (`-i`) as another name for
  `fix --patch`.
- **`scan --incremental`** skips files that were clean last time (same
  bytes, rules and binary; same report), and `lockpick cache path|clear`.
  The cache's key sits in its folder, so treat that folder as trusted (in
  CI, never restore it from a fork's pull request). `cache clear` deletes
  only files Lockpick wrote, and `LOCKPICK_CACHE_DIR` pointing at a folder
  with other files is not used (a warning on stderr says why).
- **A report says when a check did not run**: SQL with no sign of Supabase
  skips the SUPA checks, and the report now says so, with
  `[project] supabase = true` in `lockpick.toml` to run them (JSON
  `notices`, SARIF, terminal, CI summary, Markdown, HTML, PDF). Scanning
  `supabase/migrations` itself counts as a sign.
- `lockpick init` writes a commented exception example.
- **Truecolor in the terminal**: when the terminal says it can
  (`COLORTERM=truecolor` or Windows Terminal), the CLI and the TUI paint
  with the same colors as the app, with xterm-256 and 16 colors as
  fallbacks. `LOCKPICK_TRUECOLOR=0` turns it off; `NO_COLOR` still keeps
  only words and shapes. The TUI panels have rounded frames.
- **"Ask Lockpick" on the website** (`/chat`, `/pt/chat`): paste a
  `lockpick scan --json` report or a rule id, or type a question, and get
  what the problem is, how it is attacked and how to fix it, from the rule
  texts, with ready-made examples. It runs entirely in the browser: the
  page makes no request after it loads, and a test opens it in Chromium
  and fails if any request leaves, or carries what was pasted. Each rule
  has a playground with its vulnerable code and its fix, taken from the
  rule's own tests.
- **Share an answer as a link**: the data is compressed into the part after
  `#`, which browsers never send to a server. Only rule ids, severities
  and the grade go in; file paths only when you tick the box. Since anyone
  can write a link, a grade opened from one is marked "not verified".
- **`lockpick report --format badge`** writes an SVG grade badge for a
  README, made on your machine: no badge server, no path or finding
  inside. The grade gets a `*` when the settings hide a critical finding.

### Fixed

- **Fewer false positives, found by scanning public starter apps.** Each
  one is now a rule test and part of a corpus of clean projects that CI
  scans on every change:
  - login callbacks (`exchangeCodeForSession`, `verifyOtp`) and routes that
    check the user through a helper such as `getServerProfile()` or
    `requireUser()` are no longer "routes without auth". A callback skips
    only its own handler, in `app/` and in `pages/api`; a mention in a
    comment or a string does not count. A helper counts only when its
    result is tested or used (`const session = await checkAuth(); if
    (!session) throw ...`), not when it is called and thrown away;
  - "AI route without a usage limit" skips routes where each user brings
    their own API key, unless the server's key is the fallback (also read
    as `process.env["..."]`, or any `*_KEY`, `*_SECRET` or `*_TOKEN` after
    `??` or `||`);
  - the fixed local keys printed by `supabase start` (checked by their
    signature, not only their issuer) are not reported as a
    leaked `service_role` key;
  - "table without RLS" and "view bypasses RLS" need signs that the project
    uses Supabase (plain Postgres behind an ORM is not exposed);
  - a read-only open policy on a public catalog (prices, products... with
    only catalog columns) is not reported, and other read-only open tables with no user column, or
    `GRANT ... TO anon` on a table whose RLS lets anon write nothing, get
    low confidence.

- **Releases publish everywhere again.** 0.3.0 reached the GitHub release,
  the install script and Homebrew, but not npm or crates.io. Publishing now
  checks npm trusted publishing before it uploads anything, skips versions
  that are already out, and can be re-run without duplicate uploads.
- **Each release is checked after it ships.** A new step installs the new
  version through npm, the install script, Homebrew and Cargo on Linux,
  macOS and Windows, and fails the release when any of them installs a
  different version.
- **Contributor agreement check runs again** on pull requests, and CI jobs
  that never started because no runner was free are retried automatically.
  The check fails closed when GitHub cannot be read, cannot be passed by
  putting someone else's email on a commit, and never loses a signature;
  runs that a person cancelled are not retried.

### Changed

- The website no longer prefetches pages when a link is hovered or in
  view, so it makes no request you did not click.
- Rules can drop a match with `unless:`, a second query run inside the
  matched handler (see `CONTRIBUTING.md`).
- The Rust crate is `lockpick-cli`: install it with
  `cargo install lockpick-cli`.
- Dependency updates arrive through Dependabot, dependencies are audited
  every day, and every pull request reports scan time against `main`.
- New issue forms for bugs, false positives and rule ideas, and a guide to
  reporting and fixing false positives in `CONTRIBUTING.md`.

## [0.3.0] - 2026-12-08

Lockpick now shows how someone gets in, and fixes it with you. Every
automatic fix can be reviewed and applied in one step, from the desktop app,
`lockpick fix --all` or `lockpick ui`. The desktop app gains a project
overview, GitHub (scan a repository, open the fix as a pull request) and a
leaked key assistant; the terminal gains a start screen, clearer scans and
`lockpick news`. New rules cover AI routes and keys, payment webhooks and
Supabase policies.

### Added

- **Fix everything at once.** Review every automatic fix file by file, keep
  or drop each, see the grade before and after, and apply it in one step:
  everything is written or nothing changes, and it can be undone. In the
  desktop app, in `lockpick fix --all` and with `F` in `lockpick ui`. (#60,
  #51, #54)
- **GitHub in the desktop app.** Connect your account and scan a repository
  straight from GitHub without cloning it; public repositories don't need a
  connection. The token stays in the system keychain. (#61, #63)
- **Fixes become a pull request.** On a GitHub repository, "Fix all" opens a
  pull request with exactly the files you reviewed, on a new branch, never
  overwriting an existing one. (#64)
- **Attack paths.** Every serious finding shows how someone gets in, the
  hole they use and the damage they can do, with where to break the path.
  In the app, in `lockpick ui` and in the JSON report (`findings[].path`,
  additive). (#59, #54, #34)
- **Leaked key assistant.** Step-by-step revoke and replace for 10 providers
  (Supabase, Stripe, OpenAI, Anthropic, Resend, Asaas, Mercado Pago, GitHub,
  Google Cloud/Firebase and AWS), and a check of your files and git history
  for copies left behind. (#62)
- **Project overview in the app.** Your grade with its 30-day trend, the
  score of each area and the 3 things to do now, each with the score it
  leads to. New frame and sidebar, with a quick switcher for recent
  projects. (#57)
- **AI routes anyone can loop** (`LP-AI-001`): a server route that calls an
  AI model (OpenAI, Anthropic, Gemini, the AI SDK, ...) with no login check
  and no rate limit, quota or credits (high), or with a login check but no
  limit (medium). (#42)
- **AI keys in the browser, with what they can cost** (`LP-AI-002`): AI
  provider keys in `NEXT_PUBLIC_` / `VITE_` / ... variables, and
  `dangerouslyAllowBrowser: true`. The finding estimates the bill an abuser
  can run up, with the assumption written out, and has the same automatic
  fix as `LP-SEC-009` (rename the variable). (#42)
- **More new rules:** unverified payment webhooks (Mercado Pago, Asaas and
  others); Supabase policies that only ask for a login on tables that have
  an owner; write grants to anonymous users. (#40, #39)
- **A start screen in the terminal:** `lockpick` on its own shows your
  recent projects with grade and trend. (#48)
- **A clearer scan in the terminal:** the real steps with the time each
  took, and a card per area with a bar, the severity and the change since
  the last scan. (#44, #46)
- **`lockpick explain <rule>`** in sections (what it is, in your code, how
  to fix) with a link to the rule's page. (#52)
- **What's new:** the app shows it once after an update; in the terminal,
  `lockpick news` and a one-line notice. (#58, #49)
- **Update the advisory base from the app**, in Settings, behind its own
  network switch, off until you turn it on. (#38)
- **On the website:** docs at getlockpick.com/docs in English and
  Portuguese, with search; a page for every rule; changelog and security
  pages. (#55, #50, #47)

### Fixed

- The Stripe webhook rule no longer flags your own app's routes that check
  the logged-in user. (#40)
- In the app, fixing "table without RLS" no longer fails because the
  preview went stale a second later. (#59)

### Changed

- Severity shapes in the terminal now match the app and the site:
  ■ critical, ◆ high, ▲ medium, ● low, ○ info. (#53)
- AI keys in browser variables are now reported as `LP-AI-002` (category
  ai-cost) instead of `LP-SEC-009` (category secrets); ignore entries for
  `LP-SEC-009` on them need the new id. (#42)
- `LP-SUPA-002` no longer repeats what `LP-SUPA-008` already reports. (#39)
- After a scan in the app you land on the project overview instead of the
  report. (#57)

## [0.2.0] - 2026-12-06

The first feature release since the launch. The CLI gains a new terminal
report, HTML/Markdown reports, `lockpick init`, `lockpick ci`, fixes patch by
patch, `lockpick undo`, `doctor`, `update`, `watch`, an interactive `ui` and a
signed, updatable advisory base. The desktop app gains a new interface, scores
by category, encrypted undo backups, folder watch and signed auto-update. The
JSON output is now the `lockpick.report.v1` document (see Changed).

### Added

- **Updatable, signed advisory base (OSV).** `lockpick db update` downloads
  the full npm and PyPI base, published daily by the osv-db workflow, and
  installs it only if its minisign signature checks out against the key
  built into the binary and it is newer than what is installed; anything
  else is refused and the current base stays (`LP-E019`). `lockpick db
  status` shows which base scans use. The binary carries a base of the
  2,000 most used packages (about 500 KB), so a fresh install already knows
  their advisories. Every scan re-verifies the installed base and ignores
  one that does not check out.
- **The report says how old the base is.** The terminal header, the HTML/PDF
  report (`advisories` in the JSON report) and `lockpick doctor` show the
  date of the advisory base; doctor warns when the installed one is over a
  week old.
- **PyPI dependencies.** `poetry.lock`, `uv.lock`, `pdm.lock`,
  `Pipfile.lock` and `requirements*.txt` are checked against the base too.
- **`lockpick watch`** (also `lockpick scan --watch`): scans once, then again
  whenever a file is saved, and prints only the findings that appeared or were
  fixed. Changes settle for 150 ms before a scan, which uses the scan cache.
  `.lockpickignore`, `[paths] ignore` and the folders Lockpick never scans do
  not trigger a scan, and editing `lockpick.toml` or `.lockpickignore`
  reloads them. Read only.
- `lockpick ui [PATH]` (also `lockpick scan -i`): the findings in the
  terminal, in three panels (list, detail, fix diff), keyboard only with vim
  and lazygit style keys. `f` previews a fix and proves it with a re-scan,
  `y` writes it with a backup, scans again and moves to the next finding, `u`
  undoes it. Severity is always a word, the focus shows without color
  (`--no-color`, `NO_COLOR`), the status line announces every action and the
  cursor follows the selection for screen readers. `Ctrl-C` leaves the
  terminal as it was. Outside a terminal it stops with `LP-E018`.
- **New terminal report.** One block per rule, worst first, drawn from the
  same `lockpick.report.v1` document `--json` prints, so the counts always
  agree. Scores per category with what moved since the last scan of the same
  folder (kept in the user's state folder, never in the project or in CI;
  `LOCKPICK_NO_HISTORY` turns it off). `file:line` are clickable links on
  terminals that support them (`LOCKPICK_EDITOR` opens your editor,
  `LOCKPICK_HYPERLINKS=0|1` forces). The example report went from 243 lines
  to 78. `lockpick show <report.json>` prints a saved report the same way.
- **Reports as documents.** `lockpick scan --format html|md|pdf [-o FILE]`
  and `lockpick report <report.json>` render a self-contained HTML page (no
  scripts, strict CSP), GitHub-flavoured Markdown or a tagged PDF/UA-1, with
  optional agency branding (`--agency`, `--client`, `--logo`, `--accent`,
  `--white-label`). The prebuilt binaries ship without the PDF engine:
  there `--format pdf` points to HTML (print to PDF from a browser), the
  desktop app or `cargo install lockpick-cli`, which keep it.
- **`lockpick init`** detects the stack and writes a commented
  `lockpick.toml` in your language, and on request `.lockpickignore` and a
  GitHub workflow (actions pinned by SHA, read-only token). It never touches
  an existing file.
- **`lockpick.toml`**, with a published JSON Schema. Errors point at the line
  and column (`LP-E014`). It can only make the report quieter or louder,
  never run anything, and whatever it turns off is printed at the top of
  every report. `--config FILE` / `--no-config`.
- **`lockpick ci`**: only the findings that are new against a baseline
  (`--baseline <file|ref>`, `--diff <base>`, `--write-baseline`), SARIF and
  JSON of the new findings, a GitHub step summary and one updatable PR
  comment (`--comment`). Detects GitHub Actions, GitLab, CircleCI, Buildkite,
  Jenkins, Azure, Bitbucket, Vercel and Netlify. Exit 1 only for new
  findings at or above `--fail-on`. Git is only used through read-only
  plumbing, with hooks, filters and helpers turned off.
- **Pre-commit hook.** `lockpick hook install|uninstall|run` (and
  `lockpick init --hook`) blocks a commit that adds a critical or high
  finding in the staged content and prints the fix in a block an AI agent
  can apply. It never overwrites a hook it did not write. Setup for Claude
  Code, Cursor, Windsurf, GitLab CI and Vercel is in `docs/agents/`.
- **`lockpick fix` patch by patch**, like `git add -p` (`y`/`n`/`a`/`d`/`q`;
  `--patch` reads the answers from stdin). The patches taken are re-verified
  together, then written in one transaction with a journal, rolled back on
  failure and recovered after a crash. `lockpick undo` puts back the last
  fix and refuses if you edited those files since.
- **`lockpick doctor`**: version and install method with the right update
  command, rules, advisory base, `lockpick.toml`, duplicate copies on the
  PATH, terminal support, Windows long paths and the state folder. Offline.
- **`lockpick update`** updates a copy installed by the install script in
  place, after checking the release's `SHA256SUMS.minisig` against the key
  built into the binary and the archive's SHA-256; it refuses downgrades and
  replayed old signatures (`LP-E017`). Copies from npm, Homebrew, cargo,
  winget or Scoop get their manager's command instead. `--check` only says
  whether a newer version exists. No other command uses the network.
- **Actionable errors.** Every error has a code (`LP-E001` to `LP-E019`), a
  message in your language, the next step and a link to
  `getlockpick.com/docs/errors`, and exits with 2.
- **Empty folders.** A folder with nothing to scan exits 2 with `LP-E006`
  and no grade, instead of "A+ 100/100" (`--allow-empty` exits 0). Run from
  a subfolder of an app, the hint points at the app.
- **Rules.** Three new checks for Supabase: an Edge Function using
  `service_role` without checking who calls it (`LP-SUPA-005`, critical),
  `verify_jwt = false` on a function that checks neither the user nor a
  webhook signature (`LP-SUPA-006`), and `SECURITY DEFINER` without
  `set search_path` (`LP-SUPA-007`). Every rule now has a category, CWE,
  OWASP and LGPD references, three levels of explanation (plain, dev, audit)
  and its own positive and negative test cases.
- **Scores by category** (secrets, database access, payments...), which
  never reach zero and go up with every fix, plus an overall score.
- **Skipped files are reported** (unreadable, too large, a name that is not
  UTF-8, a path too long) with the reason, and the scan goes on.
- **Desktop: new interface.** Findings grouped by rule, search with `/` and
  filters (severity, category, stack, has a fix, new since last scan),
  scores by category and their change after each fix, comparison of two
  scans (new, fixed, still there), a real trend chart that works from the
  keyboard, a state and an action for every error (cancelled, no
  permission, folder gone, interrupted fix...), a cancel button, a command
  palette (`Ctrl/⌘K`) and shortcuts (`?` lists them), a one-column layout
  below 1100 px, comfortable or compact density, and "Try the example
  (30 s)" with a three-step tour. Screen reader regions, skip link,
  `forced-colors` and 24 px targets; no serious or critical axe finding.
- **Desktop: HTML and PDF reports** from the Export menu, rendered in Rust
  from the saved scan, plus SARIF and JSON.
- **Desktop: folder watch per project.** A switch in the report header
  watches the folder with the system's change notifications (no polling)
  and lists findings that appeared since your last scan, fix or undo; a
  finding a fix had verified that comes back is flagged. A notification
  (rule, file and line, never code) is shown while the window is in the
  background, and can be turned off.
- **Desktop: signed auto-update**, off until you turn it on in Settings >
  Privacy and network, with a stable and a beta channel. Packages must be
  signed with the official key, checked by the updater and again in Rust.
- **Desktop: single instance.** Opening a folder from the command line, a
  second launch or the macOS Dock goes to the running window.
- **Releases** carry CycloneDX SBOMs and SLSA build provenance for every
  file, `SHA256SUMS.minisig` (for `lockpick update`) and the desktop
  updater's `latest.json`, next to the Sigstore signature of `SHA256SUMS`.
  The Linux CLI build is reproducible (checked in CI).

### Changed

- **`--json` prints the `lockpick.report.v1` document**, with a published
  JSON Schema: `summary` counts places, groups, severities and fixable
  findings (`summary.critical` is now `summary.by_severity.critical`), an
  empty folder has `status: "empty"` and `score: null`, and skipped files
  are listed. Scripts that read the 0.1 JSON need updating.
- **Stable fingerprints.** A finding's fingerprint no longer depends on its
  line, severity, message or secret value, so moving code does not make it
  "new". SARIF carries it as `partialFingerprints["lockpick/v2"]`.
- **Fewer false positives.** Server-only files (`*.server.ts`,
  `"use server"`, `server-only`, SvelteKit, Nuxt, Remix and TanStack Start
  server files, Edge Functions) are no longer treated as browser code. A
  public variable holding a boolean, number, URL, placeholder or known
  public key (`pk_`, `sb_publishable_`, anon JWT) is not a secret, while a
  known secret format is one whatever its name (`LP-SEC-009`).
  `LP-STRIPE-001` needs Stripe and webhook code in the file.
- **Faster scans.** Migrations are split once per scan instead of six
  times, and a cache remembers files with no finding: a 500-file Supabase
  project went from about 440 ms to 220 ms, and 130 ms with the cache warm.
- The CLI binary is 13 MB instead of 22 MB (x86_64 Windows): the SQL
  grammar's parse tables are stored compacted (same parses) and a panic
  ends the process without unwinding.
- `lockpick fix` outside a terminal without `--yes` or `--patch` still
  refuses (`LP-E008`); the hint now mentions `--patch`.

### Security

- **Desktop: hardened IPC.** Every command is its own permission, granted
  only to the main window and the local origin; plugin commands are refused,
  and Tauri's isolation pattern lets through only the documented commands.
  `fix_undo` and recovery go through the same chosen-folder check as the
  other commands, and folders above your home folder (and the top of
  Documents, Desktop, Downloads, OneDrive) are refused as too broad.
- **Desktop: encrypted undo backups.** Backups are sealed with
  XChaCha20-Poly1305 under a key kept in the system keychain (Credential
  Manager, Keychain, Secret Service; a `0600` file when there is none).
  0.1 backups are sealed on first start. They expire after 30 days
  (1 to 365, configurable).
- **Desktop: network only through Rust, with an allow list.** Each feature
  has fixed hosts and its own switch, HTTPS only. With updates off the app
  makes no connection at all (tested through a counting proxy).
- **Release pipeline.** Every action is pinned by commit, each job gets the
  least permissions, publishing runs only from a `v*` tag on `main` after an
  approval of the protected `release` environment, npm and crates.io use
  trusted publishing (no long-lived tokens), and CI runs cargo-deny,
  `npm audit` and zizmor on every pull request.
- **Fuzzing.** Seven fuzz targets (SQL, lockfiles, rule loading, secret
  masking, the safe-path gate of every write, scanning, fixing) run on every
  pull request and for ten minutes each night.

## [0.1.2] - 2026-11-29

Security fix release. An internal audit of v0.1.1 found two high-severity
problems that a **hostile project folder** can trigger when you scan or fix
it with Lockpick. Both affect every earlier version (0.1.0 and 0.1.1) of the
CLI (npm, crates.io, installers, Homebrew, winget) and of the desktop app.
Update to 0.1.2, especially if you scan projects you did not write (a zip,
a client's repository, a shared folder). We have no reports of either being
exploited. Advisories: see the repository's Security tab.

### Security

- **Scanning no longer runs git (high).** To know which files are
  committed, `lockpick scan` and the desktop app ran `git ls-files` inside the
  scanned folder. Git reads that folder's `.git/config`, and a setting such as
  `core.fsmonitor` makes git run a command: a project shipped with a crafted
  `.git` folder could run code on your machine just by being scanned. Lockpick
  now reads `.git/index` itself and never starts git.
- **Fixes can no longer write outside the project (high).** `lockpick fix`
  and the desktop app followed symlinks, so a project could plant a link
  where a fix writes (an `.env.example`, or the predictable name of the RLS
  migration) and have Lockpick overwrite a file elsewhere, such as a shell
  profile. Every write now checks that the real path stays inside the project,
  refuses symlinks and Windows junctions on the file and on every folder above
  it, refuses files that changed since the fix was planned, and writes a new
  temporary file that is renamed over the target. The desktop backup also
  reads through the same check.
- **Generated RLS migrations quote every name (medium).** Table, schema and
  column names are only written as quoted identifiers, never raw (they used to
  appear raw in a comment and in policy names), and a name with control
  characters or quotes gets no migration, just a note to do it by hand.
- **Terminal output is cleaned (medium).** Control characters from scanned
  files (code, file names, diffs, messages) are replaced before printing, so a
  file cannot rewrite the screen, set the clipboard (OSC 52), fake links
  (OSC 8) or use bidirectional overrides.
- **Desktop: the page can only name folders you chose.** Scans and fixes are
  refused for any folder that was not picked in the dialog, dropped on the
  window, or already in the history.
- **Installer: HTTPS only.** `curl` no longer accepts plain http or a redirect
  to http (`--proto '=https' --proto-redir '=https'`), `wget` runs with
  `--https-only`, and both installers refuse a non-https
  `LOCKPICK_DOWNLOAD_URL` (except a mirror on 127.0.0.1/localhost, for tests).
- **Site:** the forms now fail closed when the Turnstile site key is set but
  its secret is missing (they used to accept every post), and CSV export
  neutralises formulas after leading spaces too.

### Changed

- `lockpick fix` now asks before writing: it shows the diff and the re-scan,
  then `Write N files? [y/N]`. Outside a terminal (CI, scripts) it needs
  `--yes`, and it refuses with exit code 2 otherwise. Before writing it saves
  the original files to `.lockpick/backups/` (with a `.gitignore`, since they
  may contain the secrets the fix removed), and `lockpick fix --undo` puts
  back the last fix, refusing if you edited those files since. The scanner
  skips `.lockpick/`.

### Fixed

- Fixes keep the file's line endings and BOM: patching a CRLF file no longer
  leaves CRLF and LF lines mixed.

### Not fixed yet (planned for 0.2)

From the same audit: dependency advisory checks in CI, actions pinned by
commit and a protected release environment, code signing for the desktop
installers, double opt-in for the waitlist, shorter secret masking, expiry of
desktop backups, a dedicated rate-limit key and retention jobs on the site.
A local process racing Lockpick to swap a folder for a link between the check
and the write is not covered by this release (it needs code already running
on your machine).

## [0.1.1] - 2026-11-28

### Desktop app

- The desktop app is now released with the CLI, same version, for Windows
  (`.exe` installer and `.msi`), macOS (universal `.dmg`, Apple silicon and
  Intel) and Linux (`.AppImage`, `.deb`, `.rpm`). Download it from
  <https://getlockpick.com/download>. The installers are not code-signed yet:
  Windows SmartScreen and macOS Gatekeeper warn on first launch (the download
  page explains how to continue), and every file is listed in the signed
  `SHA256SUMS`.

### Site

- getlockpick.com/download: desktop installers for the visitor's system, with
  SHA-256, and the CLI install commands.
- Pro and Team waitlist and Enterprise contact forms, and a privacy page
  (`/privacy`, `/privacidade`).

## [0.1.0] - 2026-11-27

First public release: a local, offline scanner for apps built with AI tools.

### Scanner

- `lockpick scan [PATH]` reads a project folder on your machine and reports
  the holes AI-built apps usually ship with. Nothing leaves the machine: no
  account, no telemetry, works offline.
- 24 rules across secrets, Supabase, Firebase, Next.js API routes and Server
  Actions, Stripe, dependencies and hosting config (see the README table).
- Supabase migrations are replayed in order to know the final state of every
  table, RLS policy and view.
- Dependencies from `package-lock.json`, `pnpm-lock.yaml`, `yarn.lock` and
  `bun.lock` are checked against a bundled snapshot of OSV advisories;
  `--osv-db <folder>` adds a full offline OSV export.
- Every finding shows the exact file and line, what an attacker can do with
  it, and how to fix it, in English or Portuguese (`--lang pt|en`). Keys are
  always masked.
- `lockpick-ignore` comments and `.lockpickignore` silence findings.

### Fixes

- `lockpick fix [PATH] [--dry-run]` writes patches for tables without RLS,
  secrets in public environment variables or in code, and unverified Stripe
  webhooks, then scans again to check the fix closed the hole.

### Output and CI

- Terminal report, `--json` and `--sarif` (GitHub code scanning), with
  `--fail-on` and exit codes `0` (clean), `1` (findings) and `2` (error).
- `lockpick rules` and `lockpick explain <ID>`.

### Install

- Prebuilt binaries for Windows, macOS and Linux (x64 and arm64; Linux builds
  are static musl), with `SHA256SUMS` signed keylessly by Sigstore.
- `curl -fsSL https://getlockpick.com/install | sh` (Linux, macOS) and
  `irm https://getlockpick.com/install.ps1 | iex` (Windows): no admin rights,
  checksum always verified, signature verified when `cosign` is installed.
- `npx @lockpickhq/cli scan` / `npm install -g @lockpickhq/cli`.
- `cargo install lockpick-cli`.
- Homebrew (`brew install lockpickhq/tap/lockpick`) and winget manifests.

[Unreleased]: https://github.com/lockpickhq/lockpick/compare/v0.3.1...HEAD
[0.3.1]: https://github.com/lockpickhq/lockpick/releases/tag/v0.3.1
[0.3.0]: https://github.com/lockpickhq/lockpick/releases/tag/v0.3.0
[0.2.0]: https://github.com/lockpickhq/lockpick/releases/tag/v0.2.0
[0.1.2]: https://github.com/lockpickhq/lockpick/releases/tag/v0.1.2
[0.1.1]: https://github.com/lockpickhq/lockpick/releases/tag/v0.1.1
[0.1.0]: https://github.com/lockpickhq/lockpick/releases/tag/v0.1.0
