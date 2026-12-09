// Checks the built site (dist/) without a server. Run after `npm run build`:
//
//   node scripts/test-static.mjs
//
// 1. Security headers in dist/_headers: a strict CSP (no 'unsafe-inline',
//    'unsafe-eval' or 'unsafe-hashes'; frame-ancestors 'none'; object-src and
//    base-uri 'none'), HSTS with preload, nosniff, DENY, Referrer-Policy,
//    Permissions-Policy, COOP.
// 2. Every page works under that CSP: each inline <script>/<style> has its
//    hash in the policy, no style="" attribute, no on*="" handler, no
//    javascript: URL, scripts only from this origin or Turnstile.
// 3. Every internal link points at a page, a file or a _redirects rule, and
//    every #fragment on an internal link exists on the target page.
// scripts/test-worker.mjs checks the same headers as served by the Worker.
import { createHash } from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { checkSecurityHeaders, parseHeaders } from "./security-headers.mjs";

const dist = path.join(path.dirname(fileURLToPath(import.meta.url)), "..", "dist");
if (!fs.existsSync(path.join(dist, "index.html"))) {
  console.error("dist/ is missing: run npm run build first");
  process.exit(2);
}

let failed = 0;
let passed = 0;
const check = (name, ok, detail = "") => {
  if (ok) passed++;
  else {
    failed++;
    console.log(`  FAIL  ${name}${detail ? `\n        ${String(detail).slice(0, 600)}` : ""}`);
  }
};

// ---- 1. headers ------------------------------------------------------------
const rules = parseHeaders(fs.readFileSync(path.join(dist, "_headers"), "utf8"));
const all = rules.find((r) => r.path === "/*");
check("_headers has a /* rule", Boolean(all));
const dir = checkSecurityHeaders((h) => all?.headers[h], check, "_headers /*");
// Cloudflare drops a _headers value longer than 2,000 characters, and with it
// the whole policy: keep the inline hashes few.
for (const r of rules) for (const [k, v] of Object.entries(r.headers)) check(`_headers ${r.path} ${k}: under 2,000 characters (${v.length})`, v.length <= 2000);
// The docs' policy: the site's, detached and put back with 'wasm-unsafe-eval' only.
for (const p of ["/docs*", "/pt/docs*", "/pagefind/*"]) {
  const r = rules.find((x) => x.path === p);
  const docsCsp = r?.headers["content-security-policy"] ?? "";
  check(`_headers ${p}: detaches the site CSP`, Boolean(r?.detach.includes("content-security-policy")));
  check(`_headers ${p}: CSP is the site's plus 'wasm-unsafe-eval' and nothing else`,
    docsCsp === all.headers["content-security-policy"].replace("script-src 'self'", "script-src 'self' 'wasm-unsafe-eval'"), docsCsp);
  checkSecurityHeaders((h) => (h === "content-security-policy" ? docsCsp : all?.headers[h]), check, `_headers ${p}`, { wasm: true });
}
const scriptHashes = new Set(dir["script-src"] ?? []);
const styleHashes = new Set(dir["style-src"] ?? []);

// ---- 2. pages under the CSP ------------------------------------------------
const walk = (d) =>
  fs.readdirSync(d, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? walk(path.join(d, e.name)) : [path.join(d, e.name)]));
const files = walk(dist);
const pages = files.filter((f) => f.endsWith(".html"));
const sha = (s) => `'sha256-${createHash("sha256").update(s, "utf8").digest("base64")}'`;
const rel = (f) => "/" + path.relative(dist, f).split(path.sep).join("/");

const ids = new Map(); // page file -> Set of ids
const html = new Map();
for (const f of pages) {
  const page = fs.readFileSync(f, "utf8");
  html.set(f, page);
  ids.set(f, new Set([...page.matchAll(/\sid="([^"]+)"/g)].map((m) => m[1])));
  const where = rel(f);
  for (const [, attrs, body] of page.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script>/g)) {
    const src = /\bsrc="([^"]+)"/.exec(attrs)?.[1];
    if (src) check(`${where}: script from this origin or Turnstile (${src})`, src.startsWith("/") && !src.startsWith("//") || src.startsWith("https://challenges.cloudflare.com/"));
    else if (!/type="?application\/(ld\+)?json"?/.test(attrs)) check(`${where}: inline script is hashed in the CSP`, scriptHashes.has(sha(body)), body.slice(0, 120));
  }
  for (const [, body] of page.matchAll(/<style\b[^>]*>([\s\S]*?)<\/style>/g)) {
    check(`${where}: inline style is hashed in the CSP`, styleHashes.has(sha(body)), body.slice(0, 120));
  }
  const tags = page.replace(/<script\b[\s\S]*?<\/script>/g, "").replace(/<style\b[\s\S]*?<\/style>/g, "");
  check(`${where}: no style="" attribute`, !/<[a-zA-Z][^<>]*\sstyle=/.test(tags), /<[a-zA-Z][^<>]*\sstyle=[^>]*>/.exec(tags)?.[0]);
  check(`${where}: no on*="" handler`, !/<[a-zA-Z][^<>]*\son[a-z]+=/i.test(tags), /<[a-zA-Z][^<>]*\son[a-z]+=[^>]*>/i.exec(tags)?.[0]);
  check(`${where}: no javascript: URL`, !/(href|src|action)="\s*javascript:/i.test(tags));
  const code = page.match(/<pre data-language="[^"]*"[^>]*>/g) ?? [];
  if (code.length) check(`${where}: ${code.length} code block(s) keyboard-focusable`, code.every((t) => /\stabindex="0"/.test(t)), code.find((t) => !/\stabindex="0"/.test(t)));
}

// ---- 3. internal links and fragments ---------------------------------------
const redirects = fs
  .readFileSync(path.join(dist, "_redirects"), "utf8")
  .split(/\r?\n/)
  .filter((l) => l.trim() && !l.startsWith("#"))
  .map((l) => l.trim().split(/\s+/)[0]);
const redirected = (p) => redirects.some((r) => (r.endsWith("*") ? p.startsWith(r.slice(0, -1)) : p === r || p === `${r}/`));
const resolve = (p) => {
  const base = path.join(dist, decodeURIComponent(p));
  const cands = p.endsWith("/") ? [path.join(base, "index.html")] : [base, `${base}.html`, path.join(base, "index.html")];
  return cands.find((c) => fs.existsSync(c) && fs.statSync(c).isFile());
};
const dynamic = (p) => p.startsWith("/api/") || p.startsWith("/cdn-cgi/");
let links = 0;
for (const [f, page] of html) {
  const where = rel(f);
  for (const [, attr, url] of page.matchAll(/\s(href|src)="([^"]+)"/g)) {
    if (/^(https?:|mailto:|tel:|data:)/i.test(url) || url.startsWith("//")) continue;
    const abs = new URL(url.replaceAll("&amp;", "&"), `https://x${where}`);
    const p = abs.pathname;
    const frag = decodeURIComponent(abs.hash.slice(1));
    if (dynamic(p)) continue;
    links++;
    const target = resolve(p);
    if (!target) {
      check(`${where}: ${attr} ${url} resolves`, redirected(p), "no file and no _redirects rule");
      continue;
    }
    if (frag && target.endsWith(".html")) check(`${where}: ${url} has #${frag} on the target page`, ids.get(target)?.has(frag));
  }
}

// ---- 4. security.txt (RFC 9116) ------------------------------------------
{
  const txt = fs.readFileSync(path.join(dist, ".well-known", "security.txt"), "utf8");
  const field = (k) => [...txt.matchAll(new RegExp(`^${k}:\\s*(.+)$`, "gmi"))].map((m) => m[1].trim());
  check("security.txt: has a Contact", field("Contact").length > 0 && field("Contact").every((c) => /^(https:|mailto:)/.test(c)), field("Contact"));
  const days = (Date.parse(field("Expires")[0] ?? "") - Date.now()) / 864e5;
  check("security.txt: Expires under a year away and more than 30 days away (renew it)", days > 30 && days < 366, field("Expires")[0]);
  check("security.txt: Canonical is the served URL", field("Canonical")[0] === "https://getlockpick.com/.well-known/security.txt");
  for (const k of ["Policy", "Acknowledgments"]) {
    const u = field(k)[0] ?? "";
    const [p, frag] = u.replace("https://getlockpick.com", "").split("#");
    const target = resolve(p);
    check(`security.txt: ${k} points at a page of this site`, u.startsWith("https://getlockpick.com/") && Boolean(target) && (!frag || ids.get(target)?.has(frag)), u);
  }
}

// ---- 6. docs: every LP-E0xx the CLI can print has its anchor (SW3) ------------
// The CLI links each error to https://getlockpick.com/docs/errors#lp-e0xx
// (crates/cli/src/errors.rs). Read the codes from the source, not from the page.
{
  const repo = path.join(dist, "..", "..", "..");
  const src = fs.readFileSync(path.join(repo, "crates", "cli", "src", "errors.rs"), "utf8");
  const codes = [...new Set([...src.matchAll(/"(LP-E\d{3})"/g)].map((m) => m[1].toLowerCase()))];
  check("docs: found the CLI's error codes", codes.length > 0);
  check("docs: the CLI links to /docs/errors", src.includes('"https://getlockpick.com/docs/errors"'));
  for (const p of ["/docs/errors", "/pt/docs/errors"]) {
    const page = resolve(p);
    for (const c of codes) check(`docs: ${p}#${c} exists`, Boolean(page) && ids.get(page)?.has(c));
  }
  // The lockpick.toml schema the CLI points editors at is published here, unchanged.
  const schema = fs.readFileSync(path.join(repo, "crates", "cli", "schema", "lockpick.toml.json"), "utf8");
  const served = fs.readFileSync(path.join(dist, "schema", "lockpick.toml.json"), "utf8");
  check("schema: /schema/lockpick.toml.json is crates/cli/schema/lockpick.toml.json", schema.replace(/\r\n/g, "\n") === served.replace(/\r\n/g, "\n"));
}

// ---- 5. one page per rule, in each language (SW4) ---------------------------
{
  const rulesDir = path.join(dist, "..", "..", "..", "crates", "engine", "rules");
  const ids = fs.readdirSync(rulesDir).filter((f) => /^LP-.*\.ya?ml$/.test(f)).map((f) => f.replace(/\.ya?ml$/, ""));
  check("rules: found the rule files", ids.length > 0, rulesDir);
  for (const id of ids) {
    for (const p of [`/rules/${id}`, `/pt/regras/${id}`]) check(`rules: ${p} exists`, Boolean(resolve(p)));
  }
}

console.log(`static: ${pages.length} pages, ${links} internal links; ${passed} passed, ${failed} failed`);
process.exit(failed ? 1 : 0);
