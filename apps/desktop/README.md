# Lockpick desktop

The Lockpick app for people who don't program: drop your project folder, get a
report in plain words, fix what can be fixed and see it verified. It runs the
same engine as the CLI (`crates/engine`), linked directly: no rules are
reimplemented here, and the app has no network code, so nothing leaves your
machine.

<p>
  <img src="capturas/0.5/en-overview.webp" alt="Project overview: grade 28 of 100 (F), the score by area, where to start and the worst attack path" width="100%">
</p>
<p>
  <img src="capturas/0.5/en-findings.webp" alt="Findings: 16 problems in 21 places, grouped by area, with the detail of the selected one" width="49%">
  <img src="capturas/0.5/en-fixall.webp" alt="Fix all: the change in each file, reviewed before anything is written" width="49%">
</p>

## What it does

- **Start**: two ways in, a folder on this computer (choose or drag it) or
  GitHub (coming soon), the recent projects with grade, worst severity and
  30-day trend, and the example app.
- **Overview** (0.3): the grade and its 30-day trend, the score of each area
  with where "Fix all" takes it, and the 3 things to do now, each with the
  area score it leads to. Every prediction is the engine's own formula on the
  findings that would be left.
- **Window** (0.3.1): the app draws its own title bar (Windows has no system
  frame; macOS keeps its traffic lights over it; Linux keeps the system bar)
  and three panes: projects (each with its grade, the open one with its
  screens; the network features at the foot) | findings | detail (the attack
  path and the fix). Light or dark follows the system unless Settings picks
  one; the colors are the v3 tokens (`packages/tokens/dist/v3.css`).
- **Command palette**: `Ctrl+K` (`⌘K` on macOS) reaches every screen and action.
- **Ask Lockpick** (0.3.1): `Ctrl+J` or the title bar button opens the same
  local chat as the site: it explains any rule (by id or a few words) and the
  open report, with the rules built into the app. Nothing typed leaves the
  computer; it makes no request.
- **Tray** (0.3.1): an icon with the current project's grade; its tooltip
  names the project and score, and a scan whose score is lower than the one
  before it adds a red dot and one system notification. Linux needs
  `libappindicator3` (or the Ayatana one) for it; without a tray the app works the same.
- **Attack paths** (0.3): for each rule whose findings have one, the
  attacker's path from the way in to the damage, the step where a fix breaks
  it (with that fix and the score it leads to) and what the path is built
  from. The overview shows the worst one. Rules that link findings write
  the steps while scanning; the others declare them in their rule file
  (`path:`).
- **Fix all** (0.3): every automatic fix planned together, reviewed file by
  file (rejecting a file leaves out its rule, and the plan is made again),
  the grade the re-scan in memory predicts, what is left to the user, and
  one button that writes it all in one transaction (all or nothing).
- **What's new** (0.3): on the first start after an update, the new
  version's 3 cards, once; every version's notes stay under What's new in
  the sidebar. The text is `src/lib/whats-new.json`, built into the app.
- **Scan**: progress is the engine's real steps (files read, files checked,
  each project-wide analyzer as it finishes).
- **Report**: grade A–F and score, filters by severity, and for each finding
  the explanation (PT and EN), `file:line` with the code, the proof (only the
  request, status, counts and column names — never personal data), how an
  attacker would use it and how to fix it.
- **Fix**: the engine's fixer builds a diff and re-scans it in memory first.
  On confirmation the app backs up every file, writes the change, **scans again
  from disk** and marks the findings that disappeared as "fixed and verified".
  Undo restores the backup (and refuses if you edited the files since).
- **History** per project (every scan, fix and undo), **export** as HTML, PDF
  (system print dialog), SARIF 2.1.0 or JSON, and **settings** for language and
  theme.

Data (history, backups) lives in the OS app-data folder
(`com.getlockpick.desktop`). No telemetry.

## Security

- CSP: `default-src 'self'`, scripts and styles only from the bundle, IPC only;
  no inline scripts or styles, no remote content.
- Capabilities: the window may only listen to its own events (for folder
  drag-and-drop). Folder pickers and save dialogs are opened by Rust commands,
  so the page never chooses a path to write to.
- A fix is applied only if it still matches the preview the user reviewed
  (token over every patch); fixer paths must stay inside the project.

## Run it

Needs Rust (stable), Node 22+, and the Tauri system dependencies
(<https://tauri.app/start/prerequisites/>; on Linux `libwebkit2gtk-4.1-dev`).

```sh
cd apps/desktop
npm ci
npm run tauri dev        # the app, with hot reload
npm run tauri build      # installers in src-tauri/target/release/bundle/
```

Checks: `npm run check` (Svelte + TypeScript) and `cargo test` in `src-tauri`
(scan → fix → re-check → undo → history on `examples/next-supabase-vulnerable`).

`npm run dev` alone opens a browser preview that replays real engine output
recorded in `src/demo/fixture.json` (dev builds only; it is not in the app).
`npm run capture` regenerates the screenshots in `capturas/` from it (with the
dev server running and Chrome installed). `node scripts/capture-promo.mjs` makes
the 2x pictures of the site (`apps/site/public/landing/v0.5`) and of this README
(`capturas/0.5`), all from the same example report. Refresh the fixture with
`cargo test write_demo_fixture -- --ignored` in `src-tauri`.

`cargo test write_chat_rules -- --ignored` refreshes the rules the preview's
Ask panel answers with (`src/demo/chat-rules.json`).

## Signed updates

The updater is ready: the app checks `latest.json` on GitHub Releases only
when the user turns on **Updates** in Settings → Network, and installs only a
package whose minisign signature matches the public key in
`src-tauri/tauri.conf.json` (key id `C02DE9E95179E4D2`). The signing itself
happens in the release workflow and depends on two secrets only the
maintainer holds, in the `release` environment: `TAURI_SIGNING_PRIVATE_KEY`
and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` (see `docs/RELEASING.md`). No key is
in this repository; a fork must make its own (`npx tauri signer generate`)
and put its public key in `tauri.conf.json`.

CI (`.github/workflows/desktop.yml`) builds unsigned installers for Windows
(MSI, NSIS), macOS (universal DMG) and Linux (deb, rpm, AppImage) and uploads
them as workflow artifacts.

## License

AGPL-3.0-only, like the rest of Lockpick. The name and logo are trademarks; see
[TRADEMARKS.md](../../TRADEMARKS.md).
