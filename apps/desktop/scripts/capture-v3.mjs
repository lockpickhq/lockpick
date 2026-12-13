// SPDX-License-Identifier: AGPL-3.0-only
// Screenshots of the v3 desktop (style v3, 0.3.1) in light and dark, for design/:
// the three panes (projects | findings | detail with the attacker's path and the
// fix), the overview, history, the command palette and "Ask Lockpick". Uses the
// dev server's browser preview (mock engine, src/demo/fixture.json).
// Usage: npm run dev (in another terminal), then: node scripts/capture-v3.mjs
// Env: BASE (default http://localhost:1420/), CHANNEL (default chrome), LANGS, OUT.
import { chromium } from "playwright-core";
import { mkdirSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";

const base = process.env.BASE ?? "http://localhost:1420/";
const out = resolve(process.env.OUT ?? fileURLToPath(new URL("../../../design/v0.3.1/shots-desktop/", import.meta.url)));
mkdirSync(out, { recursive: true });

const browser = await chromium.launch({ channel: process.env.CHANNEL ?? "chrome" });
const errors = [];
async function page(lang, theme, query = "") {
  const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1, colorScheme: theme, reducedMotion: "reduce" });
  await ctx.addInitScript(([l]) => (localStorage.setItem("lp.lang", l), localStorage.setItem("lp.news", "0.3"), localStorage.setItem("lp.tour", "done")), [lang]);
  const p = await ctx.newPage();
  p.on("pageerror", (e) => errors.push(`pageerror ${e.message}`));
  p.on("console", (m) => m.type() === "error" && errors.push(`console ${m.text()}`));
  await p.goto(base + query);
  await p.waitForSelector(".win");
  await p.evaluate(() => document.fonts.ready);
  return p;
}
const shot = (p, name) => p.screenshot({ path: resolve(out, name + ".png") });

for (const lang of process.env.LANGS?.split(",") ?? ["pt", "en"]) {
  const L = (pt, en) => (lang === "pt" ? pt : en);
  for (const theme of ["light", "dark"]) {
    const p = await page(lang, theme);
    await p.getByRole("button", { name: L("Escolher pasta", "Choose folder") }).first().click();
    await p.waitForSelector(".overview");
    await p.waitForTimeout(300);
    await shot(p, `${lang}-painel.${theme}`);

    await p.locator(".side .item", { hasText: L("Achados", "Findings") }).click();
    await p.waitForSelector(".groups .row");
    // The list and the area tiles come in one by one: wait until they stop growing.
    for (let last = -1, now = 0; now !== last; ) {
      last = now;
      await p.waitForTimeout(400);
      now = await p.locator(".split .list .item, .cats .cat").count();
    }
    // A finding with an attacker's path, so the detail pane shows it with the fix.
    // Walk the list until a finding with an attacker's path is open.
    const n = await p.locator(".split .list .item").count();
    for (let i = 0; i < n && !(await p.locator(".detail .route").count()); i++) {
      await p.locator(".split .list .item").nth(i).click();
      await p.waitForTimeout(80);
    }
    await shot(p, `${lang}-tres-paineis.${theme}`);
    await p.locator(".detail .route").scrollIntoViewIfNeeded().catch(() => {});
    await p.waitForTimeout(100);
    await shot(p, `${lang}-caminho-correcao.${theme}`);

    await p.locator(".side .item", { hasText: L("Histórico", "History") }).click();
    await p.waitForTimeout(400);
    await shot(p, `${lang}-historico.${theme}`);

    await p.keyboard.press("Control+K");
    await p.waitForSelector(".palette, [role=dialog]");
    await p.keyboard.type(L("pergunte", "ask"));
    await p.waitForTimeout(150);
    await shot(p, `${lang}-paleta.${theme}`);
    await p.keyboard.press("Escape");

    if (await p.locator("button.ask-open").count()) {
      await p.locator("button.ask-open").first().click();
      await p.waitForSelector(".ask");
      await p.locator(".ask .chips button").first().click();
      await p.waitForSelector(".ask .msg.bot");
      await p.waitForTimeout(150);
      await shot(p, `${lang}-pergunte.${theme}`);
    }
    await p.context().close();
  }
}
await browser.close();
if (errors.length) {
  console.error(errors.join("\n"));
  process.exit(1);
}
console.log(`shots in ${out}`);
