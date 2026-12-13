// Generates the Lockpick logo (Keyway) as SVG and PNG files in public/brand/ and public/.
//
// The Keyway mark: a rounded tile with the stepped slot a key slides into and one square pin, drawn
// on a 24-unit grid so it stays crisp at 16 px. Same family as the marks of OpenBot (a rounded tile
// with two openings), OpenCode (square, pixel-cut) and Cursor (one solid geometric shape). In a terminal it is written as ▚ (U+259A), which has the same shape.
// The wordmark is a heavy geometric lowercase drawn with strokes (no font dependency), so the SVG
// renders the same everywhere.
//
//   npm run build-logos        (needs the sharp dev dependency for the PNG icons)
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";

const here = path.dirname(fileURLToPath(import.meta.url));
const pub = path.join(here, "../public");
const out = path.join(pub, "brand");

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
let x = 0;
const placed = [..."lockpick"].map((ch) => {
  const g = `<g transform="translate(${x.toFixed(2)} 0)">${G[ch].d}</g>`;
  x += G[ch].w + GAP;
  return g;
});
const WORD_W = +(x - GAP).toFixed(2);
const wordGlyphs = (x0 = 0) =>
  `<g fill="none" stroke="currentColor" stroke-width="${S}" stroke-linecap="butt" transform="translate(${x0} 0)"><clipPath id="wm-clip"><rect x="-1" y="0" width="${WORD_W + 2}" height="18"/></clipPath><g clip-path="url(#wm-clip)">${placed.join("")}</g></g>`;

// --- the Keyway symbol, 24 grid
const SYMBOL = `<path fill="currentColor" fill-rule="evenodd" d="M6 0H18A6 6 0 0 1 24 6V18A6 6 0 0 1 18 24H6A6 6 0 0 1 0 18V6A6 6 0 0 1 6 0Z M6 4H12V11H16V20H10V13H6Z M15 4H19V8H15Z"/>`;
const LOCKUP_W = +(20 + WORD_W).toFixed(1);
const lockupBody = `<g transform="translate(0 -0.6) scale(0.6083)">${SYMBOL}</g>${wordGlyphs(20)}`;

const svg = (vb, body, extra = "") => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${vb}" ${extra}>${body}</svg>\n`;
const INK = "#0b0b0b", PAPER = "#f4f4f2";
// The app icon: the cuts in the ink colour on a paper-coloured tile (or the reverse).
const CUTS = `<path fill="currentColor" d="M6 4H12V11H16V20H10V13H6Z M15 4H19V8H15Z"/>`;
const tile = (bg, fg, rx = 6) =>
  svg("0 0 24 24", `<rect width="24" height="24" rx="${rx}" fill="${bg}"/><g color="${fg}">${CUTS}</g>`);

fs.rmSync(out, { recursive: true, force: true });
fs.mkdirSync(out, { recursive: true });
const w = (f, c) => fs.writeFileSync(path.join(out, f), c);

// currentColor versions (inline in HTML, follow the text colour)
w("symbol.svg", svg("0 0 24 24", SYMBOL, `width="24" height="24" color="${INK}"`));
w("lockup.svg", svg(`0 -1 ${LOCKUP_W} 20`, lockupBody, `color="${INK}"`));
w("wordmark.svg", svg(`0 -1 ${WORD_W} 20`, wordGlyphs(), `color="${INK}"`));
// fixed-colour versions (for <img>, README, other sites): -on-light = dark ink, -on-dark = light ink
for (const [name, color] of [["on-light", INK], ["on-dark", PAPER]]) {
  w(`symbol-${name}.svg`, svg("0 0 24 24", SYMBOL, `width="24" height="24" color="${color}"`));
  w(`lockup-${name}.svg`, svg(`0 -1 ${LOCKUP_W} 20`, lockupBody, `width="${LOCKUP_W * 10}" height="200" color="${color}"`));
}
w("tile-dark.svg", tile(INK, PAPER));
w("tile-light.svg", tile(PAPER, INK));

// Favicon: the bare symbol, following the browser's colour scheme.
const favicon = svg("0 0 24 24", `<style>g{color:${INK}}@media (prefers-color-scheme:dark){g{color:${PAPER}}}</style><g>${SYMBOL}</g>`);
fs.writeFileSync(path.join(pub, "favicon.svg"), favicon);

// PNG icons for places that don't take SVG (iOS home screen, Android, old browsers, link previews).
const png = (src, size, file) => sharp(Buffer.from(src), { density: 72 * (size / 24) }).resize(size, size).png().toFile(path.join(pub, file));
await png(tile(INK, PAPER, 0), 180, "apple-touch-icon.png");
await png(tile(INK, PAPER), 192, "icon-192.png");
await png(tile(INK, PAPER), 512, "icon-512.png");
await png(svg("0 0 24 24", SYMBOL, `color="${INK}"`).replace("<path", `<rect width="24" height="24" fill="${PAPER}"/><path`), 32, "favicon-32.png");
fs.writeFileSync(
  path.join(pub, "site.webmanifest"),
  JSON.stringify({ name: "Lockpick", short_name: "Lockpick", icons: [{ src: "/icon-192.png", sizes: "192x192", type: "image/png" }, { src: "/icon-512.png", sizes: "512x512", type: "image/png" }], theme_color: INK, background_color: INK, display: "standalone" }, null, 2) + "\n",
);
console.log("logo -> public/brand, icons -> public");
