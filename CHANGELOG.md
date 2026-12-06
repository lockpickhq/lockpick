# Changelog

All notable changes to Lockpick are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow
[Semantic Versioning](https://semver.org/). Until 1.0, minor versions may
change rule ids, output formats or flags; every such change is listed here.

## [Unreleased]

### Added

- **AI routes anyone can loop** (`LP-AI-001`): a server route that calls an
  AI model (OpenAI, Anthropic, Gemini, the AI SDK, ...) with no login check
  and no rate limit, quota or credits (high), or with a login check but no
  limit (medium).
- **AI keys in the browser, with what they can cost** (`LP-AI-002`): AI
  provider keys in `NEXT_PUBLIC_` / `VITE_` / ... variables, and
  `dangerouslyAllowBrowser: true`. The finding estimates the bill an abuser
  can run up, with the assumption written out, and has the same automatic
  fix as `LP-SEC-009` (rename the variable).

### Changed

- AI keys in browser variables moved from `LP-SEC-009` (category secrets)
  to `LP-AI-002` (category ai-cost). Ignore entries for `LP-SEC-009` on them
  need the new id.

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

[Unreleased]: https://github.com/lockpickhq/lockpick/compare/v0.1.2...HEAD
[0.1.2]: https://github.com/lockpickhq/lockpick/releases/tag/v0.1.2
[0.1.1]: https://github.com/lockpickhq/lockpick/releases/tag/v0.1.1
[0.1.0]: https://github.com/lockpickhq/lockpick/releases/tag/v0.1.0
