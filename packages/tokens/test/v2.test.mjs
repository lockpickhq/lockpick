// SPDX-License-Identifier: AGPL-3.0-only
// The rules of the v2 system (tokens-v2.json), checked the same way as v1: WCAG AA in
// both themes, the brand color kept apart from severity, three type sizes, square
// corners plus the notch, and an ANSI palette whose xterm indexes really render as the
// hex values we test, with AA on a dark and on a light terminal.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { strip, outputs } from "../scripts/build.mjs";

const t = strip(JSON.parse(readFileSync(new URL("../tokens-v2.json", import.meta.url), "utf8")));

function rgb(c) {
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
  const [r, g, b, a] = rgb(top);
  const [R, G, B] = rgb(under);
  return [r * a + R * (1 - a), g * a + G * (1 - a), b * a + B * (1 - a), 1];
}
function luminance([r, g, b]) {
  const lin = (v) => ((v /= 255) <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
  return 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b);
}
function contrast(a, b) {
  const [x, y] = [luminance(a), luminance(b)];
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
}
const hex = ([r, g, b]) => `#${[r, g, b].map((v) => v.toString(16).padStart(2, "0")).join("")}`;
/** What an xterm-256 index renders as (16..255; the 0..15 block depends on the terminal's theme). */
function xterm(i) {
  if (i >= 232) {
    const v = 8 + 10 * (i - 232);
    return hex([v, v, v]);
  }
  const levels = [0, 95, 135, 175, 215, 255];
  const n = i - 16;
  return hex([levels[Math.floor(n / 36)], levels[Math.floor(n / 6) % 6], levels[n % 6]]);
}

const AA = 4.5;
const surfaces = ["bg", "bg-1", "bg-2", "bg-3"];
const severities = ["critical", "high", "medium", "low", "info"];
const categories = ["data", "secrets", "auth", "payments", "dependencies", "config", "ai-cost", "privacy", "other"];
const texts = ["fg", "fg-2", "fg-3", "key", "ok", "del", ...severities.map((s) => `sev-${s}`), ...categories.map((c) => `lp-cat-${c}`)];

for (const theme of ["dark", "light"]) {
  const c = t.color[theme];
  test(`v2 ${theme}: every text color passes AA on every surface`, () => {
    for (const s of surfaces) {
      for (const fg of texts) {
        const r = contrast(rgb(c[fg]), rgb(c[s]));
        assert.ok(r >= AA, `${theme} ${fg} on ${s}: ${r.toFixed(2)}:1`);
      }
    }
  });
  test(`v2 ${theme}: tinted backgrounds keep their text AA`, () => {
    for (const s of surfaces) {
      for (const [fg, tint] of [["ok", "ok-bg"], ["add", "add-bg"], ["del", "del-bg"], ["key", "key-bg"], ["fg", "key-bg"]]) {
        const r = contrast(rgb(c[fg]), over(c[tint], c[s]));
        assert.ok(r >= AA, `${theme} ${fg} on ${tint} over ${s}: ${r.toFixed(2)}:1`);
      }
      for (const sev of severities) {
        const tinted = over(`rgba(${rgb(c[`sev-${sev}`]).slice(0, 3).join(", ")}, 0.10)`, c[s]);
        const r = contrast(rgb(c[`sev-${sev}`]), tinted);
        assert.ok(r >= AA, `${theme} sev-${sev} on its 10% tint over ${s}: ${r.toFixed(2)}:1`);
      }
    }
  });
  test(`v2 ${theme}: text on the key color (primary button) passes AA`, () => {
    const r = contrast(rgb(c["key-ink"]), rgb(c.key));
    assert.ok(r >= AA, `key-ink on key: ${r.toFixed(2)}:1`);
  });
  test(`v2 ${theme}: the brand color is not a severity color`, () => {
    for (const sev of severities) assert.notEqual(c.key.toLowerCase(), c[`sev-${sev}`].toLowerCase(), `key = sev-${sev}`);
  });
}

test("v2: both themes define the same names", () => {
  assert.deepEqual(Object.keys(t.color.light).sort(), Object.keys(t.color.dark).sort());
});

test("v2: terminal block colors pass AA on the terminal background", () => {
  const term = t.color.terminal;
  for (const k of Object.keys(term).filter((k) => !["t-bg", "t-line"].includes(k))) {
    const r = contrast(rgb(term[k]), rgb(term["t-bg"]));
    assert.ok(r >= AA, `${k}: ${r.toFixed(2)}:1`);
  }
});

test("v2: three main type sizes, plus the label", () => {
  const px = Object.entries(t.type).filter(([, v]) => /^\d+px$/.test(v));
  assert.deepEqual(px.map(([k]) => k).sort(), ["body", "display", "label", "title"]);
  assert.ok(parseInt(t.type.label, 10) >= 11, "label below 11 px");
});

test("v2: corners are square, and the notch stays on the 2 px grid", () => {
  assert.deepEqual(Object.keys(t.radius).sort(), ["none", "notch"]);
  assert.equal(t.radius.none, "0");
  assert.equal(parseInt(t.radius.notch, 10) % 2, 0);
});

test("v2: spacing and grid keep the 4 px rhythm", () => {
  for (const [k, v] of Object.entries({ ...t.space, ...t.grid })) {
    if (!v.endsWith("px")) continue;
    assert.equal(Number.parseInt(v, 10) % 4, 0, `${k} = ${v}`);
  }
});

test("v2: motion is short and never bounces", () => {
  for (const [k, v] of Object.entries(t.motion)) {
    if (k.startsWith("duration")) {
      const ms = Number(/^(\d+)ms$/.exec(v)?.[1]);
      assert.ok(ms > 0 && ms <= 250, `${k} = ${v}`);
    }
    const m = /^cubic-bezier\(([^)]+)\)$/.exec(v);
    if (m) for (const p of m[1].split(",").map(Number)) assert.ok(p >= 0 && p <= 1, `${k}: ${v}`);
  }
});

test("ansi: every index renders as the hex we test", () => {
  for (const [role, r] of Object.entries(t.ansi.roles)) {
    assert.equal(xterm(r.dark), r["hex-dark"], `${role} dark (${r.dark})`);
    assert.equal(xterm(r.light), r["hex-light"], `${role} light (${r.light})`);
    assert.ok(Number.isInteger(r.basic) && r.basic >= 0 && r.basic <= 15, `${role} basic`);
  }
});

test("ansi: every role passes AA on a dark and on a light terminal", () => {
  for (const [role, r] of Object.entries(t.ansi.roles)) {
    const d = contrast(rgb(r["hex-dark"]), rgb(t.ansi["bg-dark"]));
    const l = contrast(rgb(r["hex-light"]), rgb(t.ansi["bg-light"]));
    assert.ok(d >= AA, `${role} on a dark terminal: ${d.toFixed(2)}:1`);
    assert.ok(l >= AA, `${role} on a light terminal: ${l.toFixed(2)}:1`);
  }
});

test("ansi: the terminal block on the site uses the same colors as the CLI", () => {
  const term = t.color.terminal;
  const r = t.ansi.roles;
  assert.equal(term["t-bg"], t.ansi["bg-dark"]);
  for (const [k, role] of [["t-fg", "fg"], ["t-dim", "dim"], ["t-key", "key"], ["t-r", "critical"], ["t-o", "high"], ["t-y", "medium"], ["t-b", "info"], ["t-m", "low"], ["t-g", "ok"]]) {
    assert.equal(term[k], r[role]["hex-dark"], `${k} vs ansi ${role}`);
  }
});

test("ansi: severities have distinct glyphs, in UTF-8 and in ASCII", () => {
  const g = t.ansi.glyphs;
  for (const set of ["utf8", "ascii"]) {
    const marks = severities.map((s) => g[s][set]);
    assert.equal(new Set(marks).size, marks.length, `${set}: ${marks.join(" ")}`);
  }
  for (const s of severities) assert.ok(/^[\x20-\x7e]$/.test(g[s].ascii), `${s} ascii`);
});

test("v2: dist/ is generated from tokens-v2.json", () => {
  for (const path of ["dist/v2.css", "dist/v2.js", "dist/v2.d.ts", "dist/ansi.json"]) {
    const onDisk = readFileSync(new URL(`../${path}`, import.meta.url), "utf8").replace(/\r\n/g, "\n");
    assert.equal(onDisk, outputs[path], `${path} is stale: run \`npm run build\` in packages/tokens`);
  }
});

test("v2: the report interface names exist (ADR 0001, section 4)", () => {
  const css = outputs["dist/v2.css"];
  for (const s of severities) assert.ok(css.includes(`--lp-sev-${s}: var(--sev-${s});`), `--lp-sev-${s}`);
  for (const c of categories) assert.ok(css.includes(`--lp-cat-${c}:`), `--lp-cat-${c}`);
});
