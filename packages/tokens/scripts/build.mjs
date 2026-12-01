// SPDX-License-Identifier: AGPL-3.0-only
// Generates dist/ from tokens.json: tokens.css (custom properties for the site and
// the desktop app), tokens.js + tokens.d.ts (the same values for scripts).
// No dependencies on purpose: this runs before anything is installed.
// Usage: node scripts/build.mjs          write dist/
//        node scripts/build.mjs --check  fail if dist/ is out of date (CI)
import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { pathToFileURL } from "node:url";

const root = new URL("../", import.meta.url);
const src = JSON.parse(readFileSync(new URL("tokens.json", root), "utf8"));

/** Drops "$description" and other "$" keys, recursively. */
export function strip(node) {
  if (typeof node !== "object" || node === null) return node;
  return Object.fromEntries(Object.entries(node).filter(([k]) => !k.startsWith("$")).map(([k, v]) => [k, strip(v)]));
}

const t = strip(src);

// group -> custom-property prefix. Colors keep their bare names (--bg, --fg-2), which
// every stylesheet already uses.
const prefix = {
  font: "",
  text: "text-",
  leading: "leading-",
  tracking: "tracking-",
  space: "space-",
  radius: "radius-",
  size: "",
  motion: "",
  layer: "z-",
  alias: "",
};

const header = "/* GENERATED from packages/tokens/tokens.json by scripts/build.mjs. Do not edit. */\n";
const decl = (name, value) => `  --${name}: ${value};`;
const block = (selector, lines) => `${selector} {\n${lines.join("\n")}\n}\n`;
const media = (query, body) => `@media ${query} {\n${body.trimEnd().replace(/^/gm, "  ")}\n}\n`;
const colors = (theme) => Object.entries(t.color[theme]).map(([k, v]) => decl(k, v));

function css() {
  const base = [];
  for (const [group, p] of Object.entries(prefix)) {
    for (const [k, v] of Object.entries(t[group])) base.push(decl(p + k, v));
  }
  base.push(...Object.entries(t.color.terminal).map(([k, v]) => decl(k, v)));
  base.push(...colors("dark"), "  color-scheme: dark;");
  const light = [...colors("light"), "  color-scheme: light;"];
  const still = Object.keys(t.motion)
    .filter((k) => k.startsWith("duration") || k === "stagger" || k === "progress-cycle")
    .map((k) => decl(k, "0ms"));
  return [
    header,
    block(":root", base),
    // An explicit choice wins; without one, the system decides (the site before its script runs).
    block(':root[data-theme="light"]', light),
    media("(prefers-color-scheme: light)", block(':root:not([data-theme="dark"])', light)),
    // Durations collapse to 0, so a transition written with the tokens is already still.
    media("(prefers-reduced-motion: reduce)", block(":root", still)),
  ].join("\n");
}

function js() {
  return `// GENERATED from packages/tokens/tokens.json by scripts/build.mjs. Do not edit.\nexport const tokens = ${JSON.stringify(t, null, 2)};\nexport default tokens;\n`;
}

function dts() {
  const type = (node, pad) =>
    typeof node === "string"
      ? JSON.stringify(node)
      : `{\n${Object.entries(node).map(([k, v]) => `${pad}  readonly ${JSON.stringify(k)}: ${type(v, pad + "  ")};`).join("\n")}\n${pad}}`;
  return `// GENERATED from packages/tokens/tokens.json by scripts/build.mjs. Do not edit.\nexport declare const tokens: ${type(t, "")};\nexport default tokens;\n`;
}

export const outputs = { "dist/tokens.css": css(), "dist/tokens.js": js(), "dist/tokens.d.ts": dts() };

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  main();
}

function main() {
  const check = process.argv.includes("--check");
  let stale = [];
  for (const [path, body] of Object.entries(outputs)) {
    const url = new URL(path, root);
    if (check) {
      let current = "";
      try {
        current = readFileSync(url, "utf8").replace(/\r\n/g, "\n");
      } catch {}
      if (current !== body) stale.push(path);
    } else {
      mkdirSync(new URL("dist/", root), { recursive: true });
      writeFileSync(url, body);
    }
  }
  if (stale.length) {
    console.error(`tokens: out of date: ${stale.join(", ")}. Run \`npm run build\` in packages/tokens and commit dist/.`);
    process.exit(1);
  }
  console.log(check ? "tokens: dist/ is up to date" : "tokens: wrote dist/");
}
