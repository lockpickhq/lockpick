<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="apps/site/public/brand/lockup-on-dark.svg">
    <img alt="lockpick" src="apps/site/public/brand/lockup-on-light.svg" height="36">
  </picture>
</h1>

**We pick your app's locks before attackers do.**

Lockpick is a security scanner for apps built with AI tools (Lovable, Bolt,
Cursor, Claude, v0) on the usual stack: Next.js / React / Vite, Supabase or
Firebase, Vercel or Netlify, Stripe. It **finds** the holes these apps ship
with, **proves** them with the exact line and what an attacker can do,
**fixes** the common ones, and **re-checks** that the fix closed them.

- **Local-first.** Your code never leaves your machine. No account, no
  telemetry, works offline.
- **Plain language.** Every finding explains the risk for someone who has
  never heard of RLS, in English or Portuguese (`--lang pt`).
- **Built for CI.** JSON and SARIF output, exit codes, `--fail-on`.

> Status: early (v0.1, phase 1). Live-site testing is not part of this
> release: probing a deployed app requires proof that you own it.

## Demo

```sh
cargo run -- scan examples/vite-firebase-vulnerable
```

```text
  ▚ lockpick 0.1.0 · local scan · nothing leaves this machine

  ✓ Read your files                 14 files
  ✓ Checked your database           0 SQL files · 0 tables
  ✓ Looked for keys and secrets     6 rules
  ✓ Checked dependencies            4 packages
  ✓ Checked code and config         18 rules · 131 ms

   F   0/100 · we found 9 ways into your app

  ◆ CRITICAL  Anyone can read, write these documents.
              LP-FB-001 · Firestore security rules open to everyone
              firestore.rules:5
                4 │     match /{document=**} {
              ▶ 5 │       allow read, write: if true;
                6 │     }
              fix    Require a signed-in user and check ownership, e.g. `allow read, write: if
                     request.auth != null && request.auth.uid == userId;` inside `match
                     /users/{userId}`. Deploy with `firebase deploy --only firestore:rules`.

  ◆ CRITICAL  OpenAI API key exposed
              LP-SEC-004
              dist/assets/index-4f2a9c1e.js:1
              ! visible to anyone: this ships to every visitor's browser
              ▶ 1 │ …{headers:{Authorization:"Bearer sk-proj-Lk…3Kd5"}});return e.data…
  ...
  Found     ◆ 7 critical · ● 3 high · ▬ 1 medium · ■ 2 low
  Next      lockpick fix examples/vite-firebase-vulnerable --dry-run
```

Then fix and prove it:

```sh
cargo run -- fix examples/next-supabase-vulnerable --dry-run
```

```text
  supabase/migrations/20261126010027_lockpick_enable_rls.sql  new file · LP-SUPA-001
    +alter table public.orders enable row level security;
    +create policy "orders_owner_select" on public.orders
    +  for select to authenticated using ((select auth.uid()) = user_id);
    ...
  app/api/webhooks/stripe/route.ts  changed · LP-SEC-009, LP-STRIPE-001
    -  const event = await req.json();
    +  const rawBody = await req.text();
    +  const signature = req.headers.get("stripe-signature");
    +  ...stripe.webhooks.constructEvent(rawBody, signature!, process.env.STRIPE_WEBHOOK_SECRET!);

  ✓ Re-scanned the project with these patches applied
  ✓ LP-SEC-002      1 → 0  Stripe secret key exposed
  ✓ LP-SEC-009      4 → 0  Secret stored in a public (browser) environment variable
  ✓ LP-STRIPE-001   1 → 0  Stripe webhook does not verify the signature
  ✓ LP-SUPA-001     1 → 0  Supabase table without Row Level Security

  Fixed and verified.
  Still on you
  • Rotate the key ... • Apply the migration (`supabase db push`) ...
```

`--dry-run` writes nothing. Without it, Lockpick writes the patches and scans
again from disk.

## Install

```sh
# Linux, macOS
curl -fsSL https://getlockpick.com/install | sh
# Windows (PowerShell)
irm https://getlockpick.com/install.ps1 | iex
# Node.js, without installing
npx @lockpickhq/cli scan
# Homebrew
brew install lockpickhq/tap/lockpick
# Rust
cargo install lockpick-cli
```

The install scripts need no admin rights: they check the SHA-256 of the
download (and its Sigstore signature when `cosign` is installed) and put
`lockpick` in `~/.local/bin` or `%LOCALAPPDATA%\lockpick\bin`. Prebuilt
binaries cover Windows, macOS and Linux on x64 and arm64; see
[docs/RELEASING.md](docs/RELEASING.md) for how they are built and verified.

From source (Rust 1.82+ and a C compiler):

```sh
git clone https://github.com/lockpickhq/lockpick && cd lockpick
cargo install --path crates/cli
```

### Desktop app

For people who don't live in a terminal: drop the project folder, read the
report in plain words (English and Portuguese), and fix with a reviewed diff,
a backup and a verified re-check. Same engine, no network code. See
[`apps/desktop`](apps/desktop/README.md); builds for Windows, macOS and Linux
come from the `Desktop` workflow.

## Usage

```text
lockpick scan [PATH]                 report in the terminal
    --lang pt|en                     language (default: LOCKPICK_LANG / LANG, else en)
    --json | --sarif [-o FILE]       machine-readable output
    --format html|md|pdf [-o FILE]   the report as a document to hand over (pdf needs -o;
                                     only in `cargo install` builds and the desktop app)
    --fail-on critical|high|medium|low|info|none   (default: high)
    --min-severity <SEV>             hide lower findings in the terminal
    --rule <ID>                      run only some rules (repeatable)
    --osv-db <DIR>                   extra OSV advisories (offline folder)
    -v, --verbose                    plain-language "why" for every finding
    -w, --watch                      keep watching: scan again on every save
lockpick watch [PATH]                same as scan --watch: prints only what changed
                                     (new / fixed), respects .lockpickignore and
                                     lockpick.toml; Ctrl-C stops
lockpick report <laudo.json> [--format html|md|pdf] [-o FILE]
    a saved --json report as a document (default html on stdout)
    --agency NAME [--client NAME] [--logo FILE] [--accent '#rrggbb'] [--white-label]
                                     agency branding (also on scan --format)
    --project NAME, --date YYYY-MM-DD   cover name and date
lockpick fix [PATH] [--dry-run] [--rule <ID>] [--yes]
    shows the diff and the re-scan, then asks before writing (--yes outside a
    terminal); the original files are saved in .lockpick/backups/
lockpick fix [PATH] --undo           put back the files of the last fix
lockpick ui [PATH]                   (or scan -i) browse and fix in the terminal: panels for
                                     the list, the detail and the diff; j/k, Tab, f preview a
                                     fix, y write it, u undo, ? help; keyboard only, NO_COLOR ok
lockpick rules
lockpick explain <ID>
```

Exit codes: `0` nothing at or above `--fail-on`, `1` findings at or above it,
`2` error. Silence a finding with a `lockpick-ignore` (optionally followed by
rule ids) comment on the line or the line above, or list paths in
`.lockpickignore` (gitignore syntax).

### GitHub Actions

```yaml
- run: npx @lockpickhq/cli scan . --sarif -o lockpick.sarif --fail-on high
- uses: github/codeql-action/upload-sarif@v3
  if: always()
  with: { sarif_file: lockpick.sarif }
```

## Rules (24)

| Id | Severity | What it catches | Auto-fix |
|---|---|---|---|
| LP-SEC-001 | critical | Supabase service_role key exposed | yes |
| LP-SEC-002 | critical | Stripe secret key exposed | yes |
| LP-SEC-003 | high | Stripe webhook signing secret exposed | yes |
| LP-SEC-004 | high | OpenAI API key exposed | yes |
| LP-SEC-005 | high | Anthropic or other AI provider key exposed | yes |
| LP-SEC-006 | critical | Firebase Admin (service account) private key committed | |
| LP-SEC-007 | high | AWS access key exposed | yes |
| LP-SEC-008 | high | JWT / session secret written in the code | |
| LP-SEC-009 | critical | Secret stored in a public (browser) environment variable | yes |
| LP-SEC-010 | high | .env file with secrets goes into git | |
| LP-SUPA-001 | critical | Supabase table without Row Level Security | yes |
| LP-SUPA-002 | high | Supabase RLS policy that allows everyone (`using (true)`) | |
| LP-SUPA-003 | critical | Browser code uses the Supabase service_role / admin API | |
| LP-SUPA-004 | high | Supabase view bypasses Row Level Security | |
| LP-FB-001 | critical | Firestore security rules open to everyone | |
| LP-FB-002 | high | Firebase Storage rules open to everyone | |
| LP-FB-003 | critical | Firebase Realtime Database open to everyone | |
| LP-API-001 | high | API route touches data without checking who is calling | |
| LP-API-002 | high | Server Action writes data without validating input | |
| LP-STRIPE-001 | critical | Stripe webhook does not verify the signature | yes |
| LP-DEP-001 | high | Dependency with a known vulnerability (OSV) | |
| LP-CFG-001 | low | Browser security headers are not configured | |
| LP-CFG-002 | critical | .env or .git published with the website | |
| LP-CFG-003 | low | Source maps published in production | |

Severities shown are defaults: secrets that reach the browser become
critical, and policy/dependency findings take the severity of what they open.
Keys are always masked in every output. Rules are YAML files in
[`crates/engine/rules/`](crates/engine/rules), each with its own test cases;
see [CONTRIBUTING.md](CONTRIBUTING.md) to write one.

**Dependencies.** Lockpick reads `package-lock.json`, `pnpm-lock.yaml`,
`yarn.lock` and `bun.lock` and matches them against a small, curated offline
snapshot of [OSV](https://osv.dev) advisories bundled in the binary (package
names never leave your machine). For full coverage, download the npm OSV
export and pass `--osv-db <folder>`.

## How it works

One Rust engine ([`crates/engine`](crates/engine)) shared by the CLI and, later,
the desktop app, CI and cloud: it walks the folder (respecting
`.gitignore` to know what gets committed), classifies each file (env file,
build output, browser code), runs regex, secret and
[tree-sitter](https://tree-sitter.github.io) rules over JS/TS/TSX, replays your
Supabase SQL migrations in order to know the final state of every table,
policy and view, and checks lockfiles and hosting config. A medium project
(~2,000 files) scans in about a second.

## What Lockpick is not

An automated check of common holes. It does not prove that an app is secure,
it is not a pentest, and it never claims an app is "100% secure".

## License

The engine, CLI and rules are licensed under the
[GNU Affero General Public License v3.0](LICENSE). Contributions require the
[CLA](CLA.md); a commercial license is available ([COMMERCIAL.md](COMMERCIAL.md)).
Future SDKs and CI/MCP integrations will be Apache-2.0 packages that call the
CLI instead of linking the engine.

**Trademark.** "Lockpick", the logo and the "Verified by Lockpick" badge are
trademarks and are **not** licensed under the AGPL. Forks must use a
different name. See [TRADEMARKS.md](TRADEMARKS.md).

Security issues: [SECURITY.md](SECURITY.md). Community:
[CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).

---

**Português.** O Lockpick varre o seu app na sua máquina, acha as falhas
típicas de apps feitos com IA (chave secreta no front, tabela do Supabase sem
RLS, regras do Firebase abertas, webhook da Stripe sem assinatura...), mostra
a prova e corrige as mais comuns, reconferindo em seguida. Use `--lang pt`
para o laudo em português.
