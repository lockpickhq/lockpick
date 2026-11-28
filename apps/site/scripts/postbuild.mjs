// Runs after `astro build`: puts the SHA-256 of every inline <script> of the
// built pages into dist/_headers, so the Content-Security-Policy can allow
// exactly those scripts instead of 'unsafe-inline'.
import { createHash } from "node:crypto";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const dist = new URL("../dist/", import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1");
const html = (dir) =>
  readdirSync(dir, { withFileTypes: true }).flatMap((e) =>
    e.isDirectory() ? html(join(dir, e.name)) : e.name.endsWith(".html") ? [join(dir, e.name)] : [],
  );

const hashes = new Set();
for (const file of html(dist)) {
  const page = readFileSync(file, "utf8");
  for (const [, attrs, body] of page.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script>/g)) {
    if (/\bsrc=/.test(attrs) || /type="application\/(ld\+)?json"/.test(attrs)) continue;
    hashes.add(`'sha256-${createHash("sha256").update(body, "utf8").digest("base64")}'`);
  }
}

const headersFile = join(dist, "_headers");
const headers = readFileSync(headersFile, "utf8");
if (!headers.includes("'inline-script-hashes'")) throw new Error("dist/_headers has no 'inline-script-hashes' placeholder");
writeFileSync(headersFile, headers.replaceAll("'inline-script-hashes'", [...hashes].sort().join(" ")));
console.log(`postbuild: ${hashes.size} inline script hash(es) in dist/_headers`);
