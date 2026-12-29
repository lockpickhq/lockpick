# The day desktop 0.5.0 is released

The site still says 0.3.1. Do these after the release is published, not before.

- **Download links change by themselves.** They point to
  `/dl/latest/download/<fixed name>` (`desktop` in `src/i18n.ts`). Check that the
  0.5.0 release has every name listed there, and click each link on `/download`.
- **The version and numbers shown come from recorded CLI output**
  (`src/data/cli/meta.json`, now 0.3.1): run `npm run capture-cli` with the
  released CLI, then rebuild the example reports and PDFs
  (`src/data/report/`, `public/landing/laudo-exemplo.*.pdf`). Check 36 → 46,
  16 problems in 21 places, and 36 → 37 in the app picture caption.
- **App picture:** it already shows 0.5.0. If the released screen differs, see
  `LANDING-PICTURES.md`.
- **Docs:** `content/docs/**/desktop.mdx` still has "New in 0.3"; add what is new
  in 0.5 (see `CHANGELOG.md`), and the `.msi` note if the download page mentions it.
- **Changelog page:** it renders `CHANGELOG.md`; check the 0.5.0 entry. The line
  saying the app does not install updates by itself stays until it does.
