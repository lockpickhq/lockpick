// Runs after `astro build` and makes the pages work under a strict
// Content-Security-Policy, with no 'unsafe-inline' for scripts or styles:
//
//  1. every inline <script> and <style> gets its SHA-256 in dist/_headers
//     (the 'inline-script-hashes' and 'inline-style-hashes' placeholders);
//  2. every style="…" attribute (Shiki writes one per highlighted token) moves
//     to a class in one shared stylesheet, /_astro/attrs.<hash>.css, linked from
//     the pages that use it. A CSP hash cannot allow a style attribute without
//     'unsafe-hashes', so the attribute has to go; and one file instead of a
//     <style> per page keeps the CSP short (Cloudflare caps a _headers value
//     at 2,000 characters, which test-static checks).
//  3. every code block of the docs (Expressive Code, <pre data-language>)
//     starts keyboard-focusable (tabindex="0"), so one that scrolls sideways
//     can be scrolled with the keys (axe scrollable-region-focusable). EC's own
//     script would add it only after the page settles, and removes it again
//     from a block that does not scroll.
//
// scripts/test-static.mjs checks the result.
import { createHash } from "node:crypto";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const dist = new URL("../dist/", import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1");
const html = (dir) =>
  readdirSync(dir, { withFileTypes: true }).flatMap((e) =>
    e.isDirectory() ? html(join(dir, e.name)) : e.name.endsWith(".html") ? [join(dir, e.name)] : [],
  );
const sha = (s) => `'sha256-${createHash("sha256").update(s, "utf8").digest("base64")}'`;

// style="…" -> class="sa-N" (never a name the pages use: "sr" hid a bar). The declarations get !important so the class still
// wins over the page's own rules, as the attribute did.
const attrClasses = new Map();
const classFor = (decls) => {
  if (!attrClasses.has(decls)) attrClasses.set(decls, `sa-${attrClasses.size.toString(36)}`);
  return attrClasses.get(decls);
};
const important = (decls) =>
  decls
    .split(";")
    .map((d) => d.trim())
    .filter(Boolean)
    .map((d) => (/!important$/i.test(d) ? d : `${d} !important`))
    .join(";");

// Draft pages (/draft/*) are noindex and stay out of the sitemap.
for (const f of readdirSync(dist).filter((f) => /^sitemap-\d+\.xml$/.test(f))) {
  const file = join(dist, f);
  writeFileSync(file, readFileSync(file, "utf8").replace(/<url>(?:(?!<\/url>)[\s\S])*?\/draft\/[\s\S]*?<\/url>/g, ""));
}

const files = html(dist);
const pagesWithAttrs = [];
for (const file of files) {
  let changed = false;
  let focusable = false;
  let urls = false;
  const page = readFileSync(file, "utf8")
    // Starlight writes the canonical, hreflang and og:url with ".html" (build.format "preserve"),
    // and those URLs redirect to the clean path: point them at the clean path directly.
    .replace(/(<link rel="(?:canonical|alternate)"[^>]*\shref="https:\/\/getlockpick\.com[^"]*?)\.html"/g, (_, a) => {
      urls = true;
      return `${a}"`;
    })
    .replace(/(<meta property="og:url" content="https:\/\/getlockpick\.com[^"]*?)\.html"/g, (_, a) => {
      urls = true;
      return `${a}"`;
    })
    .replace(/<pre data-language="([^"]*)"(?![^<>]*\stabindex=)/g, (_, l) => {
      focusable = true;
      return `<pre data-language="${l}" tabindex="0"`;
    })
    .replace(/<([a-zA-Z][\w-]*)(\s[^<>]*?)?\sstyle="([^"]*)"([^<>]*)>/g, (_, tag, before = "", decls, after) => {
      changed = true;
      const cls = classFor(decls.replaceAll("&quot;", '"').replaceAll("&#39;", "'").trim());
      let attrs = `${before}${after}`;
      if (/\sclass="/.test(attrs)) attrs = attrs.replace(/\sclass="([^"]*)"/, (_m, c) => ` class="${c} ${cls}"`);
      else attrs = ` class="${cls}"${attrs}`;
      return `<${tag}${attrs}>`;
    });
  if (changed || focusable || urls) writeFileSync(file, page);
  if (changed) pagesWithAttrs.push(file);
}
if (attrClasses.size) {
  const css = [...attrClasses].map(([decls, cls]) => `.${cls}{${important(decls)}}`).join("\n") + "\n";
  const name = `attrs.${createHash("sha256").update(css).digest("hex").slice(0, 10)}.css`;
  writeFileSync(join(dist, "_astro", name), css);
  for (const file of pagesWithAttrs) {
    writeFileSync(file, readFileSync(file, "utf8").replace("</head>", `<link rel="stylesheet" href="/_astro/${name}"></head>`));
  }
}

const scripts = new Set();
const styles = new Set();
for (const file of files) {
  const page = readFileSync(file, "utf8");
  for (const [, attrs, body] of page.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script>/g)) {
    if (/\bsrc=/.test(attrs) || /type="?application\/(ld\+)?json"?/.test(attrs)) continue;
    scripts.add(sha(body));
  }
  for (const [, body] of page.matchAll(/<style\b[^>]*>([\s\S]*?)<\/style>/g)) styles.add(sha(body));
}

const headersFile = join(dist, "_headers");
let headers = readFileSync(headersFile, "utf8");
for (const p of ["'inline-script-hashes'", "'inline-style-hashes'"]) {
  if (!headers.includes(p)) throw new Error(`dist/_headers has no ${p} placeholder`);
}
headers = headers
  .replaceAll(" 'inline-script-hashes'", [...scripts].sort().map((h) => ` ${h}`).join(""))
  .replaceAll(" 'inline-style-hashes'", [...styles].sort().map((h) => ` ${h}`).join(""));
// The docs' policy is the site's with one addition (see public/_headers).
const sitePolicy = /^\/\*\n(?:[ \t]+.*\n)*?[ \t]+Content-Security-Policy: (.+)$/m.exec(headers)?.[1];
if (!sitePolicy) throw new Error("dist/_headers: no Content-Security-Policy under /*");
headers = headers.replaceAll(
  "Content-Security-Policy: 'site-policy' 'wasm-unsafe-eval'",
  `Content-Security-Policy: ${sitePolicy.replace("script-src 'self'", "script-src 'self' 'wasm-unsafe-eval'")}`,
);
writeFileSync(headersFile, headers);
console.log(
  `postbuild: ${scripts.size} inline script hash(es), ${styles.size} inline style hash(es), ` +
    `${attrClasses.size} style attribute(s) moved to classes on ${pagesWithAttrs.length} page(s)`,
);
