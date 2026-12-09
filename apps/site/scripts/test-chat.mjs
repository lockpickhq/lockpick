// "Ask Lockpick" (/chat), after `npm run build`:
//   node scripts/test-chat.mjs
// 1. The chat's logic (src/scripts/chat-core.ts) on the rules the page embeds:
//    reports, rule ids, questions, the share link and hostile input.
// 2. The built pages: the data is embedded, and the chat's code holds no way
//    to send anything (fetch, XMLHttpRequest, sendBeacon, WebSocket...).
// 3. In a real browser (a local Chromium via playwright-core), every request
//    the page makes is recorded while the examples, a pasted report with a
//    secret-looking line and a share link are used: none may happen after
//    the page has loaded, and none may leave the origin. Without a Chromium
//    this part is skipped, unless LOCKPICK_REQUIRE_BROWSER=1 (then it fails).
import fs from "node:fs";
import http from "node:http";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { answer, decode, encode, fromShared, readReport, search, toShared } from "../src/scripts/chat-core.ts";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const dist = path.join(root, "dist");
let failed = 0;
let passed = 0;
const check = (name, ok, detail) => {
  if (ok) passed++;
  else {
    failed++;
    console.error(`FAIL ${name}${detail ? `\n  ${String(detail).slice(0, 400)}` : ""}`);
  }
};

const page = (p) => fs.readFileSync(path.join(dist, p), "utf8");
const data = (html) => JSON.parse(/<script type="application\/json" id="chat-data">([\s\S]*?)<\/script>/.exec(html)[1]);

// ---- 1. logic --------------------------------------------------------------
const en = data(page("chat.html"));
const pt = data(page("pt/chat.html"));
check("every rule is embedded (en)", en.rules.length >= 30 && en.rules.every((r) => r.title && r.fix && r.attack), en.rules.length);
check("every rule is embedded (pt)", pt.rules.length === en.rules.length && pt.ui.ask === "Explicar");
check("the embedded JSON cannot close its script element", !/<\/script/i.test(JSON.stringify(en).replace(/\\u003c/g, "")) && !page("chat.html").includes("</script></script>"));

const ex = answer(en.rules, en.example);
check("the example report is read", ex.kind === "report" && ex.report.total > 0 && ex.report.groups.every((g) => en.rules.some((r) => r.id === g.rule)), JSON.stringify(ex).slice(0, 300));

const one = answer(en.rules, "what does lp-supa-001 mean?");
check("a rule id, any case", one.kind === "rules" && one.ids[0] === "LP-SUPA-001", JSON.stringify(one));
const s1 = search(en.rules, "service role key in the browser");
check("a question finds a related rule", s1.length > 0, JSON.stringify(s1));
const s2 = search(pt.rules, "rota de IA sem limite");
check("a question in Portuguese finds a rule", s2.length > 0 && s2.some((id) => id.startsWith("LP-AI")), JSON.stringify(s2));
check("nonsense finds nothing", answer(en.rules, "zzqx wvvk").kind === "error");
check("broken JSON is said", answer(en.rules, '{"schema": ').kind === "error" && answer(en.rules, '{"schema": ').message === "badJson");
check("other JSON is not a report", answer(en.rules, '{"a":1}').message === "notReport");

const report = {
  schema: "lockpick.report.v1",
  score: { overall: 100, grade: "A+" },
  hidden: [{ kind: "exception", count: 1, worst: "critical", critical: 1 }],
  findings: [
    { rule_id: "LP-SUPA-001", severity: "critical", title: "x", file: "supabase/migrations/1.sql", line: 3, snippet: [{ line: 3, text: "SECRET_SNIPPET_TEXT" }], evidence: "sk_live_SECRET_EVIDENCE" },
    { rule_id: "LP-SUPA-001", severity: "high", file: "supabase/migrations/2.sql", line: 9 },
    { rule_id: "LP-NOPE-999", severity: "low", file: "a.ts", line: 1 },
    { rule_id: "<img src=x onerror=alert(1)>", severity: "<b>", file: "<script>", line: -4 },
  ],
};
const r = answer(en.rules, JSON.stringify(report));
check("a report is grouped worst first", r.kind === "report" && r.report.groups[0].rule === "LP-SUPA-001" && r.report.groups[0].hits.length === 2, JSON.stringify(r).slice(0, 300));
check("a critical hidden by an exception is kept", r.report.hiddenCritical === 1);
check("an odd severity becomes info, a negative line is dropped", r.report.groups.every((g) => ["critical", "high", "medium", "low", "info"].includes(g.sev)) && r.report.groups.flatMap((g) => g.hits).every((h) => h.line === undefined || h.line > 0));

const shared = toShared(r, false);
const sharedText = JSON.stringify(shared);
check("a share link holds no path by default", !sharedText.includes("supabase/") && !sharedText.includes(".sql"), sharedText);
check("a share link never holds a snippet or evidence", !sharedText.includes("SECRET"), sharedText);
check("a share link drops ids that are not rule ids", !sharedText.includes("<img"), sharedText);
const withPaths = JSON.stringify(toShared(r, true));
check("paths only when asked", withPaths.includes("supabase/migrations/1.sql") && !withPaths.includes("SECRET"), withPaths);
const token = await encode(shared);
check("the link is URL-safe", /^[A-Za-z0-9_-]+$/.test(token), token);
const back = await decode(token);
check("the link round-trips", back?.kind === "report" && back.report.grade === "A+" && back.report.hiddenCritical === 1 && back.report.total === 3, JSON.stringify(back));
check("a rule link round-trips", (await decode(await encode(toShared(one, false))))?.ids?.[0] === "LP-SUPA-001");
check("a damaged link is refused", (await decode("not-a-link")) === null && (await decode("%%%")) === null && (await decode("")) === null);
check("a link with markup is cleaned", fromShared({ v: 1, ids: ["<script>", "LP-SUPA-001"] })?.ids.join() === "LP-SUPA-001");
check("a link with a bad grade has none", fromShared({ v: 1, g: "<b>", f: [["LP-SUPA-001", "critical"]] })?.report.grade === null);
check("readReport ignores what is not a report", readReport(null) === null && readReport([]) === null && readReport({ schema: "x", findings: [] }) === null);

// ---- 2. the built pages -------------------------------------------------------
for (const p of ["chat.html", "pt/chat.html"]) {
  const html = page(p);
  const srcs = [...html.matchAll(/<script\b[^>]*\bsrc="([^"]+)"/g)].map((m) => m[1]);
  const code = srcs.map((s) => fs.readFileSync(path.join(dist, s), "utf8")).join("\n");
  for (const api of ["fetch(", "XMLHttpRequest", "sendBeacon", "WebSocket", "EventSource", "import(", "localStorage.setItem(\"chat", "postMessage(", ".src=", "new Image"]) {
    check(`/${p}: the page's scripts do not use ${api}`, !code.includes(api), srcs.join(", "));
  }
  check(`/${p}: the chat answers from embedded data`, html.includes('id="chat-data"') && html.includes("LP-SUPA-001"));
  check(`/${p}: says nothing is sent`, /never sent|nunca é enviado/.test(html));
}

// ---- 3. a real browser ------------------------------------------------------
let chromium;
try {
  ({ chromium } = await import("playwright-core"));
} catch {}
const mime = { ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".css": "text/css", ".woff2": "font/woff2", ".svg": "image/svg+xml", ".png": "image/png", ".json": "application/json", ".webmanifest": "application/manifest+json" };
const server = http.createServer((req, res) => {
  const u = new URL(req.url, "http://x");
  let f = path.join(dist, decodeURIComponent(u.pathname));
  if (!f.startsWith(dist)) return res.writeHead(403).end();
  if (fs.existsSync(f) && fs.statSync(f).isDirectory()) f = path.join(f, "index.html");
  else if (!fs.existsSync(f) && fs.existsSync(`${f}.html`)) f = `${f}.html`;
  if (!fs.existsSync(f)) return res.writeHead(404).end();
  res.writeHead(200, { "content-type": mime[path.extname(f)] ?? "application/octet-stream" }).end(fs.readFileSync(f));
});
let browser;
try {
  browser = chromium && (await chromium.launch().catch(() => null));
} catch {}
if (!browser) {
  const msg = "browser check skipped: no Chromium for playwright-core (npx playwright-core install chromium)";
  if (process.env.LOCKPICK_REQUIRE_BROWSER) check(msg, false);
  else console.log(msg);
} else {
  await new Promise((ok) => server.listen(0, "127.0.0.1", ok));
  const origin = `http://127.0.0.1:${server.address().port}`;
  for (const p of ["/chat", "/pt/chat"]) {
    const ctx = await browser.newContext({ permissions: ["clipboard-read", "clipboard-write"] });
    const tab = await ctx.newPage();
    const requests = [];
    let loaded = false;
    const errors = [];
    tab.on("pageerror", (e) => errors.push(e.message));
    tab.on("request", (q) => requests.push({ url: q.url(), method: q.method(), body: q.postData(), after: loaded }));
    await tab.goto(origin + p, { waitUntil: "networkidle" });
    loaded = true;
    // The examples, a typed question, a pasted report with a secret-looking line.
    for (const b of await tab.locator("[data-example]").all()) await b.click();
    const secret = { ...report, findings: [{ ...report.findings[0], snippet: [{ line: 1, text: "const key = 'sk_live_PASTED_CODE_MUST_STAY'" }] }] };
    await tab.fill("#chat-input", JSON.stringify(secret));
    await tab.click("#chat-form button[type=submit]");
    const last = tab.locator(".chat-turn").last();
    await last.locator(".chat-share button").click();
    await last.locator(".chat-link:not([hidden])").waitFor();
    const link = await last.locator(".chat-link").inputValue();
    await tab.fill("#chat-input", "webhook signature");
    await tab.keyboard.press("Control+Enter");
    await tab.selectOption("#play-rule", { index: 3 });
    await tab.click("#play-stage button");
    check(`${p}: the share link keeps its data after #`, link.startsWith(origin + p + "#s="), link);
    // The link pasted in the same tab: only the fragment changes.
    const before = await tab.locator(".chat-turn").count();
    await tab.evaluate((l) => { location.hash = new URL(l).hash; }, link);
    await tab.waitForFunction((n) => document.querySelectorAll(".chat-turn").length > n, before);
    await tab.waitForTimeout(500);
    check(`${p}: no script error`, errors.length === 0, errors.join("; "));
    const late = requests.filter((q) => q.after);
    check(`${p}: no request after the page loaded`, late.length === 0, late.map((q) => `${q.method} ${q.url}`).join(" "));

    // The link opened cold, in a new tab.
    const tab2 = await ctx.newPage();
    tab2.on("request", (q) => requests.push({ url: q.url(), method: q.method(), body: q.postData(), after: false }));
    tab2.on("pageerror", (e) => errors.push(e.message));
    await tab2.goto(link, { waitUntil: "networkidle" });
    await tab2.waitForSelector(".chat-turn");
    const shown = await tab2.locator("#chat-log").innerText();
    check(`${p}: a shared link opens the answer`, /A\+/.test(shown) && /LP-SUPA-001/.test(shown) && !/PASTED_CODE/.test(shown), shown.slice(0, 300));
    check(`${p}: a shared link shows one answer`, (await tab2.locator(".chat-turn").count()) === 1);
    check(`${p}: no script error in the shared link`, errors.length === 0, errors.join("; "));

    const outside = requests.filter((q) => !q.url.startsWith(origin) && !q.url.startsWith("data:"));
    check(`${p}: no request leaves the origin`, outside.length === 0, outside.map((q) => q.url).join(" "));
    const carried = requests.filter((q) => (q.body ?? "").includes("PASTED_CODE") || q.url.includes("PASTED_CODE") || q.url.includes("s=") || q.method !== "GET");
    check(`${p}: no request carries what was pasted or the shared data`, carried.length === 0, carried.map((q) => q.url).join(" "));
    await ctx.close();
  }
  await browser.close();
  server.close();
}

console.log(`${passed} passed, ${failed} failed`);
process.exit(failed ? 1 : 0);
