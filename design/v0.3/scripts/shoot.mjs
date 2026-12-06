// Captures every prototype in pt/en x dark/light into design/v0.3/shots/.
// Playwright is not a dependency of the repository; run this from any folder that has it:
//
//   mkdir /tmp/pw && cd /tmp/pw && npm i playwright@1.57.0 && npx playwright install chromium
//   node <repo>/design/v0.3/scripts/shoot.mjs            # all screens
//   node <repo>/design/v0.3/scripts/shoot.mjs project    # only names containing "project"
import { createRequire } from "node:module";
import { mkdirSync } from "node:fs";
import { fileURLToPath, pathToFileURL } from "node:url";
import { join } from "node:path";

const require = createRequire(join(process.cwd(), "noop.js"));
const { chromium } = require("playwright");

const here = fileURLToPath(new URL("..", import.meta.url));
const out = join(here, "shots");
mkdirSync(out, { recursive: true });

const desk = { width: 1280, height: 800 };
const screens = [
  ["desktop-1-whats-new", "desktop/whats-new.html", desk],
  ["desktop-2-home", "desktop/home.html", desk],
  ["desktop-3-github-connect", "desktop/github-connect.html", desk],
  ["desktop-4-github-repos", "desktop/github.html", desk],
  ["desktop-5-project", "desktop/project.html", desk],
  ["desktop-6-attack-path", "desktop/attack-path.html", desk],
  ["desktop-7-fix-all", "desktop/fix-all.html", desk],
  ["cli-1-home", "cli/home.html", { width: 1000, height: 640 }],
  ["cli-2-scan", "cli/scan.html", { width: 1000, height: 900 }],
  ["site-1-landing", "site/landing.html", { width: 1440, height: 900 }, true],
  ["site-2-landing-phone", "site/landing.html", { width: 390, height: 844 }, true],
  ["system-tokens", "system.html", { width: 1280, height: 900 }, true],
];

const only = process.argv[2];
// LP_CHROME points at any Chromium when the one matching this Playwright is not installed.
const browser = await chromium.launch(process.env.LP_CHROME ? { executablePath: process.env.LP_CHROME } : {});
let n = 0;
for (const [name, page, viewport, fullPage] of screens) {
  if (only && !name.includes(only)) continue;
  for (const lang of ["pt", "en"]) {
    for (const theme of ["dark", "light"]) {
      const ctx = await browser.newContext({ viewport, deviceScaleFactor: 1, colorScheme: theme, reducedMotion: "reduce" });
      const tab = await ctx.newPage();
      const errors = [];
      tab.on("pageerror", (e) => errors.push(e.message));
      tab.on("console", (m) => m.type() === "warning" || m.type() === "error" ? errors.push(m.text()) : 0);
      const url = pathToFileURL(join(here, page)).href + `?lang=${lang}&theme=${theme}&shot`;
      await tab.goto(url);
      // Wait for every frame, its fonts and images (the landing shows the desktop capture).
      for (const f of tab.frames()) {
        await f.waitForLoadState("load");
        await f.evaluate(() => document.fonts.ready);
      }
      await tab.evaluate(() => Promise.all([...document.images].map((i) => i.complete || new Promise((r) => (i.onload = i.onerror = r)))));
      const file = join(out, `${name}.${lang}.${theme}.png`);
      await tab.screenshot({ path: file, fullPage: !!fullPage });
      if (errors.length) console.warn(`${name} ${lang} ${theme}:`, errors.join(" | "));
      await ctx.close();
      n++;
    }
  }
}
await browser.close();
console.log(`shots: ${n} written to ${out}`);
