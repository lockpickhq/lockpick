# Changelog

All notable changes to Lockpick are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow
[Semantic Versioning](https://semver.org/). Until 1.0, minor versions may
change rule ids, output formats or flags; every such change is listed here.

## [Unreleased]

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

[Unreleased]: https://github.com/lockpickhq/lockpick/compare/v0.1.1...HEAD
[0.1.1]: https://github.com/lockpickhq/lockpick/releases/tag/v0.1.1
[0.1.0]: https://github.com/lockpickhq/lockpick/releases/tag/v0.1.0
