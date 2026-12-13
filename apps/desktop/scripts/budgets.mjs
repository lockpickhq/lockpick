// SPDX-License-Identifier: AGPL-3.0-only
// The desktop budget (X8): the limits `scripts/budget.mjs` checks in CI
// (.github/workflows/desktop.yml, job "desktop budget"). Bytes, except the
// times (ms). Going over a limit fails the build; raising one needs a written
// reason here, as the CLI's budget has in release.yml.
//
// The 0.5 goals (docs plan, 4.6, measured on Windows 11 with 8 GB) are noted
// next to each limit. Where today's build is still over its goal, the limit
// is today's number plus a little: it may not grow, and comes down as the
// goal is met.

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
    // Goal: 60 MB. 0.3.1: 72.8 MiB (76.3 MB).
    exe: mib(73.5),
    // Goal: no bigger than 0.3.1's 16.4 MiB.
    nsis: mib(16.4),
    // No goal (the site offers the NSIS installer). 0.3.1: 22.9 MiB.
    msi: mib(23.2),
    // Goal: the first screen painted within 1 s of the click, cold. The
    // window is born hidden and shows when the page has painted (D29), so
    // this is the time from launch to a visible window. The first launch
    // also creates the WebView2 profile; the GitHub runner is slower than
    // the reference machine.
    first_window_ms: 4000,
    // The next launches (the system caches warm), median.
    window_ms: 1500,
    // Goal: at most 200 MB of private memory at rest, the app and its
    // WebView2 processes together, 8 s after the window shows. Median.
    private_bytes: mib(240),
  },
  linux: {
    exe: mib(80),
    deb: mib(30),
    rpm: mib(30),
    appimage: mib(110),
  },
  macos: {
    // Universal (arm64 and x86_64 in one file).
    exe: mib(150),
    dmg: mib(60),
  },
};
