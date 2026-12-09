// "Ask Lockpick" (/chat), after `npm run build`:
//   node scripts/test-chat.mjs
// 1. The chat's logic (packages/chat-core/chat-core.ts) on the rules the page embeds:
//    reports, rule ids, questions, the share link and hostile input.
// 2. The built pages: the data is embedded, and the chat's code holds no way
//    to send anything (fetch, XMLHttpRequest, sendBeacon, WebSocket...).
// 3. In a real browser (a local Chromium via playwright-core), served with the
//    headers of dist/_headers (the production CSP), every request and its
//    Referer is recorded while the examples, a pasted report with a
//    secret-looking line, a hostile report, a share link and a forged link
//    are used: none may happen after the page has loaded, leave the origin or
//    carry the paste or the link's data; no markup may run (img/onerror,
//    <script>, dialogs) and the CSP must see no violation. Also: a shared
//    grade is marked not verified, the focus and the live region, and
//    prefers-reduced-motion. Without a Chromium this part is skipped, unless
//    LOCKPICK_REQUIRE_BROWSER=1 (then it fails).
import fs from "node:fs";
import http from "node:http";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { answer, decode, encode, fromShared, MAX_TEXT, MAX_TERMS, readReport, search, toShared } from "../../../packages/chat-core/chat-core.ts";
import { parseHeaders } from "./security-headers.mjs";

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
// QA (block 4): a critical hidden by `[paths] ignore` (or a kind this page
// does not know) counts like one hidden by an exception, as in the CLI.
const ignored = readReport({ ...report, hidden: [{ kind: "ignore", path: "supabase/**", count: 1, worst: "critical", critical: 1 }] });
check("a critical hidden by [paths] ignore is counted", ignored?.hiddenCritical === 1 && ignored.hiddenByConfig === true, JSON.stringify(ignored));
const mixed = readReport({ ...report, hidden: [{ kind: "exception", critical: 1 }, { kind: "ignore", critical: 2 }, { kind: "future", critical: 1 }, { kind: "ignore", critical: 0 }] });
check("every kind of hidden critical adds up", mixed?.hiddenCritical === 4 && mixed.hiddenByConfig, JSON.stringify(mixed));
check("only exceptions keep the exception wording", r.report.hiddenByConfig === false);
const ignoredBack = await decode(await encode(toShared({ kind: "report", report: ignored }, false)));
check("a link keeps where the hidden critical came from", ignoredBack?.report.hiddenCritical === 1 && ignoredBack.report.hiddenByConfig === true, JSON.stringify(ignoredBack));
check("a report from a link is marked shared, a pasted one is not", back.report.shared === true && !r.report.shared && !ignored.shared);
// QA (block 4): 5 MB of words froze the tab for 13 s.
const slow = (f) => { const t = performance.now(); const out = f(); return [performance.now() - t, out]; };
const [msWords, big] = slow(() => answer(en.rules, "ab ".repeat(1_700_000)));
check(`5 MB of words is answered fast (${Math.round(msWords)} ms)`, msWords < 300 && Boolean(big.kind), msWords);
const many = Array.from({ length: 200_000 }, (_, i) => `w${i.toString(36)}`).join(" ");
const [msMany] = slow(() => answer(en.rules, many));
check(`200,000 different words are answered fast (${Math.round(msMany)} ms)`, msMany < 300, msMany);
const [msSearch, hits] = slow(() => search(en.rules, `${"webhook ".repeat(10)}${many}`));
check(`search reads at most ${MAX_TERMS} terms of ${MAX_TEXT} characters (${Math.round(msSearch)} ms)`, msSearch < 300 && hits.length > 0, JSON.stringify(hits));
check("a question past the limit is still answered from its start", answer(en.rules, `LP-SUPA-001 ${"x ".repeat(5000)}`).ids?.[0] === "LP-SUPA-001");
check("readReport ignores what is not a report", readReport(null) === null && readReport([]) === null && readReport({ schema: "x", findings: [] }) === null);

// ---- 2. the built pages -------------------------------------------------------
for (const p of ["chat.html", "pt/chat.html"]) {
  const html = page(p);
  const srcs = [...html.matchAll(/<script\b[^>]*\bsrc="([^"]+)"/g)].map((m) => m[1]);
  // Inline scripts too (not the JSON data block, which never runs).
  const inline = [...html.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script>/g)]
    .filter((m) => !/\bsrc=/.test(m[1]) && !/type="application\/(ld\+)?json"/.test(m[1]))
    .map((m) => m[2]);
  check(`/${p}: inline scripts are read too`, inline.length > 0, inline.length);
  const code = [...srcs.map((s) => fs.readFileSync(path.join(dist, s), "utf8")), ...inline].join("\n");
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
// The server sends what production sends: dist/_headers (the CSP with its
// hashes, Referrer-Policy...), matched like Cloudflare does, so the CSP is
// exercised and a page that breaks under it fails here.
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
const mime = { ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".css": "text/css", ".woff2": "font/woff2", ".svg": "image/svg+xml", ".png": "image/png", ".json": "application/json", ".webmanifest": "application/manifest+json" };
const server = http.createServer((req, res) => {
  const u = new URL(req.url, "http://x");
  let f = path.join(dist, decodeURIComponent(u.pathname));
  if (!f.startsWith(dist)) return res.writeHead(403).end();
  if (fs.existsSync(f) && fs.statSync(f).isDirectory()) f = path.join(f, "index.html");
  else if (!fs.existsSync(f) && fs.existsSync(`${f}.html`)) f = `${f}.html`;
  if (!fs.existsSync(f)) return res.writeHead(404).end();
  res.writeHead(200, { "content-type": mime[path.extname(f)] ?? "application/octet-stream", ...headersFor(u.pathname) }).end(fs.readFileSync(f));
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
  // Hostile text in every field the chat shows: none of it may become markup.
  const XSS = '<img src=x onerror="window.__xss=1">';
  const hostile = {
    schema: "lockpick.report.v1",
    score: { overall: 12, grade: "F" },
    findings: [
      { rule_id: `<script>window.__xss=1</script>`, severity: "critical", title: XSS, file: `<script>window.__xss=1</script>.ts`, line: 2,
        path: [{ title: `<svg onload="window.__xss=1">`, file: XSS, line: 1 }] },
      { rule_id: "LP-SUPA-001", severity: "critical", title: XSS, file: `a"><img src=x onerror=alert(1)>.sql`, line: 1 },
    ],
  };
  // A forged link: whoever sends it picks the grade and can put markup in a path.
  const forged = await encode({ v: 1, g: "A+", o: 100, f: [["LP-SUPA-001", "critical", XSS, 1]] });

  // Each tab records: requests (and their Referer), script errors, CSP
  // violations, dialogs, and every scrollIntoView option.
  const watch = async (ctx, requests, errors) => {
    const tab = await ctx.newPage();
    const st = { loaded: false };
    tab.on("pageerror", (e) => errors.push(e.message));
    tab.on("dialog", (d) => {
      errors.push(`dialog: ${d.message()}`);
      d.dismiss().catch(() => {});
    });
    tab.on("request", (q) => requests.push({ url: q.url(), method: q.method(), body: q.postData(), referer: q.headers().referer ?? "", after: st.loaded, nav: q.isNavigationRequest() }));
    await tab.addInitScript(() => {
      window.__csp = [];
      window.__scroll = [];
      document.addEventListener("securitypolicyviolation", (e) => window.__csp.push(`${e.violatedDirective} ${e.blockedURI}`));
      const orig = Element.prototype.scrollIntoView;
      Element.prototype.scrollIntoView = function (o) {
        window.__scroll.push(typeof o === "object" ? o.behavior : String(o));
        return orig.call(this, o);
      };
    });
    return { tab, st };
  };
  const pageState = (tab) => tab.evaluate(() => ({
    xss: window.__xss ?? null,
    csp: window.__csp,
    scroll: window.__scroll,
    markup: document.querySelectorAll("#chat-log img, #chat-log script, #chat-log svg, #chat-log iframe, #chat-log [onerror], #chat-log [onload]").length,
  }));

  for (const p of ["/chat", "/pt/chat"]) {
    const ctx = await browser.newContext({ permissions: ["clipboard-read", "clipboard-write"] });
    const requests = [];
    const errors = [];
    const { tab, st } = await watch(ctx, requests, errors);
    const resp = await tab.goto(origin + p, { waitUntil: "networkidle" });
    st.loaded = true;
    const csp = resp.headers()["content-security-policy"] ?? "";
    check(`${p}: served with the production CSP`, csp.includes("connect-src 'self'") && csp.includes("default-src 'self'") && !csp.includes("unsafe-inline"), csp.slice(0, 200));
    check(`${p}: served with the production Referrer-Policy`, resp.headers()["referrer-policy"] === "strict-origin-when-cross-origin");

    // Accessibility: a short live line, not the whole log.
    check(`${p}: the log itself is not a live region`, (await tab.getAttribute("#chat-log", "aria-live")) === null);
    check(`${p}: a status line is the live region`, (await tab.getAttribute("#chat-status", "aria-live")) === "polite");

    // The examples, a typed question, a pasted report with a secret-looking line.
    for (const b of await tab.locator("[data-example]").all()) await b.click();
    const secret = { ...report, findings: [{ ...report.findings[0], snippet: [{ line: 1, text: "const key = 'sk_live_PASTED_CODE_MUST_STAY'" }] }] };
    await tab.fill("#chat-input", JSON.stringify(secret));
    await tab.click("#chat-form button[type=submit]");
    const focused = await tab.evaluate(() => document.activeElement === [...document.querySelectorAll(".chat-a")].at(-1));
    check(`${p}: after Explain the focus is on the answer`, focused);
    const said = await tab.locator("#chat-status").innerText();
    check(`${p}: the status line is a short summary of the answer`, said.length > 0 && said.length < 300 && /A\+/.test(said) && !/PASTED_CODE/.test(said), said);
    const last = tab.locator(".chat-turn").last();
    await last.locator(".chat-share button").click();
    await last.locator(".chat-link:not([hidden])").waitFor();
    const link = await last.locator(".chat-link").inputValue();
    const btnText = (await last.locator(".chat-share button").innerText()).trim();
    const fieldLabel = await last.locator(".chat-link").getAttribute("aria-label");
    check(`${p}: the link field and its button have different names`, fieldLabel && fieldLabel !== btnText, `${fieldLabel} / ${btnText}`);
    await tab.fill("#chat-input", "webhook signature");
    await tab.keyboard.press("Control+Enter");
    await tab.selectOption("#play-rule", { index: 3 });
    await tab.click("#play-stage button");
    check(`${p}: the playground's Explain moves the focus to the answer`, await tab.evaluate(() => document.activeElement === [...document.querySelectorAll(".chat-a")].at(-1)));
    check(`${p}: the share link keeps its data after #`, link.startsWith(origin + p + "#s="), link);
    const token = link.split("#s=")[1];

    // Hostile report: shown as text, never as markup.
    await tab.fill("#chat-input", JSON.stringify(hostile));
    await tab.click("#chat-form button[type=submit]");
    const hostileText = await tab.locator(".chat-turn").last().innerText();
    let s = await pageState(tab);
    check(`${p}: markup in rule_id, title, file and path stays text`, s.xss === null && s.markup === 0 && hostileText.includes("<script>window.__xss=1</script>") && hostileText.includes("onerror"), JSON.stringify(s));

    // The link pasted in the same tab: only the fragment changes.
    const before = await tab.locator(".chat-turn").count();
    await tab.evaluate((l) => { location.hash = new URL(l).hash; }, link);
    await tab.waitForFunction((n) => document.querySelectorAll(".chat-turn").length > n, before);
    await tab.waitForTimeout(500);
    s = await pageState(tab);
    check(`${p}: no CSP violation`, s.csp.length === 0, s.csp.join("; "));
    check(`${p}: answers scroll smoothly by default`, s.scroll.length > 0 && s.scroll.every((b) => b === "smooth"), s.scroll.join());
    check(`${p}: no script error or dialog`, errors.length === 0, errors.join("; "));
    const late = requests.filter((q) => q.after);
    check(`${p}: no request after the page loaded`, late.length === 0, late.map((q) => `${q.method} ${q.url}`).join(" "));

    // The real link opened cold, in a new tab: shown as a claim, not a scan.
    const { tab: tab2 } = await watch(ctx, requests, errors);
    await tab2.goto(link, { waitUntil: "networkidle" });
    await tab2.waitForSelector(".chat-turn");
    const shown = await tab2.locator("#chat-log").innerText();
    check(`${p}: a shared link opens the answer`, /A\+/.test(shown) && /LP-SUPA-001/.test(shown) && !/PASTED_CODE/.test(shown), shown.slice(0, 300));
    check(`${p}: a shared link shows one answer`, (await tab2.locator(".chat-turn").count()) === 1);
    check(`${p}: a shared link is marked not verified`, (await tab2.locator(".chat-a.is-unverified .chat-unverified").count()) === 1 && /not verified|não verificado/i.test(shown), shown.slice(0, 300));
    check(`${p}: a shared grade is labeled as the link's`, /Grade in the link|Nota informada no link/.test(shown), shown.slice(0, 200));
    check(`${p}: a page opened from the link has no referrer with the data`, !(await tab2.evaluate(() => document.referrer)).includes("#"));
    // Leaving the shared page: the next page's referrer never holds the data.
    await tab2.locator(".chat-card header a").first().click();
    await tab2.waitForLoadState("networkidle");
    const ref = await tab2.evaluate(() => document.referrer);
    check(`${p}: the next page's document.referrer has no fragment`, ref.length > 0 && !ref.includes("#") && !ref.includes(token.slice(0, 16)), ref);
    check(`${p}: the next page's CSP saw no violation`, (await pageState(tab2)).csp.length === 0);

    // A forged link: the sender's A+ is labeled, the markup in its path is text.
    const { tab: tab3 } = await watch(ctx, requests, errors);
    await tab3.goto(`${origin}${p}#s=${forged}`, { waitUntil: "networkidle" });
    await tab3.waitForSelector(".chat-turn");
    const fake = await tab3.locator("#chat-log").innerText();
    s = await pageState(tab3);
    check(`${p}: a forged A+ link is marked not verified`, (await tab3.locator(".is-unverified .chat-unverified").count()) === 1 && /A\+/.test(fake), fake.slice(0, 200));
    check(`${p}: markup in a forged link stays text`, s.xss === null && s.markup === 0 && fake.includes("onerror"), JSON.stringify(s));
    check(`${p}: no script error, dialog or CSP violation in the links`, errors.length === 0 && s.csp.length === 0, errors.concat(s.csp).join("; "));

    const outside = requests.filter((q) => !q.url.startsWith(origin) && !q.url.startsWith("data:"));
    check(`${p}: no request leaves the origin`, outside.length === 0, outside.map((q) => q.url).join(" "));
    // URLs and Referer headers: the browser keeps the fragment out of both;
    // these checks fail if a request ever carries the link's data or the paste.
    const carried = requests.filter((q) => [q.url, q.referer, q.body ?? ""].some((v) => v.includes("PASTED_CODE") || v.includes("#") || v.includes(token.slice(0, 16)) || v.includes(forged.slice(0, 16))) || q.method !== "GET");
    check(`${p}: no request URL, Referer or body carries the paste or the link's data`, carried.length === 0, carried.map((q) => `${q.url} ref=${q.referer}`).join(" "));
    check(`${p}: the Referer of the pages' own requests is checked`, requests.some((q) => q.referer.startsWith(origin)));
    await ctx.close();
  }

  // prefers-reduced-motion: answers jump, they do not glide.
  const calm = await browser.newContext({ reducedMotion: "reduce" });
  const { tab } = await watch(calm, [], []);
  await tab.goto(`${origin}/chat`, { waitUntil: "networkidle" });
  await tab.fill("#chat-input", "LP-SUPA-001");
  await tab.click("#chat-form button[type=submit]");
  const calmScroll = (await pageState(tab)).scroll;
  check("/chat: reduced motion turns off the smooth scroll", calmScroll.length > 0 && calmScroll.every((b) => b === "auto"), calmScroll.join());
  await calm.close();

  await browser.close();
  server.close();
}

console.log(`${passed} passed, ${failed} failed`);
process.exit(failed ? 1 : 0);
