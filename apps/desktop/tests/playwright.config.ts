// SPDX-License-Identifier: AGPL-3.0-only
// Accessibility and visual regression of the desktop UI, driven through the
// dev-only state catalog (src/demo/catalog: ?state=<id>&theme=&lang=) and the
// mock-backed screens. See README.md.
import { defineConfig, devices } from "@playwright/test";

const port = Number(process.env.PORT ?? 1420);
const ci = !!process.env.CI;

export default defineConfig({
  testDir: ".",
  outputDir: "results",
  fullyParallel: true,
  forbidOnly: ci,
  retries: 0,
  // axe on a full page takes a few seconds; a loaded runner needs more room.
  timeout: 60_000,
  workers: ci ? 2 : 4,
  // A missing baseline is written, never an existing one overwritten. In CI
  // the job then fails on any new file and uploads it for review (see
  // .github/workflows/quality.yml), so nothing is accepted silently.
  updateSnapshots: "missing",
  reporter: ci ? [["list"], ["html", { open: "never", outputFolder: "report" }]] : "list",
  // One baseline per OS: fonts rasterize differently on each. CI compares
  // the Linux ones; `npm run visual:update` in the Playwright image makes them.
  snapshotPathTemplate: "{testDir}/__screenshots__/{platform}/{arg}{ext}",
  expect: {
    toHaveScreenshot: {
      animations: "disabled",
      caret: "hide",
      scale: "css",
      // Anti-aliasing noise only; a moved or recolored element is far more.
      maxDiffPixelRatio: 0.001,
      threshold: 0.15,
    },
  },
  use: {
    baseURL: `http://localhost:${port}/`,
    ...devices["Desktop Chrome"],
    viewport: { width: 1280, height: 820 },
    deviceScaleFactor: 1,
    reducedMotion: "reduce",
    timezoneId: "America/Sao_Paulo",
    locale: "pt-BR",
    trace: "retain-on-failure",
  },
  projects: [
    { name: "a11y", testMatch: "a11y.spec.ts" },
    { name: "visual", testMatch: "visual.spec.ts" },
    { name: "trusted-types", testMatch: "trusted.spec.ts" },
    { name: "keyboard", testMatch: "keyboard.spec.ts" },
  ],
  webServer: {
    // The app's own dev server: the catalog only exists in dev builds.
    command: `npm --prefix .. run dev -- --port ${port} --strictPort`,
    url: `http://localhost:${port}/?catalog`,
    reuseExistingServer: !ci,
    timeout: 120_000,
  },
});
