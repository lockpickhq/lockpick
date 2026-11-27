// Generates the Lockpick logo options as plain SVG files in public/brand/<option>/.
//
// Round 2, after studying the OpenCode, Cursor and OpenBot marks: each of those is one solid
// container shape (rectangle / hexagon / rounded square) with a single big inner feature, in one
// colour, so it survives 16 px. The options below follow that rule; none reuses their shapes' cuts.
// Symbols are drawn on a 24-unit grid. The wordmark is a heavy geometric lowercase drawn by hand
// (strokes, no font dependency), so the SVG renders the same everywhere.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const out = path.join(here, "../public/brand");

// --- wordmark "lockpick": stroke 3, x-height 4..14, ascender 0, descender 18
const S = 3;
const G = {
  l: { w: 3, d: `<path d="M1.5 0V14"/>` },
  o: { w: 10, d: `<circle cx="5" cy="9" r="3.5"/>` },
  c: { w: 9, d: `<path d="M7.68 6.75A3.5 3.5 0 1 0 7.68 11.25"/>` },
  k: { w: 9, d: `<path d="M1.5 0V14M8.6 4.4L2.6 9.6M4.6 8L8.9 14"/>` },
  p: { w: 10.5, d: `<path d="M1.5 4V18"/><circle cx="6" cy="9" r="3.5"/>` },
  i: { w: 3, d: `<path d="M1.5 5.5V14"/><rect x="0" y="0" width="3" height="3" stroke="none" fill="currentColor"/>` },
};
const GAP = 1.8;
const word = "lockpick";
let x = 0;
const placed = [...word].map((ch) => {
  const g = `<g transform="translate(${x.toFixed(2)} 0)">${G[ch].d}</g>`;
  x += G[ch].w + GAP;
  return g;
});
const WORD_W = +(x - GAP).toFixed(2);
const wordGlyphs = (x0 = 0) =>
  `<g fill="none" stroke="currentColor" stroke-width="${S}" stroke-linecap="butt" transform="translate(${x0} 0)"><clipPath id="wm-clip"><rect x="-1" y="0" width="${WORD_W + 2}" height="18"/></clipPath><g clip-path="url(#wm-clip)">${placed.join("")}</g></g>`;

// --- symbols, 24 grid, currentColor
const symbols = {
  keyway: {
    name: "Keyway",
    terminal: "▚ lockpick",
    inspired: "OpenCode: rectangle only, square corners, thick solid body.",
    note: "A solid block with the cut of a keyway through it: the stepped slot a key slides into. One big feature, all right angles, crisp on the pixel grid at 16 px.",
    svg: `<path fill="currentColor" fill-rule="evenodd" d="M1 0H23V24H1Z M7 4H13V11H17V20H11V13H7Z"/>`,
  },
  shear: {
    name: "Shear",
    terminal: "▟ lockpick",
    inspired: "OpenBot: a friendly rounded square, one simple gesture inside.",
    note: "A rounded block split at the shear line, with the top half slid over: the moment a lock gives. Reads at a glance and still works as a filled app icon.",
    svg: `<path fill="currentColor" d="M12 0H17A7 7 0 0 1 24 7V10.5H5V7A7 7 0 0 1 12 0Z M0 13.5H19V17A7 7 0 0 1 12 24H7A7 7 0 0 1 0 17Z"/>`,
  },
  keyround: {
    name: "Keyway, rounded",
    terminal: "▚ lockpick",
    inspired: "OpenBot's rounded container with the keyway cut from option 1.",
    note: "The same keyway in a rounded block: friendlier and closer to an app icon, at the cost of some of the hard terminal edge.",
    svg: `<path fill="currentColor" fill-rule="evenodd" d="M7 0H17A7 7 0 0 1 24 7V17A7 7 0 0 1 17 24H7A7 7 0 0 1 0 17V7A7 7 0 0 1 7 0Z M8 4H14V11H18V20H12V13H8Z"/>`,
  },
  openbox: {
    name: "Open box",
    terminal: "⬙ lockpick",
    inspired: "Cursor: an isometric solid, one face treated differently.",
    note: "An isometric box with its lid lifted off. The app you shipped, opened before an attacker opens it. The strongest silhouette, but the least about locks.",
    svg: `<path fill="currentColor" d="M12 0.5L21.5 6L12 11.5L2.5 6Z"/><path fill="currentColor" d="M2.5 10.5L11.4 15.65V24L2.5 18.85Z"/><path fill="currentColor" d="M21.5 10.5L12.6 15.65V24L21.5 18.85Z"/>`,
  },
};
const RECOMMENDED = "keyway";

const svg = (vb, body, extra = "") => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${vb}" ${extra}>${body}</svg>\n`;
const DARK = "#0b0b0b", LIGHT = "#f4f4f2";

fs.rmSync(out, { recursive: true, force: true });
for (const [id, s] of Object.entries(symbols)) {
  const dir = path.join(out, id);
  fs.mkdirSync(dir, { recursive: true });
  const w = (f, c) => fs.writeFileSync(path.join(dir, f), c);
  w("symbol.svg", svg("0 0 24 24", s.svg, `width="24" height="24" color="${DARK}"`));
  const inset = `<g transform="translate(5 5) scale(0.5833)">${s.svg}</g>`;
  w("tile-dark.svg", svg("0 0 24 24", `<rect width="24" height="24" rx="5" fill="${DARK}"/><g color="${LIGHT}">${inset}</g>`));
  w("tile-light.svg", svg("0 0 24 24", `<rect width="24" height="24" rx="5" fill="${LIGHT}"/><g color="${DARK}">${inset}</g>`));
  w("favicon.svg", svg("0 0 24 24", `<style>g{color:${DARK}}@media (prefers-color-scheme:dark){g{color:${LIGHT}}}</style><g>${s.svg}</g>`));
  // Lockup: symbol as tall as the ascender (14) + a little, baseline-aligned, then the wordmark.
  const lock = `<g transform="translate(0 -0.6) scale(0.6083)">${s.svg}</g>${wordGlyphs(20)}`;
  w("lockup.svg", svg(`0 -1 ${(20 + WORD_W).toFixed(1)} 20`, lock, `color="${DARK}"`));
}
fs.writeFileSync(path.join(out, "wordmark.svg"), svg(`0 -1 ${WORD_W} 20`, wordGlyphs(), `color="${DARK}"`));
fs.writeFileSync(
  path.join(out, "options.json"),
  JSON.stringify({ recommended: RECOMMENDED, options: Object.fromEntries(Object.entries(symbols).map(([k, v]) => [k, { name: v.name, terminal: v.terminal, inspired: v.inspired, note: v.note }])) }, null, 2) + "\n",
);
fs.copyFileSync(path.join(out, RECOMMENDED, "favicon.svg"), path.join(here, "../public/favicon.svg"));
console.log("logos ->", path.relative(process.cwd(), out));
