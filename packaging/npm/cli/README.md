# @lockpickhq/cli

**We pick your app's locks before attackers do.**

Lockpick is a security scanner for apps built with AI tools (Lovable, Bolt,
Cursor, Claude, v0) on Next.js / React / Vite, Supabase or Firebase, Vercel
or Netlify, and Stripe. It finds the holes these apps ship with, shows the
proof, writes the fix and re-checks it. Everything runs on your machine: no
account, no telemetry.

```sh
npx @lockpickhq/cli scan            # scan the current folder
npx @lockpickhq/cli scan ./my-app --lang pt
npx @lockpickhq/cli fix ./my-app --dry-run
```

Or install it once and call `lockpick` directly:

```sh
npm install -g @lockpickhq/cli
lockpick scan ./my-app
```

This package is a small launcher. npm installs the native binary for your
platform from one of the `@lockpickhq/cli-<os>-<cpu>` packages (Windows,
macOS and Linux, x64 and arm64). Other ways to install, the full rule list
and the docs: <https://getlockpick.com>.

License: AGPL-3.0-only.
