# @lockpick/tokens

The one source for Lockpick's color, type, space, radius, shadow and motion, shared by
the site (`apps/site`) and the desktop app (`apps/desktop`).

```
tokens.json         the source: edit this
scripts/build.mjs   writes dist/ (no dependencies)
dist/tokens.css     custom properties, both themes, reduced motion
dist/tokens.js      the same values for scripts (+ tokens.d.ts)
tokens-v2.json      the v0.3 system (DZ1): dist/v2.css, v2.js, v2.d.ts, ansi.json
test/               AA contrast, square corners, motion limits, ANSI, dist/ in sync
```

## v2 (v0.3)

`tokens-v2.json` is the visual system approved through `design/v0.3/` (prototypes and
captures). It sits next to v1 on purpose: nothing imports it yet, so the live site and the
desktop app do not change until each screen moves over (DK1, CL4, SW1). It adds one brand
color (`--key`, only for the next action), three type sizes (`--type-body`, `--type-title`,
`--type-display`, plus `--type-label`), the layout grid (`--grid-*`), the notch
(`--radius-notch`) and the CLI palette: `dist/ansi.json` maps each role to an xterm-256
index for dark and light terminals, a basic-16 fallback and the severity glyphs; the tests
recompute what each index renders as and check AA on both terminal backgrounds.

```sh
cd packages/tokens
npm run build   # regenerate dist/ after editing tokens.json, commit both
npm run check   # fails if dist/ is stale (for CI)
npm test        # the rules below
```

## Using it

CSS, relative import (no install step; Vite and Astro inline it):

```css
@import "../../../packages/tokens/dist/tokens.css";
```

Names are the ones the stylesheets already used: `--bg`, `--bg-1..3`, `--line`, `--fg-2`,
`--sev-critical`, `--t-bg`... plus the scales `--text-*`, `--space-1..10`, `--leading-*`,
`--radius-none`, `--control*`, `--duration*`, `--ease`, `--stagger`, `--z-*`, and the
report names fixed by `docs/adr/0001-interfaces-v02.md` § 4: `--lp-sev-<severity>` and
`--lp-cat-<category>`.

Themes: dark is the default. `data-theme="light"` (or `"dark"`) on `<html>` wins; without
it, `prefers-color-scheme` decides.

## The rules (enforced by `npm test`)

- **Contrast AA:** every text color, severity and category passes 4.5:1 on every surface
  (`bg` to `bg-3`) in both themes, also on the tinted `ok`/`del` backgrounds and on an 8 %
  tint of its own color. The terminal palette passes on `--t-bg`.
- **Square corners:** the only radius is `0`.
- **Motion:** transitions 80 to 250 ms, curves with every control point inside [0, 1] (no
  bounce), `prefers-reduced-motion` sets every duration to 0. The single loop,
  `progress-cycle`, belongs to indicators that run only while real work runs.
- **Spacing** stays on the 4 px rhythm.
- **Category color never stands in for severity:** it marks and labels; severity keeps its
  own colors.
