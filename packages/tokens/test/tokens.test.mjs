// SPDX-License-Identifier: AGPL-3.0-only
// The rules the tokens promise, checked: WCAG AA text contrast in both themes (also on
// the tinted "ok"/"del" backgrounds), square corners, motion short and without bounce,
// both themes with the same names, and dist/ matching tokens.json.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { strip, outputs } from "../scripts/build.mjs";

const t = strip(JSON.parse(readFileSync(new URL("../tokens.json", import.meta.url), "utf8")));

function rgba(c) {
  const hex = /^#([0-9a-f]{6})$/i.exec(c);
  if (hex) {
    const n = parseInt(hex[1], 16);
    return [n >> 16, (n >> 8) & 255, n & 255, 1];
  }
  const fn = /^rgba\((\d+),\s*(\d+),\s*(\d+),\s*([\d.]+)\)$/.exec(c);
  if (fn) return [+fn[1], +fn[2], +fn[3], +fn[4]];
  throw new Error(`not a color: ${c}`);
}
/** Paints `top` (possibly translucent) over an opaque `under`. */
function over(top, under) {
  const [r, g, b, a] = rgba(top);
  const [R, G, B] = rgba(under);
  return [r * a + R * (1 - a), g * a + G * (1 - a), b * a + B * (1 - a), 1];
}
function luminance([r, g, b]) {
  const lin = (v) => ((v /= 255) <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
  return 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b);
}
export function contrast(a, b) {
  const [x, y] = [luminance(a), luminance(b)];
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
}

const AA = 4.5;
const surfaces = ["bg", "bg-1", "bg-2", "bg-3"];
const categories = ["data", "secrets", "auth", "payments", "dependencies", "config", "ai-cost", "privacy", "other"];
const texts = ["fg", "fg-2", "fg-3", "ok", "del", "sev-critical", "sev-high", "sev-medium", "sev-low", "sev-info", ...categories.map((c) => `lp-cat-${c}`)];

for (const theme of ["dark", "light"]) {
  const c = t.color[theme];
  test(`${theme}: every text color passes AA on every surface`, () => {
    for (const s of surfaces) {
      for (const fg of texts) {
        const r = contrast(rgba(c[fg]), rgba(c[s]));
        assert.ok(r >= AA, `${theme} ${fg} on ${s}: ${r.toFixed(2)}:1`);
      }
    }
  });
  test(`${theme}: status colors pass AA on their own tinted backgrounds`, () => {
    for (const s of surfaces) {
      for (const [fg, tint] of [["ok", "ok-bg"], ["add", "add-bg"], ["del", "del-bg"]]) {
        const under = over(c[tint], c[s]);
        const r = contrast(rgba(c[fg]), under);
        assert.ok(r >= AA, `${theme} ${fg} on ${tint} over ${s}: ${r.toFixed(2)}:1`);
      }
      // Severity text over the overlay scrim (a finding seen behind an open dialog).
      for (const fg of ["sev-critical", "sev-high", "sev-medium", "sev-info"]) {
        const tinted = over(`rgba(${rgba(c[fg]).slice(0, 3).join(", ")}, 0.08)`, c[s]);
        const r = contrast(rgba(c[fg]), tinted);
        assert.ok(r >= AA, `${theme} ${fg} on its 8% tint over ${s}: ${r.toFixed(2)}:1`);
      }
    }
  });
  test(`${theme}: the primary button passes AA`, () => {
    const r = contrast(rgba(c["btn-fg"]), rgba(c["btn-bg"]));
    assert.ok(r >= AA, `btn: ${r.toFixed(2)}:1`);
  });
}

test("terminal colors pass AA on the terminal background", () => {
  const term = t.color.terminal;
  for (const k of Object.keys(term).filter((k) => !["t-bg", "t-line"].includes(k))) {
    const r = contrast(rgba(term[k]), rgba(term["t-bg"]));
    assert.ok(r >= AA, `${k}: ${r.toFixed(2)}:1`);
  }
});

test("both themes define the same names", () => {
  assert.deepEqual(Object.keys(t.color.light).sort(), Object.keys(t.color.dark).sort());
});

test("corners are square", () => {
  assert.deepEqual(Object.values(t.radius), ["0"]);
});

test("no animation lasts more than 250 ms", () => {
  for (const [k, v] of Object.entries(t.motion)) {
    if (!k.startsWith("duration") && k !== "stagger") continue;
    const ms = Number(/^(\d+)ms$/.exec(v)?.[1]);
    assert.ok(ms > 0 && ms <= 250, `${k} = ${v}`);
  }
});

test("easing curves never bounce", () => {
  for (const [k, v] of Object.entries(t.motion)) {
    const m = /^cubic-bezier\(([^)]+)\)$/.exec(v);
    if (!m) continue;
    const pts = m[1].split(",").map(Number);
    assert.equal(pts.length, 4, k);
    for (const p of pts) assert.ok(p >= 0 && p <= 1, `${k} has a control point outside [0, 1]: ${v}`);
  }
});

test("the spacing scale keeps the 4 px rhythm", () => {
  for (const [k, v] of Object.entries(t.space)) {
    assert.equal(Number.parseInt(v, 10) % 4, 0, `space-${k} = ${v}`);
  }
});

test("dist/ is generated from tokens.json", () => {
  for (const [path, body] of Object.entries(outputs)) {
    const onDisk = readFileSync(new URL(`../${path}`, import.meta.url), "utf8").replace(/\r\n/g, "\n");
    assert.equal(onDisk, body, `${path} is stale: run \`npm run build\` in packages/tokens`);
  }
});

test("the generated CSS declares every token exactly once per block", () => {
  const css = outputs["dist/tokens.css"];
  const root = /^:root \{\n([\s\S]*?)\n\}/m.exec(css)[1];
  const names = [...root.matchAll(/--([\w-]+):/g)].map((m) => m[1]);
  assert.equal(new Set(names).size, names.length, "duplicate custom property in :root");
  for (const k of [...Object.keys(t.color.dark), ...Object.keys(t.color.terminal)]) {
    assert.ok(names.includes(k), `--${k} missing`);
  }
});

test("the report interface names exist (ADR 0001, section 4)", () => {
  for (const sev of ["critical", "high", "medium", "low", "info"]) {
    assert.equal(t.alias[`lp-sev-${sev}`], `var(--sev-${sev})`);
  }
  for (const theme of ["dark", "light"]) {
    for (const c of categories) assert.ok(t.color[theme][`lp-cat-${c}`], `${theme}: --lp-cat-${c} missing`);
  }
});
