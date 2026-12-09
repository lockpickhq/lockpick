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

// ---- v2 (tokens-v2.json): the v0.3 system, opt-in until each screen moves over ----

const v2 = strip(JSON.parse(readFileSync(new URL("tokens-v2.json", root), "utf8")));
const v2prefix = {
  font: "font-",
  type: "type-",
  leading: "leading-",
  tracking: "tracking-",
  weight: "weight-",
  space: "space-",
  grid: "grid-",
  radius: "radius-",
  motion: "",
};

function cssV2() {
  const base = [];
  for (const [group, p] of Object.entries(v2prefix)) {
    for (const [k, v] of Object.entries(v2[group])) base.push(decl(p + k, v));
  }
  base.push(...Object.entries(v2.color.terminal).map(([k, v]) => decl(k, v)));
  base.push(...Object.entries(v2.color.dark).map(([k, v]) => decl(k, v)), "  color-scheme: dark;");
  for (const sev of ["critical", "high", "medium", "low", "info"]) base.push(decl(`lp-sev-${sev}`, `var(--sev-${sev})`));
  // --ansi-*: what the CLI paints on a terminal of the same theme (prototypes, docs).
  const ansiVars = (side) => [decl("ansi-bg", v2.ansi[`bg-${side}`]), ...Object.entries(v2.ansi.roles).map(([k, r]) => decl(`ansi-${k}`, r[`hex-${side}`]))];
  base.push(...ansiVars("dark"));
  const light = [...Object.entries(v2.color.light).map(([k, v]) => decl(k, v)), ...ansiVars("light"), "  color-scheme: light;"];
  const still = Object.keys(v2.motion).filter((k) => k.startsWith("duration")).map((k) => decl(k, "0ms"));
  return [
    header.replace("tokens.json", "tokens-v2.json"),
    block(":root", base),
    block(':root[data-theme="light"]', light),
    media("(prefers-color-scheme: light)", block(':root:not([data-theme="dark"])', light)),
    media("(prefers-reduced-motion: reduce)", block(":root", still)),
  ].join("\n");
}

const typeOf = (node, pad) =>
  typeof node !== "object"
    ? JSON.stringify(node)
    : `{\n${Object.entries(node).map(([k, v]) => `${pad}  readonly ${JSON.stringify(k)}: ${typeOf(v, pad + "  ")};`).join("\n")}\n${pad}}`;

const generatedV2 = "// GENERATED from packages/tokens/tokens-v2.json by scripts/build.mjs. Do not edit.\n";
const jsV2 = () => `${generatedV2}export const tokens = ${JSON.stringify(v2, null, 2)};\nexport default tokens;\n`;
const dtsV2 = () => `${generatedV2}export declare const tokens: ${typeOf(v2, "")};\nexport default tokens;\n`;
/** The CLI palette alone, for the Rust side (CL4) to read at build time. */
const ansi = () => `${JSON.stringify({ $generated: "from packages/tokens/tokens-v2.json by scripts/build.mjs; do not edit", ...v2.ansi }, null, 2)}\n`;

// ---- v3 (tokens-v3.json): "Claro", the 0.3.1 system. Light is the default here. ----

const v3 = strip(JSON.parse(readFileSync(new URL("tokens-v3.json", root), "utf8")));
const v3prefix = { ...v2prefix, gradient: "gradient-" };

function cssV3() {
  const base = [];
  for (const [group, p] of Object.entries(v3prefix)) {
    for (const [k, v] of Object.entries(v3[group])) base.push(decl(p + k, v));
  }
  base.push(...Object.entries(v3.color.terminal).map(([k, v]) => decl(k, v)));
  for (const sev of ["critical", "high", "medium", "low", "info"]) base.push(decl(`lp-sev-${sev}`, `var(--sev-${sev})`));
  // --ansi-*: what the CLI paints in truecolor on a terminal of the same theme.
  const ansiVars = (side) => [decl("ansi-bg", v3.ansi[`bg-${side}`]), ...Object.entries(v3.ansi.roles).map(([k, r]) => decl(`ansi-${k}`, r[`true-${side}`]))];
  const theme = (side) => [...Object.entries(v3.color[side]).map(([k, v]) => decl(k, v)), ...ansiVars(side), `  color-scheme: ${side};`];
  base.push(...theme("light"));
  const still = Object.keys(v3.motion).filter((k) => k.startsWith("duration")).map((k) => decl(k, "0ms"));
  return [
    header.replace("tokens.json", "tokens-v3.json"),
    block(":root", base),
    // An explicit choice wins; without one, the system decides. Light is the fallback.
    block(':root[data-theme="dark"]', theme("dark")),
    media("(prefers-color-scheme: dark)", block(':root:not([data-theme="light"])', theme("dark"))),
    media("(prefers-reduced-motion: reduce)", block(":root", still)),
  ].join("\n");
}

const generatedV3 = "// GENERATED from packages/tokens/tokens-v3.json by scripts/build.mjs. Do not edit.\n";
const jsV3 = () => `${generatedV3}export const tokens = ${JSON.stringify(v3, null, 2)};\nexport default tokens;\n`;
const dtsV3 = () => `${generatedV3}export declare const tokens: ${typeOf(v3, "")};\nexport default tokens;\n`;
const ansiV3 = () => `${JSON.stringify({ $generated: "from packages/tokens/tokens-v3.json by scripts/build.mjs; do not edit", ...v3.ansi }, null, 2)}\n`;

export const outputs = {
  "dist/tokens.css": css(),
  "dist/tokens.js": js(),
  "dist/tokens.d.ts": dts(),
  "dist/v2.css": cssV2(),
  "dist/v2.js": jsV2(),
  "dist/v2.d.ts": dtsV2(),
  "dist/ansi.json": ansi(),
  "dist/v3.css": cssV3(),
  "dist/v3.js": jsV3(),
  "dist/v3.d.ts": dtsV3(),
  "dist/ansi-v3.json": ansiV3(),
};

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
