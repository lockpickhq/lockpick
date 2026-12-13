// SPDX-License-Identifier: AGPL-3.0-only
// Pictures of the app for the site and the README (0.5), from the dev state catalog:
// the same example report ("shop", 28/100, 16 problems in 21 places) on every screen,
// dark theme, 2x. Run the dev server first (`npm run dev`), then:
//
//   node scripts/capture-promo.mjs [base-url]
//
// Writes, for pt and en:
//   apps/site/public/landing/v0.5/app-<screen>.<lang>.{2560,1280}.webp  the whole window
//   apps/site/public/landing/v0.5/app-hero.<lang>.{2880,1440}.webp      the window without
//       the title bar (no system controls) on the hero's stage, with its red light
//   apps/site/public/landing/v0.5/app-score.<lang>.webp, app-route.<lang>.webp
//       phone crops (2x): the grade card and the attack path card of the overview
//   apps/desktop/capturas/0.5/<lang>-<screen>.webp  the whole window on the stage (README)
//
// The title bar's version number is hidden: the catalog's mock says 0.3.0.
import { chromium } from "playwright-core";
import { mkdirSync } from "node:fs";
import { writeFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const repo = join(here, "..", "..", "..");
const site = join(repo, "apps", "site", "public", "landing", "v0.5");
const readme = join(repo, "apps", "desktop", "capturas", "0.5");
mkdirSync(site, { recursive: true });
mkdirSync(readme, { recursive: true });

const base = process.argv[2] ?? "http://localhost:1420/";
const W = 1280;
const H = 820;
const screens = [
  ["overview", "screen-overview"],
  ["findings", "screen-report"],
  ["paths", "screen-paths"],
  ["fixall", "screen-fixall"],
  ["history", "screen-history"],
];
// The hero's stage on the site (apps/site/src/styles/landing.css): a soft red light
// from the top over near-black.
const STAGE = "radial-gradient(60% 80% at 50% 0%, rgba(255, 92, 92, 0.16), transparent 70%), linear-gradient(180deg, #161616, #0d0d0c 90%)";
const HIDE_VERSION = ".tb .ver { visibility: hidden; }";

const browser = await chromium.launch();

async function open(lang, state, { width = W, height = H, css = "" } = {}) {
  const ctx = await browser.newContext({
    viewport: { width, height }, deviceScaleFactor: 2, colorScheme: "dark", reducedMotion: "reduce",
    locale: lang === "pt" ? "pt-BR" : "en-US", timezoneId: "America/Sao_Paulo",
  });
  const page = await ctx.newPage();
  await page.goto(`${base}?state=${state}&theme=dark&lang=${lang}`);
  await page.locator("[data-catalog-ready]").waitFor({ timeout: 20_000 });
  await page.addStyleTag({ content: HIDE_VERSION + css });
  await page.waitForTimeout(250);
  return { ctx, page };
}

/** One PNG (2x) placed on the stage: padding around it, the window's corners and shadow. */
async function onStage(png, cssW, cssH, { pad = [64, 80, 64, 80], radius = 12 } = {}) {
  const [t, r, b, l] = pad;
  const ctx = await browser.newContext({ viewport: { width: cssW + l + r, height: cssH + t + b }, deviceScaleFactor: 2 });
  const page = await ctx.newPage();
  await page.setContent(
    `<body style="margin:0;background:${STAGE};width:100vw;height:100vh;overflow:hidden">` +
      `<img style="display:block;margin:${t}px 0 0 ${l}px;width:${cssW}px;height:${cssH}px;border-radius:${radius}px;` +
      `box-shadow:0 30px 80px rgba(0,0,0,.6),0 0 0 1px rgba(255,255,255,.07)" src="data:image/png;base64,${png.toString("base64")}"></body>`,
  );
  await page.locator("img").evaluate((i) => i.decode());
  const out = await page.screenshot();
  await ctx.close();
  return out;
}

/** PNG to WebP, by the browser's own encoder; `scale` resizes first (0.5 for the 1x copy). */
async function webp(png, file, scale = 1, quality = 0.9) {
  const ctx = await browser.newContext();
  const page = await ctx.newPage();
  const data = await page.evaluate(
    async ({ b64, scale, quality }) => {
      const img = new Image();
      img.src = `data:image/png;base64,${b64}`;
      await img.decode();
      const c = document.createElement("canvas");
      c.width = Math.round(img.naturalWidth * scale);
      c.height = Math.round(img.naturalHeight * scale);
      const g = c.getContext("2d");
      g.imageSmoothingQuality = "high";
      g.drawImage(img, 0, 0, c.width, c.height);
      return c.toDataURL("image/webp", quality).split(",")[1];
    },
    { b64: png.toString("base64"), scale, quality },
  );
  await ctx.close();
  await writeFile(file, Buffer.from(data, "base64"));
  console.log(file.slice(repo.length + 1));
}

for (const lang of ["pt", "en"]) {
  for (const [name, state] of screens) {
    const { ctx, page } = await open(lang, state);
    const win = await page.screenshot();
    await ctx.close();
    await webp(win, join(site, `app-${name}.${lang}.2560.webp`));
    await webp(win, join(site, `app-${name}.${lang}.1280.webp`), 0.5);
    await webp(await onStage(win, W, H), join(readme, `${lang}-${name}.webp`));
  }

  // The hero: no title bar, so no system controls, on the stage.
  {
    const css = "header.tb { display: none !important; } .win { grid-template-rows: minmax(0, 1fr) !important; }";
    const { ctx, page } = await open(lang, "screen-overview", { height: H - 40, css });
    const win = await page.screenshot();
    await ctx.close();
    const staged = await onStage(win, W, H - 40, { pad: [72, 80, 0, 80], radius: 14 });
    await webp(staged, join(site, `app-hero.${lang}.2880.webp`));
    await webp(staged, join(site, `app-hero.${lang}.1440.webp`), 0.5);
  }

  // Phone crops: the grade card and the attack path card, each on a strip of stage.
  {
    const { ctx, page } = await open(lang, "screen-overview");
    for (const [name, sel] of [["score", ".overview .score.card"], ["route", ".overview .path.card"]]) {
      const el = page.locator(sel);
      const box = await el.boundingBox();
      const png = await el.screenshot();
      await webp(await onStage(png, Math.round(box.width), Math.round(box.height), { pad: [24, 24, 24, 24], radius: 14 }), join(site, `app-${name}.${lang}.webp`));
    }
    await ctx.close();
  }
}

await browser.close();
