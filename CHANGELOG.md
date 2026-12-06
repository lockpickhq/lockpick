# Changelog

All notable changes to Lockpick are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow
[Semantic Versioning](https://semver.org/). Until 1.0, minor versions may
change rule ids, output formats or flags; every such change is listed here.

## [Unreleased]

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

### Changed

- The CLI binary is 13 MB instead of 22 MB (x86_64 Windows): the SQL
  grammar's parse tables are stored compacted (same parses) and a panic
  ends the process without unwinding. A panic in `lockpick mcp` now stops
  the server instead of answering that call with an internal error.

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
