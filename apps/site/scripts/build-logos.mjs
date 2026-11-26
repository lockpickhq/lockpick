// Generates the Lockpick logo options as plain SVG files in public/brand/<option>/.
// Symbols are drawn on a 16-unit grid so they stay crisp at 16 px; the wordmark is a
// monoline mono letterform drawn by hand (no font dependency, so it renders anywhere).
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const out = path.join(here, "../public/brand");

// --- wordmark: "lockpick", monoline, stroke 2, x-height 5..14, ascender 0, descender 18
const G = {
  l: `<path d="M0 1H3.5V13H7"/>`,
  o: `<rect x="1" y="6" width="5" height="7" rx="2.5"/>`,
  c: `<path d="M6.2 7.3A2.6 2.6 0 0 0 3.5 6A2.5 2.5 0 0 0 1 8.5V10.5A2.5 2.5 0 0 0 3.5 13A2.6 2.6 0 0 0 6.2 11.7"/>`,
  k: `<path d="M1 0V14M6.6 5.4L1.6 10.2M3.6 8.4L6.9 14"/>`,
  p: `<path d="M1 5V18"/><path d="M1 8.5A2.5 2.5 0 0 1 3.5 6A2.5 2.5 0 0 1 6 8.5V10.5A2.5 2.5 0 0 1 3.5 13A2.5 2.5 0 0 1 1 10.5"/>`,
  i: `<path d="M0 6H3.5V13H7"/><rect x="2.5" y="0.4" width="2" height="2" stroke="none" fill="currentColor"/>`,
};
const ADV = 8.6;
const word = "lockpick";
const WORD_W = word.length * ADV - 1.6;
const wordGlyphs = (x0 = 0, y0 = 0) =>
  `<g fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="miter" transform="translate(${x0} ${y0})">` +
  [...word].map((ch, i) => `<g transform="translate(${(i * ADV).toFixed(2)} 0)">${G[ch]}</g>`).join("") +
  `</g>`;

// --- symbols on a 16 grid, drawn in currentColor
const symbols = {
  // 1. The CLI already prints "⟟ lockpick" on every run: ring over a tack. Keyhole, pin and glyph at once.
  tack: {
    name: "Tack ⟟",
    terminal: "⟟ lockpick",
    note: "Derived from ⟟ (U+27DF), the mark the CLI already prints on every run. Reads as a keyhole and as a pin standing on the shear line.",
    svg: `<circle cx="8" cy="5.25" r="3.25" fill="none" stroke="currentColor" stroke-width="2"/><rect x="7" y="9.5" width="2" height="3" fill="currentColor"/><rect x="3" y="12.5" width="10" height="2" fill="currentColor"/>`,
  },
  // 2. Solid tile with a keyhole cut out (even-odd), the most literal option.
  keyhole: {
    name: "Keyhole tile",
    terminal: "▣ lockpick",
    note: "A solid square with a keyhole cut out of it. Strong at favicon size but the most literal of the four, and close to generic \"security\" icons.",
    svg: `<path fill="currentColor" fill-rule="evenodd" d="M1 1H15V15H1Z M7 8.29A2.5 2.5 0 1 1 9 8.29L10 12.5H6Z"/>`,
  },
  // 3. Key bitting / pin heights as a stepped profile.
  bitting: {
    name: "Bitting",
    terminal: "▆▃▇▄ lockpick",
    note: "The cut profile of a key: four pin heights as one stepped shape. Abstract, but at small sizes it reads as a bar chart.",
    svg: `<path fill="currentColor" d="M1 15V5H4.5V9H8V2H11.5V7H15V15Z"/>`,
  },
  // 4. Terminal block cursor inside brackets: "[█]".
  cursor: {
    name: "Bracket cursor [█]",
    terminal: "[█] lockpick",
    note: "A block cursor inside brackets: the CLI-first product. Clear in a terminal, but it doesn't say much about security.",
    svg: `<path fill="none" stroke="currentColor" stroke-width="2" d="M5 2H2V14H5M11 2H14V14H11"/><rect x="5.5" y="4.5" width="5" height="7" fill="currentColor"/>`,
  },
};

const svg = (vb, body, extra = "") =>
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${vb}" ${extra}>${body}</svg>\n`;

const DARK = "#0b0b0b", LIGHT = "#f4f4f2";
fs.rmSync(out, { recursive: true, force: true });
for (const [id, s] of Object.entries(symbols)) {
  const dir = path.join(out, id);
  fs.mkdirSync(dir, { recursive: true });
  const w = (f, c) => fs.writeFileSync(path.join(dir, f), c);
  w("symbol.svg", svg("0 0 16 16", s.svg, `width="16" height="16" color="${DARK}"`));
  // App tile / favicon: symbol inset on a square tile (square corners, like the rest of the identity).
  const inset = `<g transform="translate(2 2) scale(0.75)">${s.svg}</g>`;
  w("tile-dark.svg", svg("0 0 16 16", `<rect width="16" height="16" fill="${DARK}"/><g color="${LIGHT}">${inset}</g>`));
  w("tile-light.svg", svg("0 0 16 16", `<rect width="16" height="16" fill="${LIGHT}"/><g color="${DARK}">${inset}</g>`));
  w("favicon.svg", svg("0 0 16 16",
    `<style>g{color:${DARK}}@media (prefers-color-scheme:dark){g{color:${LIGHT}}}</style><g>${s.svg}</g>`));
  // Lockup: symbol at x-height+ascender size, then the wordmark. Wordmark is 18 units tall incl. descender.
  const lock = `<g transform="translate(0 -0.5) scale(0.9375)">${s.svg}</g>${wordGlyphs(22, 0)}`;
  w("lockup.svg", svg(`0 0 ${(22 + WORD_W).toFixed(1)} 18`, lock, `color="${DARK}"`));
}
fs.writeFileSync(path.join(out, "wordmark.svg"), svg(`0 0 ${WORD_W.toFixed(1)} 18`, wordGlyphs(), `color="${DARK}"`));
fs.writeFileSync(
  path.join(out, "options.json"),
  JSON.stringify(Object.fromEntries(Object.entries(symbols).map(([k, v]) => [k, { name: v.name, terminal: v.terminal, note: v.note }])), null, 2) + "\n",
);
// The recommended option also becomes the site favicon.
fs.copyFileSync(path.join(out, "tack/favicon.svg"), path.join(here, "../public/favicon.svg"));
console.log("logos ->", path.relative(process.cwd(), out));
