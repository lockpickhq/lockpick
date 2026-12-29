// Renders the Open Graph images (link previews) for EN and PT to public/og-en.png and public/og-pt.png.
// Uses the same fonts and logo as the site, rendered by a local Chromium through playwright-core.
//
//   npm run build-og   (needs a Playwright Chromium: npx playwright-core install chromium)
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.join(here, "..");
// Fonts go in as data URLs: a page built with setContent cannot load file:// fonts.
const font = (pkg, file) => `data:font/woff2;base64,${fs.readFileSync(path.join(root, "node_modules", pkg, "files", file)).toString("base64")}`;
const lockup = fs.readFileSync(path.join(root, "public/brand/lockup.svg"), "utf8");

const copy = {
  en: { h1: "The security scanner for apps built with AI", sub: "Finds the holes, proves them, writes the fix and re-checks it.", foot: "Open source · runs on your machine" },
  pt: { h1: "O scanner de segurança para apps feitos com IA", sub: "Acha as falhas, prova, escreve a correção e confere de novo.", foot: "Open source · roda na sua máquina" },
};

const page = (c) => `<!doctype html><meta charset="utf-8"><style>
@font-face { font-family: GM; src: url(${font("@fontsource-variable/geist-mono", "geist-mono-latin-wght-normal.woff2")}); font-weight: 100 900; }
@font-face { font-family: GS; src: url(${font("@fontsource-variable/geist", "geist-latin-wght-normal.woff2")}); font-weight: 100 900; }
* { margin: 0; box-sizing: border-box; }
body { width: 1200px; height: 630px; background: #0d0d0c; color: #ededed; padding: 72px 80px; display: flex; flex-direction: column; justify-content: space-between; }
.logo svg { height: 56px; width: auto; color: #ededed; display: block; }
h1 { font: 600 68px/1.05 GS; letter-spacing: -0.035em; max-width: 24ch; text-wrap: balance; }
p { font: 400 26px/1.4 GS; color: #a3a3a3; margin-top: 24px; max-width: 50ch; }
.foot { display: flex; justify-content: space-between; font: 400 20px/1 GM; color: #8c8c8c; border-top: 1px solid #262626; padding-top: 28px; }
</style><div class="logo">${lockup}</div><div><h1>${c.h1}</h1><p>${c.sub}</p></div><div class="foot"><span>${c.foot}</span><span>getlockpick.com</span></div>`;

const browser = await chromium.launch();
const tab = await browser.newPage({ viewport: { width: 1200, height: 630 } });
for (const [lang, c] of Object.entries(copy)) {
  await tab.setContent(page(c), { waitUntil: "load" });
  await tab.evaluate(() => document.fonts.ready);
  await tab.screenshot({ path: path.join(root, `public/og-${lang}.png`) });
}
await browser.close();
console.log("og -> public/og-en.png, public/og-pt.png");
