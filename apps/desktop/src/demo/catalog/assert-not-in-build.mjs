// SPDX-License-Identifier: AGPL-3.0-only
// Fails if the dev-only demo (the state catalog or the mock engine) leaked into a
// production build. Run after `npm run build`: node src/demo/catalog/assert-not-in-build.mjs
import { readdirSync, readFileSync } from "node:fs";

const dist = new URL("../../../dist/", import.meta.url);
// Strings that exist only in src/demo: the catalog's marker and route, and the mock's fixture.
const needles = ["lockpick-state-catalog", "data-catalog-ready", "write_demo_fixture", "No recorded preview for this rule"];

const files = [];
(function walk(dir) {
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    const url = new URL(e.name + (e.isDirectory() ? "/" : ""), dir);
    if (e.isDirectory()) walk(url);
    else if (/\.(js|css|html)$/.test(e.name)) files.push(url);
  }
})(dist);

if (files.length === 0) {
  console.error("demo check: dist/ is empty; run `npm run build` first");
  process.exit(1);
}
const leaks = [];
for (const f of files) {
  const body = readFileSync(f, "utf8");
  for (const n of needles) if (body.includes(n)) leaks.push(`${f.pathname.split("/dist/")[1]}: ${n}`);
}
if (leaks.length) {
  console.error("demo check: dev-only code in the production build:\n  " + leaks.join("\n  "));
  process.exit(1);
}
console.log(`demo check: ${files.length} files in dist/, no demo code`);
