// End-to-end tests of the Worker API against `wrangler dev` (local D1, local assets).
// Run after `npm run build` (npm test does both):
//
//   node scripts/test-worker.mjs
//
// Starts five local Workers with different settings (normal, on an empty database
// with no migrations applied; low rate limit; a site key without its secret;
// Turnstile secret that always fails; Turnstile secret that always passes) and
// checks the forms, validation, anti-spam, the admin export and the static site.
// The two Turnstile cases call Cloudflare's siteverify with its documented test
// keys, so they need network; OFFLINE=1 skips them.
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { checkSecurityHeaders } from "./security-headers.mjs";

const root = path.join(path.dirname(fileURLToPath(import.meta.url)), "..");
const wrangler = path.join(root, "node_modules", "wrangler", "bin", "wrangler.js");
const ADMIN = "test-admin-token-0123456789abcdef0123456789";
const offline = process.env.OFFLINE === "1";
// https://developers.cloudflare.com/turnstile/troubleshooting/testing/
const TS_PASS = "1x0000000000000000000000000000000AA";
const TS_FAIL = "2x0000000000000000000000000000000AA";

if (!fs.existsSync(path.join(root, "dist", "index.html"))) {
  console.error("dist/ is missing: run npm run build first");
  process.exit(2);
}

let failed = 0;
let passed = 0;
const check = (name, ok, detail = "") => {
  if (ok) { passed++; console.log(`  ok    ${name}`); }
  else { failed++; console.log(`  FAIL  ${name}${detail ? `\n        ${String(detail).slice(0, 400)}` : ""}`); }
};

const children = [];
// migrate=false starts from an empty database: the Worker must create its tables itself.
async function start(name, port, vars, migrate = true) {
  const persist = fs.mkdtempSync(path.join(os.tmpdir(), `lockpick-${name}-`));
  const mig = !migrate ? { status: 0 } : spawnSync(process.execPath, [wrangler, "d1", "migrations", "apply", "lockpick", "--local", "--persist-to", persist], { cwd: root, encoding: "utf8", env: { ...process.env, CI: "1" } });
  if (mig.status !== 0) throw new Error(`migrations failed:\n${mig.stdout}\n${mig.stderr}`);
  const args = [wrangler, "dev", "--port", String(port), "--ip", "127.0.0.1", "--persist-to", persist, "--show-interactive-dev-session=false"];
  for (const [k, v] of Object.entries(vars)) args.push("--var", `${k}:${v}`);
  const child = spawn(process.execPath, args, { cwd: root, env: { ...process.env, CI: "1" }, stdio: ["ignore", "pipe", "pipe"] });
  let log = "";
  child.stdout.on("data", (d) => (log += d));
  child.stderr.on("data", (d) => (log += d));
  children.push(child);
  const base = `http://127.0.0.1:${port}`;
  for (let i = 0; i < 120; i++) {
    try { if ((await fetch(`${base}/api/config`)).ok) return { base, log: () => log }; } catch {}
    if (child.exitCode !== null) break;
    await new Promise((r) => setTimeout(r, 500));
  }
  throw new Error(`wrangler dev (${name}) did not start:\n${log}`);
}

const post = (base, route, body, headers = {}) =>
  fetch(`${base}${route}`, {
    method: "POST",
    headers: { "Content-Type": "application/json", Origin: base, ...headers },
    body: typeof body === "string" ? body : JSON.stringify(body),
  }).then(async (r) => ({ status: r.status, headers: r.headers, body: await r.json().catch(() => null) }));

const csv = (base, headers = {}, q = "") =>
  fetch(`${base}/api/admin/waitlist.csv${q}`, { headers }).then(async (r) => ({ status: r.status, headers: r.headers, text: await r.text() }));

const waitlist = (extra = {}) => ({ email: "ana@example.com", plan: "pro", consent: true, lang: "pt", ...extra });
const contact = (extra = {}) => ({ name: "Ana Souza", email: "ana@empresa.com.br", company: "Empresa", size: "51-200", message: "Queremos rodar na nossa infra.", consent: true, lang: "pt", ...extra });

try {
  const [main, limited, noSecret, tsFail, tsPass] = await Promise.all([
    start("main", 8811, { ADMIN_TOKEN: ADMIN, RATE_LIMIT_PER_HOUR: "1000", TURNSTILE_SITE_KEY: "" }, false),
    start("limited", 8812, { ADMIN_TOKEN: ADMIN, RATE_LIMIT_PER_HOUR: "3", TURNSTILE_SITE_KEY: "" }),
    // Production shape with the secret missing (rotation, new account): must fail closed.
    start("no-secret", 8815, { ADMIN_TOKEN: ADMIN, TURNSTILE_SITE_KEY: "1x00000000000000000000AA" }),
    offline ? null : start("ts-fail", 8813, { TURNSTILE_SECRET: TS_FAIL, TURNSTILE_SITE_KEY: "2x00000000000000000000AB" }),
    offline ? null : start("ts-pass", 8814, { TURNSTILE_SECRET: TS_PASS, TURNSTILE_SITE_KEY: "1x00000000000000000000AA", ADMIN_TOKEN: ADMIN }),
  ]);
  const b = main.base;

  console.log("static site through the Worker");
  for (const [p, want] of [["/", 200], ["/pt/", 200], ["/download", 200], ["/pt/download", 200], ["/waitlist", 200], ["/pt/lista", 200], ["/contact", 200], ["/pt/contato", 200], ["/privacy", 200], ["/privacidade", 200], ["/terms", 200], ["/termos", 200], ["/refunds", 200], ["/reembolso", 200], ["/no-such-page", 404]]) {
    const r = await fetch(`${b}${p}`, { redirect: "manual" });
    check(`GET ${p} -> ${want}`, r.status === want, r.status);
  }
  const home = await fetch(`${b}/`);
  const csp = home.headers.get("content-security-policy") ?? "";
  check("_headers applied (CSP with script hashes and Turnstile)", /script-src 'self' 'sha256-/.test(csp) && csp.includes("frame-src https://challenges.cloudflare.com"), csp);
  // The headers a browser actually gets, on a few kinds of page.
  for (const p of ["/", "/pt/download", "/privacidade", "/no-such-page"]) {
    const r = await fetch(`${b}${p}`);
    checkSecurityHeaders((h) => r.headers.get(h), check, `served ${p}`);
    check(`served ${p}: no 'wasm-unsafe-eval' outside the docs`, !(r.headers.get("content-security-policy") ?? "").includes("wasm-unsafe-eval"));
  }
  // The docs get exactly one policy, the site's plus 'wasm-unsafe-eval' (Pagefind).
  for (const p of ["/docs", "/docs/errors", "/pt/docs/install"]) {
    const r = await fetch(`${b}${p}`);
    const csp = r.headers.get("content-security-policy") ?? "";
    check(`served ${p}: 200`, r.status === 200, r.status);
    check(`served ${p}: one CSP, with 'wasm-unsafe-eval'`, csp.includes("'wasm-unsafe-eval'") && !csp.includes(","), csp.slice(0, 200));
    checkSecurityHeaders((h) => r.headers.get(h), check, `served ${p}`, { wasm: true });
  }
  const dlr = await fetch(`${b}/dl/latest/download/lockpick-desktop-windows-x64-setup.exe`, { redirect: "manual" });
  check("_redirects applied (/dl/ -> lockpick-releases)", dlr.status === 302 && dlr.headers.get("location") === "https://github.com/lockpickhq/lockpick-releases/releases/latest/download/lockpick-desktop-windows-x64-setup.exe", `${dlr.status} ${dlr.headers.get("location")}`);
  const cfg = await fetch(`${b}/api/config`).then((r) => r.json());
  check("/api/config without a site key", cfg.turnstileSiteKey === null, JSON.stringify(cfg));

  console.log("waitlist");
  let r = await post(b, "/api/waitlist", waitlist());
  check("valid entry -> 200 ok (tables created by the Worker on an empty database)", r.status === 200 && r.body?.ok === true, JSON.stringify(r.body));
  check("API responses carry no-store and nosniff", r.headers.get("cache-control") === "no-store" && r.headers.get("x-content-type-options") === "nosniff");
  r = await post(b, "/api/waitlist", waitlist({ email: "ANA@example.com", name: "Ana", projects: "2-5" }));
  check("same email + plan again -> 200 (updates, no duplicate)", r.status === 200 && r.body?.ok === true, JSON.stringify(r.body));
  r = await post(b, "/api/waitlist", waitlist({ plan: "team", email: "bruno@example.com", company: "=HYPERLINK(\"http://x\")" }));
  check("team entry -> 200", r.status === 200, JSON.stringify(r.body));
  r = await post(b, "/api/waitlist", waitlist({ plan: "team", email: "carla@example.com", name: " =1+1" }));
  check("entry with a space before a formula -> 200", r.status === 200, JSON.stringify(r.body));
  r = await post(b, "/api/waitlist", { email: "not-an-email", plan: "gold", projects: "lots", lang: "pt" });
  check("bad email, plan, projects and no consent -> 422 with each field", r.status === 422 && r.body?.error === "invalid"
    && r.body.fields.email === "invalid" && r.body.fields.plan === "invalid" && r.body.fields.projects === "invalid" && r.body.fields.consent === "required", JSON.stringify(r.body));
  r = await post(b, "/api/waitlist", waitlist({ consent: "yes" }));
  check("consent must be literally true", r.status === 422 && r.body?.fields?.consent === "required", JSON.stringify(r.body));
  r = await post(b, "/api/waitlist", waitlist({ email: "" }));
  check("missing email -> required", r.status === 422 && r.body?.fields?.email === "required", JSON.stringify(r.body));
  r = await post(b, "/api/waitlist", waitlist({ name: "x".repeat(101) }));
  check("name over 100 chars -> too_long", r.status === 422 && r.body?.fields?.name === "too_long", JSON.stringify(r.body));
  r = await post(b, "/api/waitlist", waitlist({ email: "bot@example.com", website: "http://spam.example" }));
  check("honeypot filled -> looks like success", r.status === 200 && r.body?.ok === true, JSON.stringify(r.body));
  r = await post(b, "/api/waitlist", "{not json");
  check("malformed JSON -> 400", r.status === 400 && r.body?.error === "bad_json", JSON.stringify(r.body));
  r = await post(b, "/api/waitlist", "[1,2]");
  check("JSON that is not an object -> 400", r.status === 400, JSON.stringify(r.body));
  r = await post(b, "/api/waitlist", JSON.stringify(waitlist({ message: "x".repeat(9000) })));
  check("body over 8 KiB -> 413", r.status === 413, JSON.stringify(r.body));
  r = await fetch(`${b}/api/waitlist`, { method: "POST", headers: { "Content-Type": "application/x-www-form-urlencoded" }, body: "email=a%40b.co" }).then(async (x) => ({ status: x.status }));
  check("form-encoded post -> 415", r.status === 415);
  r = await post(b, "/api/waitlist", waitlist(), { Origin: "https://evil.example" });
  check("cross-origin post -> 403", r.status === 403 && r.body?.error === "origin", JSON.stringify(r.body));
  r = await fetch(`${b}/api/waitlist`).then((x) => ({ status: x.status }));
  check("GET /api/waitlist -> 405", r.status === 405);
  r = await fetch(`${b}/api/nope`).then((x) => ({ status: x.status }));
  check("unknown /api route -> 404", r.status === 404);

  console.log("contact");
  r = await post(b, "/api/contact", contact());
  check("valid contact -> 200", r.status === 200 && r.body?.ok === true, JSON.stringify(r.body));
  r = await post(b, "/api/contact", contact({ name: "", company: "", size: "huge", message: "" }));
  check("missing name, company, message and bad size -> 422", r.status === 422 && r.body.fields.name === "required" && r.body.fields.company === "required" && r.body.fields.message === "required" && r.body.fields.size === "invalid", JSON.stringify(r.body));
  r = await post(b, "/api/contact", contact({ message: "x".repeat(2001) }));
  check("message over 2000 chars -> too_long", r.status === 422 && r.body?.fields?.message === "too_long", JSON.stringify(r.body));

  console.log("admin export");
  let c = await csv(b);
  check("no token -> 401", c.status === 401, c.status);
  check("401 does not leak data", !c.text.includes("ana@example.com"));
  c = await csv(b, { Authorization: "Bearer wrong-token-wrong-token-wrong-token-00" });
  check("wrong token -> 401", c.status === 401, c.status);
  c = await fetch(`${b}/api/admin/waitlist.csv?token=${ADMIN}`).then(async (x) => ({ status: x.status }));
  check("token in the query string is ignored -> 401", c.status === 401);
  c = await csv(b, { Authorization: `Bearer ${ADMIN}` });
  const rows = c.text.replace(/^﻿/, "").trim().split(/\r\n/);
  check("right token -> 200 text/csv attachment", c.status === 200 && (c.headers.get("content-type") ?? "").startsWith("text/csv") && (c.headers.get("content-disposition") ?? "").startsWith("attachment"), `${c.status} ${c.headers.get("content-type")}`);
  check("header + 4 entries (duplicate merged, honeypot dropped)", rows.length === 5, c.text);
  check("emails are lower-cased and the update kept the new name", rows.some((l) => l.includes(",waitlist,ana@example.com,pro,Ana,,2-5,")), c.text);
  check("honeypot entry was not stored", !c.text.includes("bot@example.com"));
  check("formula cells are neutralised", c.text.includes(`"'=HYPERLINK(""http://x"")"`), c.text);
  check("formula after leading spaces is neutralised too", c.text.includes(",'=1+1,"), c.text);
  check("consent version is recorded", /,pt,\d{4}-\d{2}-\d{2},/.test(c.text), c.text);
  c = await csv(b, { "X-Admin-Token": ADMIN }, "?kind=contact");
  check("X-Admin-Token header and ?kind=contact", c.status === 200 && c.text.includes("ana@empresa.com.br") && !c.text.includes("ana@example.com"), c.text);

  console.log("rate limit (3 per hour)");
  const codes = [];
  for (let i = 0; i < 5; i++) codes.push((await post(limited.base, "/api/waitlist", waitlist({ email: `r${i}@example.com` }))).status);
  check("4th and 5th post from the same IP -> 429", codes.join(",") === "200,200,200,429,429", codes.join(","));
  const last = await post(limited.base, "/api/contact", contact());
  check("limit is shared by both forms, with Retry-After", last.status === 429 && last.headers.get("retry-after") === "3600" && last.body?.error === "rate_limited", `${last.status} ${JSON.stringify(last.body)}`);

  console.log("Turnstile secret missing in production (fail closed)");
  r = await post(noSecret.base, "/api/waitlist", waitlist({ turnstileToken: "XXXX.DUMMY.TOKEN.XXXX" }));
  check("site key set, secret missing -> 403 captcha, nothing stored", r.status === 403 && r.body?.error === "captcha", JSON.stringify(r.body));
  c = await csv(noSecret.base, { Authorization: `Bearer ${ADMIN}` });
  check("...and nothing was stored", c.status === 200 && !c.text.includes("ana@example.com"), c.text);

  if (!offline) {
    console.log("Turnstile (Cloudflare test keys, needs network)");
    const k = await fetch(`${tsFail.base}/api/config`).then((x) => x.json());
    check("/api/config returns the site key", k.turnstileSiteKey === "2x00000000000000000000AB", JSON.stringify(k));
    r = await post(tsFail.base, "/api/waitlist", waitlist());
    check("secret set, no token -> 403 captcha", r.status === 403 && r.body?.error === "captcha", JSON.stringify(r.body));
    r = await post(tsFail.base, "/api/waitlist", waitlist({ turnstileToken: "XXXX.DUMMY.TOKEN.XXXX" }));
    check("token rejected by siteverify -> 403 captcha", r.status === 403 && r.body?.error === "captcha", JSON.stringify(r.body));
    r = await post(tsPass.base, "/api/waitlist", waitlist({ turnstileToken: "XXXX.DUMMY.TOKEN.XXXX" }));
    check("token accepted by siteverify -> 200", r.status === 200 && r.body?.ok === true, JSON.stringify(r.body));
    c = await csv(tsPass.base, { Authorization: `Bearer ${ADMIN}` });
    check("...and stored", c.text.includes("ana@example.com"), c.text);

    console.log("admin without ADMIN_TOKEN configured");
    c = await csv(tsFail.base, { Authorization: "Bearer " });
    check("route denies when the secret is unset", c.status === 401, c.status);
  }
} catch (e) {
  failed++;
  console.error(e);
} finally {
  for (const ch of children) ch.kill();
}

console.log(`\n${passed} passed, ${failed} failed`);
process.exit(failed ? 1 : 0);
