// SPDX-License-Identifier: AGPL-3.0-only
// Screenshots of the main screens for capturas/, using the dev server's
// browser preview (real engine output recorded in src/demo/fixture.json).
// Usage: npm run dev (in another terminal), then: npm run capture
import { chromium } from "playwright-core";
import { mkdirSync } from "node:fs";

const base = process.env.BASE ?? "http://localhost:1420/";
const out = new URL("../capturas/", import.meta.url);
mkdirSync(out, { recursive: true });

const browser = await chromium.launch({ channel: process.env.CHANNEL ?? "chrome" });
async function page(lang, theme, query = "") {
  const ctx = await browser.newContext({ viewport: { width: 1280, height: 820 }, deviceScaleFactor: 2, colorScheme: theme });
  await ctx.addInitScript(([l]) => (localStorage.setItem("lp.lang", l), localStorage.setItem("lp.news", "0.3")), [lang]);
  const p = await ctx.newPage();
  p.on("pageerror", (e) => console.error("pageerror", e.message));
  p.on("console", (m) => m.type() === "error" && console.error("console", m.text()));
  await p.goto(base + query);
  await p.waitForSelector(".win");
  await p.evaluate(() => document.fonts.ready);
  return p;
}
const shot = (p, name) => p.screenshot({ path: new URL(name + ".png", out).pathname.replace(/^\/([A-Za-z]:)/, "$1") });
const pick = (p, name) => p.getByRole("button", { name }).first().click();

for (const lang of process.env.LANGS?.split(",") ?? ["pt", "en"]) {
  const L = (pt, en) => (lang === "pt" ? pt : en);

  let p = await page(lang, "dark", "?fresh");
  await shot(p, `${lang}-01-inicio`);
  await p.close();

  p = await page(lang, "dark", "?hold=4");
  await pick(p, L("Escolher pasta", "Choose folder"));
  await p.locator(".row.sub").nth(3).waitFor();
  await p.waitForTimeout(150);
  await shot(p, `${lang}-02-varredura`);
  await p.close();

  p = await page(lang, "dark");
  await pick(p, L("Escolher pasta", "Choose folder"));
  await p.waitForSelector(".overview");
  await shot(p, `${lang}-03-painel`);
  await p.locator(".side .item", { hasText: L("Achados", "Findings") }).click();
  await p.waitForSelector(".groups .row");
  await p.locator(".item", { hasText: "Row Level Security" }).first().click();
  await p.waitForTimeout(100);
  await shot(p, `${lang}-03-laudo-achados`);

  await p.locator(".item").filter({ has: p.locator(".ititle", { hasText: /webhook/i }) }).first().click();
  await pick(p, L("Corrigir automaticamente", "Fix automatically"));
  await p.waitForSelector(".patches");
  await p.locator(".ph").nth(1).click();
  await p.waitForTimeout(100);
  await shot(p, `${lang}-04-corrigir-diff`);

  await pick(p, L("Aplicar correção", "Apply fix"));
  await p.waitForSelector(".done");
  await shot(p, `${lang}-05-corrigido-verificado`);
  await pick(p, L("Ver laudo atualizado", "See updated report"));
  await p.waitForTimeout(100);
  await shot(p, `${lang}-06-laudo-depois`);

  await p.locator(".side .item", { hasText: L("Histórico", "History") }).click();
  await p.waitForSelector(".list .row");
  await shot(p, `${lang}-07-historico`);

  await p.locator(".side .item", { hasText: L("Configurações", "Settings") }).click();
  await shot(p, `${lang}-08-configuracoes`);
  await p.close();
}

const light = await page("pt", "light");
await light.getByRole("button", { name: "Escolher pasta" }).first().click();
await light.waitForSelector(".overview");
await light.locator(".side .item", { hasText: "Achados" }).click();
await light.waitForSelector(".groups .row");
await light.locator(".item", { hasText: "Row Level Security" }).first().click();
await shot(light, "pt-09-laudo-tema-claro");
await browser.close();
console.log("saved to", out.pathname);
