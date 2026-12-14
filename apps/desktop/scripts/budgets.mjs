// SPDX-License-Identifier: AGPL-3.0-only
// The desktop budget (X8): the limits `scripts/budget.mjs` checks in CI
// (.github/workflows/desktop.yml, job "desktop budget"). Bytes, except the
// times (ms). Going over a limit fails the build; raising one needs a written
// reason here, as the CLI's budget has in release.yml.
//
// The 0.5 goals (docs plan, 4.6, measured on Windows 11 with 8 GB) are noted
// next to each limit. Where a goal is met, the goal is the limit. Where
// today's build is still over it, or there is no goal, the limit is the CI
// build of 2026-12-13 plus about 3%, rounded up to the next 0.5 MiB (the
// rule of the CLI's budget in release.yml): it may not grow, and comes down
// as the goal is met.

const KiB = 1024;
const MiB = 1024 * KiB;
const mib = (n) => Math.round(n * MiB);

export const budgets = {
  // `npm run build` (dist/assets).
  front: {
    // Goal: at most 120 KB of JS, gzip. 0.3.1: 104.8 KB.
    js_gzip: 120 * KiB,
    // No goal. 0.3.1: 20.4 KB gzip; room for the new look of 0.5.
    css_gzip: 28 * KiB,
    // Geist and Geist Mono, Latin and Latin Extended only (the app is in
    // Portuguese and English): 83.7 KB. 0.3.1 also shipped Cyrillic and
    // Vietnamese, 63 KB nobody used.
    fonts: 90 * KiB,
  },
  windows: {
    // Goal: 60 MB. CI: 72.69 MiB (76.2 MB).
    exe: mib(75),
    // Goal was: no bigger than 0.3.1's 16.4 MiB. Raised for X9: the WebView2
    // bootstrapper now goes inside every Windows installer (embedBootstrapper,
    // the owner's call), so a machine without WebView2 installs with no
    // download; it adds about 1.8 MB to each. CI (X9): 19,045,733 bytes
    // (18.16 MiB, 19.0 MB); limit by the rule above, plus 3% and up to the
    // next 0.5 MiB (about 4.6% of room).
    nsis: mib(19),
    // No goal (the site offers the NSIS installer; the MSIs are for IT). One
    // per language (X9), each with the bootstrapper. CI (X9): 26,025,984
    // bytes each (24.82 MiB, 26.0 MB); limit by the same rule (about 4.8%).
    msi_en_us: mib(26),
    msi_pt_br: mib(26),
    // Goal: the first screen painted within 1 s of the click, cold. The
    // window is born hidden and shows when the page has painted (D29), so
    // this is the time from launch to a visible window. The first launch
    // also creates the WebView2 profile, and on the GitHub runner it varies
    // the most (CI: 3.8 s; 1.6 s on the reference machine): the limit is
    // there to catch a launch that doubles, not to measure the goal.
    first_window_ms: 6000,
    // The next launches (the system caches warm), median. CI: 0.76 s.
    window_ms: 1500,
    // Goal: at most 200 MB of private memory at rest, the app and its
    // WebView2 processes together, 8 s after the window shows. Median.
    // CI: 143 MiB, met there (the reference machine, ~230 MB, is busier).
    private_bytes: mib(200),
  },
  // No goals for Linux and macOS (the plan measures Windows).
  linux: {
    // CI: 70.41 MiB.
    exe: mib(73),
    // CI: 24.05 MiB each.
    deb: mib(25),
    rpm: mib(25),
    // CI: 96.76 MiB (the WebKitGTK libraries go inside).
    appimage: mib(100),
  },
  macos: {
    // Universal (arm64 and x86_64 in one file). CI: 124.27 MiB.
    exe: mib(128),
    // CI: 42.17 MiB.
    dmg: mib(43.5),
  },
};
