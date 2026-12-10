// The 0.3.2 look (the 0.3.0 identity, back), checked in a real browser on the
// built site (dist/):
// - dark by default, whatever the system prefers (the toggle and the docs'
//   select choose light, under one key);
// - no request leaves the origin (local fonts, no CDN, no analytics);
// - every severity pill keeps WCAG AA (4.5:1) on the background it sits on;
// - axe finds nothing (WCAG 2.1 AA rules, color contrast included) in either
//   theme, when axe-core is installed (apps/desktop/tests has it);
// - the home's hero keeps its real attack path;
// - no page scrolls sideways on a phone.
// Screenshots go to design/v0.3.2/shots-site/ (SHOTS=0 skips them).
// Run after `npm run build`: node scripts/test-look.mjs
import fs from "node:fs";
import http from "node:http";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { parseHeaders } from "./security-headers.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
const dist = path.resolve(here, "../dist");
const shotsDir = path.resolve(here, "../../../design/v0.3.2/shots-site");
const shots = process.env.SHOTS !== "0";
let passed = 0, failed = 0;
const check = (name, ok, extra = "") => {
  if (ok) passed++; else failed++;
  console.log(`${ok ? "  ok  " : "  FAIL"}  ${name}${ok || !extra ? "" : `  (${extra})`}`);
};

const { chromium } = await import("playwright-core");
const headerRules = parseHeaders(fs.readFileSync(path.join(dist, "_headers"), "utf8"));
const glob = (p) => new RegExp(`^${p.replace(/[.+?^${}()|[\]\\]/g, "\\$&").replace(/\*/g, ".*")}$`);
const headersFor = (urlPath) => {
  const out = {};
  for (const r of headerRules) {
    if (!glob(r.path).test(urlPath)) continue;
    for (const d of r.detach) delete out[d];
    Object.assign(out, r.headers);
  }
  return out;
};
const mime = { ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".css": "text/css", ".woff2": "font/woff2", ".woff": "font/woff", ".svg": "image/svg+xml", ".png": "image/png", ".webp": "image/webp", ".json": "application/json", ".webmanifest": "application/manifest+json" };
const server = http.createServer((req, res) => {
  const u = new URL(req.url, "http://x");
  let f = path.join(dist, decodeURIComponent(u.pathname));
  if (!f.startsWith(dist)) return res.writeHead(403).end();
  // /api/* is the Worker (tested by test-worker.mjs); here it answers like an
  // empty release feed so the download page shows its "no build yet" state.
  if (u.pathname.startsWith("/api/")) return res.writeHead(200, { "content-type": "application/json" }).end("{}");
  if (fs.existsSync(f) && fs.statSync(f).isDirectory()) f = path.join(f, "index.html");
  else if (!fs.existsSync(f) && fs.existsSync(`${f}.html`)) f = `${f}.html`;
  if (!fs.existsSync(f)) return res.writeHead(404).end();
  res.writeHead(200, { "content-type": mime[path.extname(f)] ?? "application/octet-stream", ...headersFor(u.pathname) }).end(fs.readFileSync(f));
});
await new Promise((ok) => server.listen(0, "127.0.0.1", ok));
const origin = `http://127.0.0.1:${server.address().port}`;
const browser = await chromium.launch();
if (shots) fs.mkdirSync(shotsDir, { recursive: true });

// Contrast of every .sev pill against the first opaque background behind it,
// with the pill's own translucent tint composited on top.
const sevContrast = () => {
  const rgba = (s) => { const m = s.match(/[\d.]+/g)?.map(Number) ?? [0, 0, 0, 0]; return { r: m[0], g: m[1], b: m[2], a: m[3] ?? 1 }; };
  const over = (top, base) => ({ r: top.r * top.a + base.r * (1 - top.a), g: top.g * top.a + base.g * (1 - top.a), b: top.b * top.a + base.b * (1 - top.a), a: 1 });
  const lum = (c) => { const f = (v) => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; }; return 0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b); };
  const ratio = (a, b) => { const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p); return (x + 0.05) / (y + 0.05); };
  const out = [];
  for (const el of document.querySelectorAll(".sev")) {
    if (!el.getClientRects().length || !el.textContent.trim()) continue;
    const layers = [];
    for (let n = el; n; n = n.parentElement) {
      const c = rgba(getComputedStyle(n).backgroundColor);
      if (c.a > 0) layers.push(c);
      if (c.a >= 1) break;
    }
    let bg = { r: 255, g: 255, b: 255, a: 1 };
    for (const l of layers.reverse()) bg = over(l, bg);
    const fg = over(rgba(getComputedStyle(el).color), bg);
    out.push({ text: el.textContent.trim(), cls: el.className, ratio: Math.round(ratio(fg, bg) * 100) / 100 });
  }
  return out;
};

const pages = [
  ["home", "/"], ["home", "/pt/"], ["rules", "/rules"], ["rules", "/pt/regras"],
  ["chat", "/chat"], ["chat", "/pt/chat"], ["docs", "/docs/getting-started"], ["docs", "/pt/docs/getting-started"],
  ["download", "/download"], ["download", "/pt/download"],
];
// axe-core, taken from the desktop tests' install (no new dependency here).
const axePath = [path.resolve(here, "../node_modules/axe-core/axe.min.js"), path.resolve(here, "../../desktop/tests/node_modules/axe-core/axe.min.js")].find((f) => fs.existsSync(f));
const axeSource = axePath ? fs.readFileSync(axePath, "utf8") : null;
if (!axeSource) console.log("  skip  axe: axe-core is not installed (npm ci in apps/desktop/tests)");
const axeRun = async (page) => {
  // Evaluated over the DevTools protocol, which the page's CSP does not block
  // (an injected <script> would be, and would count as a CSP violation).
  if (!(await page.evaluate(() => !!window.axe))) await page.evaluate(`${axeSource};0`);
  return page.evaluate(async () => {
    const r = await window.axe.run(document, { runOnly: { type: "tag", values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"] }, resultTypes: ["violations"] });
    return r.violations.map((v) => `${v.id} x${v.nodes.length}: ${v.nodes[0]?.target?.join(" ")}`);
  });
};
const exists = (p) => [p, `${p}.html`, path.join(p, "index.html")].some((f) => fs.existsSync(path.join(dist, f)));

for (const scheme of ["dark", "light"]) {
  console.log(`system prefers ${scheme}`);
  for (const [kind, url] of pages) {
    if (!exists(url)) { check(`${url}: page exists`, false); continue; }
    for (const [w, h, tag] of [[1440, 900, "desktop"], [390, 844, "phone"]]) {
      const ctx = await browser.newContext({ viewport: { width: w, height: h }, colorScheme: scheme, deviceScaleFactor: tag === "phone" ? 2 : 1 });
      const page = await ctx.newPage();
      const outside = [];
      page.on("request", (r) => { const u = r.url(); if (!u.startsWith(origin) && !u.startsWith("data:") && !u.startsWith("blob:")) outside.push(u); });
      const errors = [];
      page.on("pageerror", (e) => errors.push(String(e)));
      page.on("console", (m) => { if (m.type() === "error") errors.push(m.text()); });
      page.on("response", (r) => { if (r.status() >= 400) errors.push(`${r.status()} ${r.url().replace(origin, "")}`); });
      await page.goto(origin + url, { waitUntil: "networkidle" });
      await page.evaluate(() => document.fonts.ready);
      const label = `${url} ${tag}`;
      check(`${label}: no request leaves the site`, outside.length === 0, outside.slice(0, 3).join(", "));
      check(`${label}: no script error or CSP violation`, errors.length === 0, errors.slice(0, 2).join(" | "));
      if (tag === "desktop") {
        const bg = await page.evaluate(() => getComputedStyle(document.body).backgroundColor);
        const dark = await page.evaluate(() => { const m = getComputedStyle(document.body).backgroundColor.match(/\d+/g).map(Number); return (m[0] + m[1] + m[2]) / 3 < 100; });
        check(`${label}: dark by default (system: ${scheme})`, dark, bg);
        const sev = await page.evaluate(sevContrast);
        const bad = sev.filter((s) => s.ratio < 4.5);
        check(`${label}: ${sev.length} severity pill(s) at AA 4.5:1`, bad.length === 0, bad.slice(0, 3).map((s) => `${s.text} ${s.ratio}`).join(", "));
        if (kind === "home") {
          const stops = await page.evaluate(() => document.querySelectorAll(".hero .route .stop").length);
          check(`${label}: the hero shows the attack path (${stops} stops)`, stops >= 3, String(stops));
          const fonts = await page.evaluate(() => [...document.fonts].filter((f) => f.status === "loaded").map((f) => f.family));
          check(`${label}: local fonts loaded`, fonts.some((f) => /Geist/.test(f)), fonts.join(","));
        }
        if (axeSource && scheme === "dark") {
          for (const theme of ["dark", "light"]) {
            await page.evaluate((t) => { document.documentElement.dataset.theme = t; }, theme);
            await page.waitForTimeout(400); // the color transitions (220 ms at most) settle first
            const v = await axeRun(page);
            check(`${label}: axe clean (${theme} theme)`, v.length === 0, v.slice(0, 3).join(" | "));
          }
          await page.evaluate(() => { document.documentElement.dataset.theme = "dark"; });
        }
      } else {
        const over = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
        check(`${label}: no sideways scroll`, over <= 1, `${over}px`);
      }
      if (shots && kind !== "download") {
        const slug = url.replace(/^\/(pt\/)?/, "").replace(/\/$/, "").replace(/\//g, "-") || "home";
        const name = `${url.startsWith("/pt") ? "pt" : "en"}-${slug}.${tag}.${scheme}.png`;
        await page.screenshot({ path: path.join(shotsDir, name), fullPage: kind === "home" && tag === "desktop" });
      }
      await ctx.close();
    }
  }
}

// Dark by default; the toggle picks light, it survives a reload and it is the
// docs' choice too: one preference, under Starlight's key.
{
  const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 }, colorScheme: "light" });
  const page = await ctx.newPage();
  await page.goto(`${origin}/`, { waitUntil: "networkidle" });
  const pressed = () => page.getAttribute("[data-theme-toggle]", "aria-pressed");
  check("theme toggle: pressed while dark shows (the default)", (await pressed()) === "true", String(await pressed()));
  await page.click("[data-theme-toggle]");
  check("theme toggle: not pressed once light shows", (await pressed()) === "false", String(await pressed()));
  const keys = await page.evaluate(() => ({ sl: localStorage.getItem("starlight-theme"), old: localStorage.getItem("theme") }));
  check("theme toggle: kept under starlight-theme only", keys.sl === "light" && keys.old === null, JSON.stringify(keys));
  await page.reload({ waitUntil: "networkidle" });
  const theme = await page.evaluate(() => document.documentElement.dataset.theme);
  check("theme toggle: chosen theme survives a reload", theme === "light", String(theme));
  check("theme toggle: still not pressed after a reload", (await pressed()) === "false", String(await pressed()));
  await page.goto(`${origin}/pt/docs/getting-started`, { waitUntil: "networkidle" });
  const docs = await page.evaluate(() => ({ theme: document.documentElement.dataset.theme, select: document.querySelector("lp-theme-select select")?.value }));
  check("theme: the docs follow the site's choice", docs.theme === "light" && docs.select === "light", JSON.stringify(docs));
  // The docs' own select (dark) is the site's choice too.
  await page.selectOption("lp-theme-select select", "dark");
  await page.goto(`${origin}/pt/`, { waitUntil: "networkidle" });
  const back = await page.evaluate(() => document.documentElement.dataset.theme);
  check("theme: the site follows the docs' choice", back === "dark", String(back));
  await ctx.close();
}

// The docs open dark too, with no choice saved, whatever the system prefers.
{
  const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 }, colorScheme: "light" });
  const page = await ctx.newPage();
  await page.goto(`${origin}/docs/getting-started`, { waitUntil: "networkidle" });
  const docs = await page.evaluate(() => ({ theme: document.documentElement.dataset.theme, select: document.querySelector("lp-theme-select select")?.value }));
  check("theme: the docs are dark by default", docs.theme === "dark" && docs.select === "dark", JSON.stringify(docs));
  await ctx.close();
}

// A preference saved by 0.3.0 (key "theme") moves to the shared key.
{
  const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 }, colorScheme: "light" });
  await ctx.addInitScript(() => { if (!sessionStorage.getItem("seeded")) { sessionStorage.setItem("seeded", "1"); localStorage.setItem("theme", "light"); } });
  const page = await ctx.newPage();
  await page.goto(`${origin}/`, { waitUntil: "networkidle" });
  const r = await page.evaluate(() => ({ theme: document.documentElement.dataset.theme, sl: localStorage.getItem("starlight-theme"), old: localStorage.getItem("theme") }));
  check("theme: the old key is migrated", r.theme === "light" && r.sl === "light" && r.old === null, JSON.stringify(r));
  await ctx.close();
}

// The phone menu (<details>) closes with Esc (focus back on its button), a
// click outside and Tab out of its last link.
{
  const ctx = await browser.newContext({ viewport: { width: 390, height: 844 } });
  const page = await ctx.newPage();
  await page.goto(`${origin}/pt/`, { waitUntil: "networkidle" });
  const open = () => page.evaluate(() => document.querySelector("details.menu").open);
  await page.click("details.menu summary");
  check("menu: opens", await open());
  await page.keyboard.press("Escape");
  const focus = await page.evaluate(() => document.activeElement?.matches("details.menu summary"));
  check("menu: Esc closes it and the focus is on its button", !(await open()) && focus === true);
  await page.click("details.menu summary");
  await page.mouse.click(20, 600);
  check("menu: a click outside closes it", !(await open()));
  await page.click("details.menu summary");
  await page.focus("details.menu .menu-panel a:last-of-type");
  await page.keyboard.press("Tab");
  check("menu: Tab out of it closes it", !(await open()));
  await page.click("details.menu summary");
  await page.click("details.menu .menu-panel", { position: { x: 4, y: 4 } });
  check("menu: a click on its own panel keeps it open", await open());
  await ctx.close();
}

// Every box that scrolls sideways (code blocks, terminals, commands) takes
// the keyboard focus (axe scrollable-region-focusable), from the first paint.
for (const url of ["/pt/docs/getting-started", "/pt/docs/ci", "/docs/getting-started", "/docs/ci", "/", "/pt/", "/chat", "/pt/download"]) {
  const ctx = await browser.newContext({ viewport: { width: 390, height: 844 } });
  const page = await ctx.newPage();
  await page.goto(origin + url, { waitUntil: url.includes("chat") ? "networkidle" : "domcontentloaded" });
  const boxes = await page.evaluate(() =>
    [...document.querySelectorAll("body *")]
      .filter((e) => e.getClientRects().length && e.scrollWidth > e.clientWidth + 1 && /auto|scroll/.test(getComputedStyle(e).overflowX))
      .map((e) => ({ tag: `${e.tagName.toLowerCase()}.${e.className}`.slice(0, 40), tab: e.getAttribute("tabindex"), inner: !!e.querySelector("a, button, input, select, textarea, [tabindex]") })),
  );
  const bad = boxes.filter((b) => b.tab !== "0" && !b.inner);
  check(`${url} phone: ${boxes.length} sideways-scrolling box(es) focusable`, bad.length === 0, JSON.stringify(bad));
  await ctx.close();
}

await browser.close();
server.close();
console.log(`\n${passed} passed, ${failed} failed`);
process.exit(failed ? 1 : 0);
