# Desktop 0.5.0: what is left to check on the published release

The site already shows 0.5.0, recorded with the CLI that CI built from the same
source as the `v0.5.0` tag. Do not merge the site before the release is published.

- **Downloads.** Links point to `/dl/latest/download/<fixed name>` (`desktop` in
  `src/i18n.ts`). Check that the release has every name, and click each one on
  `/download`.
- **CLI output.** Run `npm run capture-cli` with the published binary and compare
  `src/data/cli/`: only timings and dates should change. Check 36 → 46,
  16 problems in 21 places, and 36 → 37 in the app picture caption.
- **npm.** The home page says `npm i -g @lockpickhq/cli`. Check that
  `npm view @lockpickhq/cli version` answers 0.5.0; publishing failed for 0.3.0
  and 0.3.1. If it did not publish, use the install script there and in
  `content/docs/**/ci.mdx` (the `npx` example).
