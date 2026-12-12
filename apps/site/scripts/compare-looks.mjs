// Side-by-side captures, 0.3.0 (left) and this tree (right), of every site
// page and every desktop screen (screen-* states of the dev catalog), in both
// themes and both languages, plus a contact sheet. Output:
// design/v0.3.2/compare/{site,desktop}/*.jpg, index.html, contact-sheet.png.
//
// Needs a v0.3.0 checkout with `npm ci` done in apps/site and apps/desktop and
// its site built (`git worktree add ../lockpick-v030 v0.3.0`), and this tree's
// site built. Run from apps/site: node scripts/compare-looks.mjs [path-to-v0.3.0]
// Local only: two static servers and two Vite dev servers on 127.0.0.1.
// `--sheets` only rebuilds the contact sheets from the images already there.
import fs from "node:fs";
import http from "node:http";
import path from "node:path";
import { spawn } from "node:child_process";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const repo = path.resolve(here, "../../..");
const args = process.argv.slice(2);
const old = path.resolve(args.find((a) => !a.startsWith("--")) ?? path.join(repo, "../lockpick-v030"));
const out = path.join(repo, "design/v0.3.2/compare");
const { chromium } = await import("playwright-core");

// One sheet per group (site/, desktop/) and an index.html that links both.
const groups = { site: "Site: every page, en and pt, dark and light", desktop: "Desktop: every screen of the dev catalog, pt and en, dark and light" };
async function writeSheets(browser, rows) {
  const css = `body{margin:0;padding:24px;background:#1b1b1a;color:#eeede8;font:13px/1.4 ui-monospace,Consolas,monospace}h1{font-size:20px;margin:0 0 4px}p{color:#acaba4;margin:0 0 16px}a{color:inherit}
.g{display:grid;grid-template-columns:repeat(6,1fr);gap:10px}.g a{text-decoration:none}img{display:block;width:100%;aspect-ratio:1.94;object-fit:cover;object-position:top;border:1px solid #3a3a36}span{display:block;padding-top:3px;color:#acaba4;font-size:11px}`;
  const links = [];
  for (const [g, about] of Object.entries(groups)) {
    const list = rows.filter((r) => r.group === g);
    const cell = (r) => `<a href="${path.basename(r.file)}"><img src="${path.basename(r.file)}" alt=""><span>${r.label}</span></a>`;
    const html = `<!doctype html><meta charset="utf-8"><title>Lockpick 0.3.0 x 0.3.2: ${g}</title><style>${css}</style>
<h1>Lockpick 0.3.0 (left) x 0.3.2 (right): ${g}</h1><p>${list.length} pairs. ${about}.</p><div class="g">${list.map(cell).join("")}</div>`;
    fs.writeFileSync(path.join(out, g, "index.html"), html);
    const sheet = await browser.newPage({ viewport: { width: 1800, height: 1000 } });
    await sheet.goto(`file://${path.join(out, g, "index.html").replace(/\\/g, "/")}`);
    await sheet.evaluate(async () => { for (const i of document.images) await i.decode().catch(() => {}); });
    await sheet.screenshot({ path: path.join(out, g, "contact-sheet.png"), fullPage: true });
    await sheet.close();
    links.push(`<li><a href="${g}/index.html">${g}</a> (${list.length} pairs, <a href="${g}/contact-sheet.png">contact sheet</a>)</li>`);
    console.log(`${g}: ${list.length} pairs, contact sheet: ${path.relative(repo, path.join(out, g, "contact-sheet.png"))}`);
  }
  fs.writeFileSync(path.join(out, "index.html"), `<!doctype html><meta charset="utf-8"><title>Lockpick 0.3.0 x 0.3.2</title><style>${css}</style>
<h1>Lockpick 0.3.0 (left) x 0.3.2 (right)</h1><p>${rows.length} pairs in all.</p><ul>${links.join("")}</ul>`);
}

if (args.includes("--sheets")) {
  const rows = Object.keys(groups).flatMap((g) => fs.readdirSync(path.join(out, g)).filter((f) => f.endsWith(".jpg")).sort()
    .map((f) => ({ group: g, file: `${g}/${f}`, label: f.replace(/\.jpg$/, "").replace(/-(en|pt)-(dark|light)$/, " $1 $2") })));
  const browser = await chromium.launch();
  await writeSheets(browser, rows);
  await browser.close();
  process.exit(0);
}

for (const d of [path.join(old, "apps/site/dist"), path.join(repo, "apps/site/dist"), path.join(old, "apps/desktop/node_modules")]) {
  if (!fs.existsSync(d)) { console.error(`missing: ${d}`); process.exit(2); }
}
fs.rmSync(out, { recursive: true, force: true });
fs.mkdirSync(path.join(out, "site"), { recursive: true });
fs.mkdirSync(path.join(out, "desktop"), { recursive: true });

// ---- servers ----
const mime = { ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".css": "text/css", ".woff2": "font/woff2", ".svg": "image/svg+xml", ".png": "image/png", ".webp": "image/webp", ".json": "application/json" };
const serve = (dist) => new Promise((ok) => {
  const s = http.createServer((req, res) => {
    const u = new URL(req.url, "http://x");
    if (u.pathname.startsWith("/api/")) return res.writeHead(200, { "content-type": "application/json" }).end("{}");
    let f = path.join(dist, decodeURIComponent(u.pathname));
    // Inside dist only: a bare prefix test would also let ../dist-old through.
    const rel = path.relative(dist, f);
    if (rel.startsWith("..") || path.isAbsolute(rel)) return res.writeHead(403).end();
    if (fs.existsSync(f) && fs.statSync(f).isDirectory()) f = path.join(f, "index.html");
    else if (!fs.existsSync(f) && fs.existsSync(`${f}.html`)) f = `${f}.html`;
    if (!fs.existsSync(f)) return res.writeHead(404).end();
    res.writeHead(200, { "content-type": mime[path.extname(f)] ?? "application/octet-stream" }).end(fs.readFileSync(f));
  });
  s.listen(0, "127.0.0.1", () => ok(s));
});
const vite = (dir, port) => {
  // A fixed command line (port is a number), run by the shell so npm resolves on Windows.
  // Another Vite dev server of the same tree (the desktop tests' one) blocks this one.
  const p = spawn(`npm run dev -- --port ${Number(port)} --strictPort --host 127.0.0.1`, { cwd: dir, shell: true, stdio: "ignore" });
  return p;
};
const waitUrl = async (url) => {
  for (let i = 0; i < 240; i++) {
    try { const r = await fetch(url); if (r.ok) return; } catch {}
    await new Promise((r) => setTimeout(r, 500));
  }
  throw new Error(`no answer from ${url}`);
};

const oldSite = await serve(path.join(old, "apps/site/dist"));
const newSite = await serve(path.join(repo, "apps/site/dist"));
const siteOrigin = (s) => `http://127.0.0.1:${s.address().port}`;
const [oldPort, newPort] = [1431, 1432];
const viteOld = vite(path.join(old, "apps/desktop"), oldPort);
const viteNew = vite(path.join(repo, "apps/desktop"), newPort);

const browser = await chromium.launch();
const rows = [];

// Composes two shots side by side with a label row, as a JPEG.
async function pair(file, title, left, right, w, h) {
  const b64 = (buf) => (buf ? `data:image/png;base64,${buf.toString("base64")}` : "");
  const side = (img, tag) => `<figure><figcaption>${tag}</figcaption>${img ? `<img src="${b64(img)}">` : `<div class="none">not in this version</div>`}</figure>`;
  const page = await browser.newPage({ viewport: { width: w * 2 + 36, height: h + 60 }, deviceScaleFactor: 1 });
  await page.setContent(`<style>body{margin:0;background:#888;font:600 14px/1 system-ui;color:#111}h1{font:inherit;margin:0;padding:10px 12px;background:#fff}
    main{display:flex;gap:12px;padding:12px}figure{margin:0;width:${w}px}figcaption{padding:0 0 6px;color:#fff}
    img{display:block;width:${w}px;height:${h}px;object-fit:cover;object-position:top}.none{width:${w}px;height:${h}px;display:grid;place-items:center;background:#ddd;color:#555}</style>
    <h1>${title}</h1><main>${side(left, "0.3.0")}${side(right, "0.3.2")}</main>`);
  await page.evaluate(() => Promise.all([...document.images].map((i) => i.decode())));
  await page.screenshot({ path: path.join(out, file), type: "jpeg", quality: 78, fullPage: true });
  await page.close();
}

// ---- site ----
const sitePages = [
  ["home", "/", "/pt/"], ["rules", "/rules", "/pt/regras"], ["rule", "/rules/LP-AI-001", "/pt/regras/LP-AI-001"],
  ["chat", "/chat", "/pt/chat"], ["docs", "/docs/getting-started", "/pt/docs/getting-started"],
  ["download", "/download", "/pt/download"], ["changelog", "/changelog", "/pt/changelog"],
  ["security", "/security", "/pt/seguranca"], ["privacy", "/privacy", "/privacidade"],
  ["contact", "/contact", "/pt/contato"], ["waitlist", "/waitlist", "/pt/lista"], ["404", "/404", "/404"],
];
const has = (dist, p) => [p, `${p}.html`, path.join(p, "index.html")].some((f) => fs.existsSync(path.join(dist, f)));
async function siteShot(origin, dist, url, theme) {
  if (!has(dist, url)) return null;
  const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 }, colorScheme: theme, reducedMotion: "reduce" });
  // Both versions' keys: 0.3.0 used "theme" on the site, both use "starlight-theme" in the docs.
  await ctx.addInitScript((t) => { try { localStorage.setItem("theme", t); localStorage.setItem("starlight-theme", t); } catch {} }, theme);
  const page = await ctx.newPage();
  await page.goto(origin + url, { waitUntil: "networkidle" });
  await page.evaluate(() => document.fonts.ready);
  const buf = await page.screenshot();
  await ctx.close();
  return buf;
}
const oldDist = path.join(old, "apps/site/dist"), newDist = path.join(repo, "apps/site/dist");
for (const [name, en, pt] of sitePages) {
  for (const [lang, url] of [["en", en], ["pt", pt]]) {
    if (name === "404" && lang === "pt") continue; // one bilingual 404 page
    for (const theme of ["dark", "light"]) {
      const l = await siteShot(siteOrigin(oldSite), oldDist, url, theme);
      const r = await siteShot(siteOrigin(newSite), newDist, url, theme);
      if (!l && !r) { console.log(`skip  site ${url}: in neither version`); continue; }
      const file = `site/${name}-${lang}-${theme}.jpg`;
      await pair(file, `site ${url} · ${theme}`, l, r, 960, 600);
      rows.push({ group: "site", file, label: `${name} ${lang} ${theme}` });
      console.log(`ok    ${file}`);
    }
  }
}
oldSite.close(); newSite.close();

// ---- desktop ----
const ids = (f) => [...fs.readFileSync(f, "utf8").matchAll(/id: "(screen-[^"]+)"/g)].map((m) => m[1]);
const oldIds = ids(path.join(old, "apps/desktop/src/demo/catalog/states.ts"));
const newIds = ids(path.join(repo, "apps/desktop/src/demo/catalog/states.ts"));
const allIds = [...new Set([...oldIds, ...newIds])];
await waitUrl(`http://127.0.0.1:${oldPort}/?catalog`);
await waitUrl(`http://127.0.0.1:${newPort}/?catalog`);
async function appShot(port, list, id, theme, lang) {
  if (!list.includes(id)) return null;
  const ctx = await browser.newContext({ viewport: { width: 1280, height: 820 }, colorScheme: theme, reducedMotion: "reduce", locale: "pt-BR", timezoneId: "America/Sao_Paulo" });
  const page = await ctx.newPage();
  await page.goto(`http://127.0.0.1:${port}/?state=${id}&theme=${theme}&lang=${lang}`);
  await page.locator("[data-catalog-ready]").waitFor({ timeout: 60_000 });
  const buf = await page.screenshot();
  await ctx.close();
  return buf;
}
for (const id of allIds) {
  for (const lang of ["pt", "en"]) {
    for (const theme of ["dark", "light"]) {
      const l = await appShot(oldPort, oldIds, id, theme, lang);
      const r = await appShot(newPort, newIds, id, theme, lang);
      const file = `desktop/${id.replace(/^screen-/, "")}-${lang}-${theme}.jpg`;
      await pair(file, `desktop ${id} · ${lang} · ${theme}`, l, r, 800, 512);
      rows.push({ group: "desktop", file, label: `${id.replace(/^screen-/, "")} ${lang} ${theme}` });
      console.log(`ok    ${file}`);
    }
  }
}
for (const p of [viteOld, viteNew]) { try { process.platform === "win32" ? spawn("taskkill", ["/pid", String(p.pid), "/T", "/F"]) : p.kill(); } catch {} }

// ---- contact sheets ----
await writeSheets(browser, rows);
await browser.close();
process.exit(0);
