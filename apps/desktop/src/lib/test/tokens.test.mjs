// SPDX-License-Identifier: AGPL-3.0-only
// The desktop's color tokens (src/app.css), measured in both themes: AA for every
// text color on every surface and on its own tint, the main button, the focus ring
// and field edges at 3:1, and the dark surfaces in even steps with no pure black.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const css = readFileSync(new URL("../../app.css", import.meta.url), "utf8");
function block(selector) {
  const i = css.indexOf(selector + " {");
  assert.ok(i >= 0, `theme block ${selector}`);
  const body = css.slice(i, css.indexOf("}", i));
  return Object.fromEntries([...body.matchAll(/--([a-z0-9-]+):\s*([^;]+);/g)].map((m) => [m[1], m[2].trim()]));
}
const themes = {
  light: block(':root, :root[data-theme="light"]'),
  dark: block(':root[data-theme="dark"]'),
};

const hex = (h) => {
  h = h.slice(1);
  if (h.length === 3) h = [...h].map((c) => c + c).join("");
  return [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16));
};
/** A token's color as RGB, an rgba() composited over `under`. */
function rgb(T, name, under = [0, 0, 0]) {
  const v = T[name];
  assert.ok(v, `--${name} is defined`);
  const ref = v.match(/^var\(--([a-z0-9-]+)\)$/);
  if (ref) return rgb(T, ref[1], under);
  if (v.startsWith("#")) return hex(v);
  const m = v.match(/^rgba\(([^)]+)\)$/);
  assert.ok(m, `--${name}: ${v} is a hex or rgba()`);
  const [r, g, b, a] = m[1].split(",").map(Number);
  return [r, g, b].map((x, i) => x * a + under[i] * (1 - a));
}
const lum = (c) => {
  const [r, g, b] = c.map((x) => ((x /= 255) <= 0.03928 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};
const ratio = (a, b) => {
  const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
};
const mix = (c, under, p) => c.map((x, i) => x * p + under[i] * (1 - p));

const surfaces = ["side", "bg", "bg-1", "bg-2", "bg-3", "bg-overlay"];
const texts = ["fg", "fg-2", "fg-3", "key-fg", "ok", "del", "danger", "sev-critical", "sev-high", "sev-medium", "sev-low", "sev-info"];
const tinted = ["ok", "danger", "sev-critical", "sev-high", "sev-medium", "sev-low", "sev-info"];

for (const [name, T] of Object.entries(themes)) {
  test(`${name}: every text color passes 4.5:1 on every surface`, () => {
    for (const t of texts)
      for (const s of surfaces) {
        const r = ratio(rgb(T, t), rgb(T, s));
        assert.ok(r >= 4.5, `--${t} on --${s}: ${r.toFixed(2)}`);
      }
  });

  test(`${name}: severity pills (color on its own tint) pass 4.5:1`, () => {
    const p = parseFloat(T.tint) / 100;
    for (const s of ["bg-1", "bg-2"])
      for (const t of tinted) {
        const under = rgb(T, s);
        const r = ratio(rgb(T, t), mix(rgb(T, t), under, p));
        assert.ok(r >= 4.5, `--${t} on its tint over --${s}: ${r.toFixed(2)}`);
      }
  });

  test(`${name}: the main button's text passes 4.5:1 at rest, hover and pressed`, () => {
    for (const k of ["key", "key-hover", "key-active"]) {
      const r = ratio(rgb(T, "key-ink"), rgb(T, k));
      assert.ok(r >= 4.5, `--key-ink on --${k}: ${r.toFixed(2)}`);
    }
  });

  test(`${name}: focus ring and field edges reach 3:1 (WCAG 1.4.11)`, () => {
    for (const s of surfaces) {
      const r = ratio(rgb(T, "focus"), rgb(T, s));
      assert.ok(r >= 3, `--focus on --${s}: ${r.toFixed(2)}`);
    }
    for (const s of ["bg", "bg-1", "bg-2"]) {
      const under = rgb(T, s);
      const r = ratio(rgb(T, "line-input", under), under);
      assert.ok(r >= 3, `--line-input on --${s}: ${r.toFixed(2)}`);
      // A checked box or switch is the accent fill on the panel.
      const k = ratio(rgb(T, "key"), under);
      assert.ok(k >= 3, `--key fill on --${s}: ${k.toFixed(2)}`);
    }
  });
}

test("dark: no pure black or white, surfaces rise in even steps", () => {
  const T = themes.dark;
  for (const s of surfaces) assert.notEqual(T[s].toLowerCase(), "#000000", `--${s} is not pure black`);
  assert.notEqual(T.fg.toLowerCase(), "#ffffff", "--fg is not pure white");
  const order = ["side", "bg", "bg-1", "bg-2", "bg-3"];
  for (let i = 1; i < order.length; i++) {
    const [a, b] = [rgb(T, order[i - 1]), rgb(T, order[i])];
    assert.ok(lum(b) > lum(a), `--${order[i]} is lighter than --${order[i - 1]}`);
    assert.ok(ratio(a, b) <= 1.15, `--${order[i - 1]} → --${order[i]} is a step, not a jump: ${ratio(a, b).toFixed(2)}`);
  }
  const overlay = lum(rgb(T, "bg-overlay"));
  assert.ok(overlay > lum(rgb(T, "bg-1")) && overlay < lum(rgb(T, "bg-3")), "--bg-overlay sits between the panel and the strongest fill");
});
