// Captures the 0.3.1 home prototype in pt/en x light/dark into design/v0.3.1/shots/:
// the first fold at 1440x900, the full page at 1440 and the full page on a 390 px phone.
// Playwright is not a dependency of the repository; run this from any folder that has it:
//
//   mkdir /tmp/pw && cd /tmp/pw && npm i playwright@1.57.0 && npx playwright install chromium
//   node <repo>/design/v0.3.1/scripts/shoot.mjs
import { createRequire } from "node:module";
import { mkdirSync } from "node:fs";
import { fileURLToPath, pathToFileURL } from "node:url";
import { join } from "node:path";

const require = createRequire(join(process.cwd(), "noop.js"));
const { chromium } = require("playwright");

const here = fileURLToPath(new URL("..", import.meta.url));
const out = join(here, "shots");
mkdirSync(out, { recursive: true });

const shots = [
  ["home-fold", { width: 1440, height: 900 }, false],
  ["home-full", { width: 1440, height: 900 }, true],
  ["home-phone", { width: 390, height: 844 }, true],
];

const browser = await chromium.launch(process.env.LP_CHROME ? { executablePath: process.env.LP_CHROME } : {});
let n = 0;
let failed = false;
for (const [name, viewport, fullPage] of shots) {
  for (const lang of ["pt", "en"]) {
    for (const theme of ["light", "dark"]) {
      const ctx = await browser.newContext({ viewport, deviceScaleFactor: 1, colorScheme: theme, reducedMotion: "reduce" });
      const tab = await ctx.newPage();
      const problems = [];
      tab.on("pageerror", (e) => problems.push(e.message));
      tab.on("console", (m) => (m.type() === "warning" || m.type() === "error" ? problems.push(m.text()) : 0));
      // Any request that is not a local file is a failure: the prototype must work offline.
      tab.on("request", (r) => (!r.url().startsWith("file:") && !r.url().startsWith("data:") ? problems.push(`network: ${r.url()}`) : 0));
      await tab.goto(pathToFileURL(join(here, "home.html")).href + `?lang=${lang}&theme=${theme}&shot`);
      await tab.evaluate(() => document.fonts.ready);
      const fonts = await tab.evaluate(() => [...document.fonts].filter((f) => f.status === "loaded").length);
      if (fonts < 2) problems.push(`only ${fonts} font faces loaded`);
      const overflow = await tab.evaluate(() => document.documentElement.scrollWidth - innerWidth);
      if (overflow > 0) problems.push(`horizontal overflow of ${overflow}px`);
      await tab.screenshot({ path: join(out, `${name}.${lang}.${theme}.png`), fullPage });
      if (problems.length) {
        failed = true;
        console.warn(`${name} ${lang} ${theme}:`, problems.join(" | "));
      }
      await ctx.close();
      n++;
    }
  }
}
await browser.close();
console.log(`shots: ${n} written to ${out}`);
if (failed) process.exit(1);
