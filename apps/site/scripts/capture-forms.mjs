// Browser end-to-end run of the forms and the download page against `wrangler dev`,
// saving screenshots to capturas/. Uses Cloudflare's Turnstile test keys (the
// widget shows and always passes), so it needs network. Run after npm run build:
//
//   node scripts/capture-forms.mjs     (needs a Playwright Chromium: npx playwright-core install chromium)
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";

const root = path.join(path.dirname(fileURLToPath(import.meta.url)), "..");
const out = path.join(root, "capturas");
fs.mkdirSync(out, { recursive: true });
const wrangler = path.join(root, "node_modules", "wrangler", "bin", "wrangler.js");
const ADMIN = "capture-admin-token-0123456789abcdef012345";
const port = 8821;
const base = `http://127.0.0.1:${port}`;

const persist = fs.mkdtempSync(path.join(os.tmpdir(), "lockpick-capture-"));
spawnSync(process.execPath, [wrangler, "d1", "migrations", "apply", "lockpick", "--local", "--persist-to", persist], { cwd: root, stdio: "ignore", env: { ...process.env, CI: "1" } });
const dev = spawn(process.execPath, [wrangler, "dev", "--port", String(port), "--ip", "127.0.0.1", "--persist-to", persist, "--show-interactive-dev-session=false",
  "--var", `ADMIN_TOKEN:${ADMIN}`, "--var", "TURNSTILE_SITE_KEY:1x00000000000000000000AA", "--var", "TURNSTILE_SECRET:1x0000000000000000000000000000000AA"],
  { cwd: root, stdio: "ignore", env: { ...process.env, CI: "1" } });

let failed = 0;
const check = (name, ok) => { console.log(`  ${ok ? "ok  " : "FAIL"}  ${name}`); if (!ok) failed++; };

try {
  for (let i = 0; i < 120; i++) { try { if ((await fetch(`${base}/api/config`)).ok) break; } catch {} await new Promise((r) => setTimeout(r, 500)); }
  const browser = await chromium.launch();
  const shot = async (page, name, opts = {}) => page.screenshot({ path: path.join(out, `${name}.png`), ...opts });

  const win = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0 Safari/537.36";
  const mac = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0 Safari/537.36";

  // Pricing section of the home page.
  {
    const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 }, colorScheme: "dark" });
    const page = await ctx.newPage();
    await page.goto(`${base}/pt/#pricing`);
    await page.locator("#pricing").screenshot({ path: path.join(out, "precos-pt.png") });
    check("Instalar -> /pt/download", (await page.locator("#pricing .plan >> nth=0 >> a").getAttribute("href")) === "/pt/download");
    check("Pro -> /pt/lista?plan=pro", (await page.locator("#pricing .plan >> nth=1 >> a").getAttribute("href")) === "/pt/lista?plan=pro");
    check("Enterprise -> /pt/contato", (await page.locator("#pricing .plan >> nth=3 >> a").getAttribute("href")) === "/pt/contato");
    await ctx.close();
  }

  // Waitlist: empty submit shows errors, then a real sign-up.
  {
    const ctx = await browser.newContext({ viewport: { width: 1440, height: 1000 }, colorScheme: "dark" });
    const page = await ctx.newPage();
    const errors = [];
    page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
    page.on("pageerror", (e) => errors.push(String(e)));
    await page.goto(`${base}/pt/lista?plan=team`);
    check("?plan=team preselects Team", await page.locator("input[name=plan][value=team]").isChecked());
    await page.frameLocator("iframe[src*='challenges.cloudflare.com']").locator("body").waitFor({ timeout: 20000 }).catch(() => {});
    await page.waitForTimeout(3000);
    await shot(page, "lista-pt");
    await page.click("button[type=submit]");
    check("empty submit shows the email error", await page.locator("#err-email").isVisible());
    check("empty submit shows the consent error", await page.locator("#err-consent").isVisible());
    await shot(page, "lista-pt-erros");
    await page.fill("[name=email]", "teste@example.com");
    await page.fill("[name=name]", "Teste");
    await page.selectOption("[name=projects]", "2-5");
    await page.check("[name=consent]");
    await page.click("button[type=submit]");
    await page.locator("[data-ok]").waitFor({ state: "visible", timeout: 15000 });
    check("success message names the email and plan", (await page.locator("[data-ok-text]").textContent()).includes("teste@example.com") && (await page.locator("[data-ok-text]").textContent()).includes("Team"));
    await shot(page, "lista-pt-sucesso");
    check("no console errors (CSP, scripts)", errors.length === 0);
    if (errors.length) console.log(errors.join("\n"));
    await ctx.close();
  }

  // Waitlist in English, light theme, phone width.
  {
    const ctx = await browser.newContext({ viewport: { width: 390, height: 844 }, colorScheme: "light", deviceScaleFactor: 2 });
    const page = await ctx.newPage();
    await page.goto(`${base}/waitlist`);
    await page.waitForTimeout(2500);
    await shot(page, "waitlist-en-390", { fullPage: true });
    await ctx.close();
  }

  // Enterprise contact.
  {
    const ctx = await browser.newContext({ viewport: { width: 1440, height: 1100 }, colorScheme: "dark" });
    const page = await ctx.newPage();
    await page.goto(`${base}/pt/contato`);
    await page.waitForTimeout(2500);
    await page.fill("[name=name]", "Ana Souza");
    await page.fill("[name=email]", "ana@empresa.com.br");
    await page.fill("[name=company]", "Empresa");
    await page.selectOption("[name=size]", "51-200");
    await page.fill("[name=message]", "Queremos rodar o Lockpick na nossa infraestrutura, com SSO.");
    await page.check("[name=consent]");
    await shot(page, "contato-pt");
    await page.click("button[type=submit]");
    await page.locator("[data-ok]").waitFor({ state: "visible", timeout: 15000 });
    await shot(page, "contato-pt-sucesso");
    check("contact form succeeds", true);
    await ctx.close();
  }

  // Download page: Windows visitor (PT) and macOS visitor (EN, light).
  for (const [name, ua, url, scheme] of [["download-pt-windows", win, "/pt/download", "dark"], ["download-en-macos", mac, "/download", "light"]]) {
    const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 }, colorScheme: scheme, userAgent: ua });
    const page = await ctx.newPage();
    await page.goto(`${base}${url}`);
    await page.waitForFunction(() => document.querySelector("[data-version]")?.textContent, null, { timeout: 30000 });
    check(`${name}: version and checksums loaded`, (await page.locator("[data-version]").textContent()).includes("v0."));
    const href = await page.locator("[data-primary]").getAttribute("data-file");
    check(`${name}: primary button -> ${href}`, ua === win ? href.endsWith("windows-x64-setup.exe") : href.endsWith("macos-universal.dmg"));
    await shot(page, name, { fullPage: true });
    await ctx.close();
  }

  const csv = await fetch(`${base}/api/admin/waitlist.csv`, { headers: { Authorization: `Bearer ${ADMIN}` } }).then((r) => r.text());
  check("both browser entries are in the export", csv.includes("teste@example.com,team,Teste") && csv.includes("ana@empresa.com.br,enterprise"));
  await browser.close();
} finally {
  dev.kill();
}
console.log(failed ? `${failed} failed` : `screenshots in ${path.relative(process.cwd(), out)}`);
process.exit(failed ? 1 : 0);
