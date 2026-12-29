# Desktop 0.5.0: what is left

The site shows 0.5.0. The published release was checked on 2026-12-29: the five
downloads answer, and the published Windows CLI records the same output as
`src/data/cli/` (36 → 46, 16 problems in 21 places).

- **npm and crates.io.** Publishing 0.5.0 failed (the npm packages do not trust
  the release workflow yet) and both still hold 0.1.2, so the site suggests only
  the install scripts and Homebrew. Once they publish, the npm and cargo options
  can come back (download page, `install.mdx`, `index.mdx`, home `install` in
  `src/lib/home.ts`).
