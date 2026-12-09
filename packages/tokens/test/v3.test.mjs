// SPDX-License-Identifier: AGPL-3.0-only
// The rules of the v3 system "Claro" (tokens-v3.json): WCAG AA in both themes (light
// first), including text over the sky and severity variants that work on white; the
// brand color kept apart from severity; rounded corners of 12 to 16 px on cards and
// windows (the v2 square rule, reversed on purpose); and a CLI palette whose truecolor
// and xterm-256 values both pass AA on dark and light terminals.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { strip, outputs } from "../scripts/build.mjs";

const t = strip(JSON.parse(readFileSync(new URL("../tokens-v3.json", import.meta.url), "utf8")));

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
const texts = ["fg", "fg-2", "fg-3", "key", "key-2", "ok", "del", ...severities.map((s) => `sev-${s}`), ...categories.map((c) => `lp-cat-${c}`)];

for (const theme of ["light", "dark"]) {
  const c = t.color[theme];
  test(`v3 ${theme}: every text color passes AA on every surface`, () => {
    for (const s of surfaces) {
      for (const fg of texts) {
        const r = contrast(rgb(c[fg]), rgb(c[s]));
        assert.ok(r >= AA, `${theme} ${fg} on ${s}: ${r.toFixed(2)}:1`);
      }
    }
  });
  test(`v3 ${theme}: tinted backgrounds keep their text AA`, () => {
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
  test(`v3 ${theme}: headline and lead text pass AA over every stop of the sky`, () => {
    for (const stop of ["sky-top", "sky-mid", "sky-bottom"]) {
      for (const fg of ["fg", "fg-2", "key"]) {
        const r = contrast(rgb(c[fg]), rgb(c[stop]));
        assert.ok(r >= AA, `${theme} ${fg} on ${stop}: ${r.toFixed(2)}:1`);
      }
      // A cloud never lowers the contrast below AA either.
      const r = contrast(rgb(c["fg-2"]), over(c.cloud, c[stop]));
      assert.ok(r >= AA, `${theme} fg-2 on a cloud over ${stop}: ${r.toFixed(2)}:1`);
    }
  });
  test(`v3 ${theme}: text on the key color (primary button) passes AA`, () => {
    for (const k of ["key", "key-2"]) {
      const r = contrast(rgb(c["key-ink"]), rgb(c[k]));
      assert.ok(r >= AA, `key-ink on ${k}: ${r.toFixed(2)}:1`);
    }
  });
  test(`v3 ${theme}: the brand color is not a severity color`, () => {
    for (const sev of severities) assert.notEqual(c.key.toLowerCase(), c[`sev-${sev}`].toLowerCase(), `key = sev-${sev}`);
  });
  test(`v3 ${theme}: severities stay distinct from each other`, () => {
    const all = severities.map((s) => c[`sev-${s}`].toLowerCase());
    assert.equal(new Set(all).size, all.length, all.join(" "));
  });
}

test("v3: the light red is the darker variant (the v2 dark red fails on white)", () => {
  assert.ok(contrast(rgb("#ff6b61"), rgb("#ffffff")) < AA, "premise: the old red fails on white");
  assert.ok(contrast(rgb(t.color.light["sev-critical"]), rgb("#ffffff")) >= AA);
});

test("v3: both themes define the same names", () => {
  assert.deepEqual(Object.keys(t.color.light).sort(), Object.keys(t.color.dark).sort());
});

test("v3: terminal block colors pass AA on the terminal background", () => {
  const term = t.color.terminal;
  for (const k of Object.keys(term).filter((k) => !["t-bg", "t-line"].includes(k))) {
    const r = contrast(rgb(term[k]), rgb(term["t-bg"]));
    assert.ok(r >= AA, `${k}: ${r.toFixed(2)}:1`);
  }
});

test("v3: corners are round: 12 to 16 px on cards and windows, smaller on controls", () => {
  const px = (k) => Number.parseInt(t.radius[k], 10);
  for (const k of ["card", "window"]) assert.ok(px(k) >= 12 && px(k) <= 16, `${k} = ${t.radius[k]}`);
  assert.ok(px("control") > 0 && px("control") < px("card"), `control = ${t.radius.control}`);
  assert.ok(!("none" in t.radius) && !("notch" in t.radius), "v2 square corners or notch left over");
});

test("v3: the sky is the only gradient, and it uses the sky tokens", () => {
  assert.deepEqual(Object.keys(t.gradient), ["sky"]);
  for (const stop of ["sky-top", "sky-mid", "sky-bottom"]) assert.ok(t.gradient.sky.includes(`var(--${stop})`), stop);
  for (const theme of ["light", "dark"]) {
    for (const [k, v] of Object.entries(t.color[theme])) assert.ok(!/gradient/.test(v), `${theme} ${k} is a gradient`);
  }
});

test("v3: shadows are soft (no hard edge, low alpha) in light", () => {
  for (const k of ["shadow-sm", "shadow", "shadow-lg"]) {
    const v = t.color.light[k];
    for (const [, a] of v.matchAll(/rgba\([^)]*,\s*([\d.]+)\)/g)) assert.ok(Number(a) <= 0.25, `${k}: alpha ${a}`);
  }
});

test("v3: type scale is sans for reading, mono only as a fallback list for code", () => {
  assert.match(t.font.sans, /^"Geist Variable"/);
  assert.match(t.font.mono, /^"Geist Mono Variable"/);
  const px = Object.entries(t.type).filter(([, v]) => /^\d+px$/.test(v));
  for (const [k, v] of px) assert.ok(parseInt(v, 10) >= 12, `${k} below 12 px`);
});

test("v3: spacing and grid keep the 4 px rhythm", () => {
  for (const [k, v] of Object.entries({ ...t.space, ...t.grid })) {
    if (!v.endsWith("px")) continue;
    assert.equal(Number.parseInt(v, 10) % 4, 0, `${k} = ${v}`);
  }
});

test("v3: motion is short and never bounces", () => {
  for (const [k, v] of Object.entries(t.motion)) {
    if (k.startsWith("duration")) {
      const ms = Number(/^(\d+)ms$/.exec(v)?.[1]);
      assert.ok(ms > 0 && ms <= 250, `${k} = ${v}`);
    }
    const m = /^cubic-bezier\(([^)]+)\)$/.exec(v);
    if (m) for (const p of m[1].split(",").map(Number)) assert.ok(p >= 0 && p <= 1, `${k}: ${v}`);
  }
});

test("ansi v3: every 256 index renders as the hex we test", () => {
  for (const [role, r] of Object.entries(t.ansi.roles)) {
    assert.equal(xterm(r.dark), r["hex-dark"], `${role} dark (${r.dark})`);
    assert.equal(xterm(r.light), r["hex-light"], `${role} light (${r.light})`);
    assert.ok(Number.isInteger(r.basic) && r.basic >= 0 && r.basic <= 15, `${role} basic`);
  }
});

test("ansi v3: truecolor and 256 both pass on a dark and on a light terminal", () => {
  for (const [role, r] of Object.entries(t.ansi.roles)) {
    // Borders are not text: WCAG 1.4.11 asks 3:1 for them.
    const min = r.decorative ? 3 : AA;
    const cases = [
      ["true-dark", t.ansi["bg-dark"]],
      ["true-light", t.ansi["bg-light"]],
      ["hex-dark", t.ansi["xterm-bg-dark"]],
      ["hex-light", t.ansi["bg-light"]],
    ];
    for (const [k, bg] of cases) {
      const ratio = contrast(rgb(r[k]), rgb(bg));
      assert.ok(ratio >= min, `${role} ${k} on ${bg}: ${ratio.toFixed(2)}:1`);
    }
  }
});

test("ansi v3: the site's terminal block uses the CLI's truecolor dark palette", () => {
  const term = t.color.terminal;
  const r = t.ansi.roles;
  assert.equal(term["t-bg"], t.ansi["bg-dark"]);
  for (const [k, role] of [["t-fg", "fg"], ["t-dim", "dim"], ["t-key", "key"], ["t-r", "critical"], ["t-o", "high"], ["t-y", "medium"], ["t-b", "info"], ["t-m", "low"], ["t-g", "ok"]]) {
    assert.equal(term[k], r[role]["true-dark"], `${k} vs ansi ${role}`);
  }
});

test("ansi v3: truecolor light severities match the app's light theme", () => {
  for (const s of severities) assert.equal(t.ansi.roles[s]["true-light"], t.color.light[`sev-${s}`], s);
  for (const s of severities) assert.equal(t.ansi.roles[s]["true-dark"], t.color.dark[`sev-${s}`], s);
});

test("ansi v3: severity glyphs are distinct, box corners have an ASCII fallback", () => {
  const g = t.ansi.glyphs;
  for (const set of ["utf8", "ascii"]) {
    const marks = severities.map((s) => g[s][set]);
    assert.equal(new Set(marks).size, marks.length, `${set}: ${marks.join(" ")}`);
  }
  for (const k of Object.keys(g)) assert.ok(/^[\x20-\x7e]$/.test(g[k].ascii), `${k} ascii`);
  assert.equal(g["box-tl"].utf8, "╭");
});

test("v3: dist/ is generated from tokens-v3.json", () => {
  for (const path of ["dist/v3.css", "dist/v3.js", "dist/v3.d.ts", "dist/ansi-v3.json"]) {
    const onDisk = readFileSync(new URL(`../${path}`, import.meta.url), "utf8").replace(/\r\n/g, "\n");
    assert.equal(onDisk, outputs[path], `${path} is stale: run \`npm run build\` in packages/tokens`);
  }
});

test("v3: light is the default and dark follows the system", () => {
  const css = outputs["dist/v3.css"];
  const root = css.slice(0, css.indexOf("}"));
  assert.ok(root.includes(`--bg: ${t.color.light.bg};`) && root.includes("color-scheme: light;"));
  assert.ok(css.includes("@media (prefers-color-scheme: dark)"));
  assert.ok(css.includes(':root[data-theme="dark"]'));
  for (const s of severities) assert.ok(css.includes(`--lp-sev-${s}: var(--sev-${s});`), `--lp-sev-${s}`);
  for (const c of categories) assert.ok(css.includes(`--lp-cat-${c}:`), `--lp-cat-${c}`);
});
