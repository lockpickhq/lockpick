# Desktop UI tests

Accessibility (D9) and visual regression (Q6) of the desktop app, through the
dev-only state catalog (`src/demo/catalog`) and the mock-backed screens. The
catalog exists only in `vite dev`, so these tests start the app's own dev
server; nothing here touches a production build or the Tauri backend.

| Project | What it checks |
|---|---|
| `a11y` | axe (WCAG 2.0/2.1/2.2 A and AA) on every catalog state, the catalog index, the first-run home and the report screen, in dark/light and pt/en. Serious or critical violations fail; moderate and minor ones are printed. Any page or console error fails too. |
| `visual` | A full-page screenshot of every catalog state in dark/light and pt/en, compared with `__screenshots__/<platform>/`. |

The list of states comes from `src/demo/catalog/states.ts`, so a state added
there is tested the same day. Each page is opened as
`?state=<id>&theme=<dark|light>&lang=<pt|en>` and the test waits for
`[data-catalog-ready]` (fonts loaded, first frame painted). Motion is reduced
and CSS animations are stopped at their end state.

```sh
cd apps/desktop && npm ci          # the app, for its dev server
cd tests && npm ci && npx playwright install chromium
npm run a11y
npm run visual                     # compares with __screenshots__/<your OS>/
```

## Baselines

Fonts rasterize differently per OS, so CI compares only the Linux baselines,
made in the official Playwright image at the version pinned in
`package.json`:

```sh
docker run --rm -v "$PWD/../../..:/w" -w /w/apps/desktop/tests \
  mcr.microsoft.com/playwright:v1.65.1-noble \
  sh -c "cd .. && npm ci && cd tests && npm ci && npm run visual:update"
```

When a visual change is on purpose, update the baselines in the same PR and
look at the diff of every PNG before committing. If the job fails, its
`desktop-ui-results` artifact holds the expected, actual and diff images of
every failed comparison. A state with no baseline yet gets one written in CI,
and the job still fails until it is committed: the new files are in the
`desktop-ui-baselines` artifact, made in the same image as the comparisons.

## Known violations

`a11y.spec.ts` keeps a short list of serious violations already reported to
the owner of the folder they live in, each pinned to one state, rule and
element. They are printed instead of failing, and an entry whose violation is
gone fails the run, so the list only shrinks.
