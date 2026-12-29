// Generates the Lockpick logo (the cut L) as SVG and PNG files in public/brand/ and public/.
//
// The owner's choice of 2026-12-29: an L cut on the diagonal, two separate pieces on a 24-unit
// grid, and the name "Lockpick" in Hanken Grotesk 700 converted to curves (SIL OFL 1.1), so no
// font is needed to draw it. Don't redraw, round, colour or join the pieces.
//
//   npm run build-logos        (needs the sharp dev dependency for the PNG icons)
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";

const here = path.dirname(fileURLToPath(import.meta.url));
const pub = path.join(here, "../public");
const out = path.join(pub, "brand");

// --- the symbol, 24 grid
const MARK = "M1 1H8.8V15.2L1 23Z M4.6 23L12.4 15.2H23V23Z";
const SYMBOL = `<path fill="currentColor" d="${MARK}"/>`;

// --- the name, in curves: baseline at y=0, x from 0 to 95.63, y from -17.2 to 5.03
const NAME = "M0.00 0.00V-17.20H3.19V-2.85H10.51V0.00Z M17.51 0.24Q15.74 0.24 14.36 -0.57Q12.97 -1.39 12.17 -2.83Q11.38 -4.27 11.38 -6.10Q11.38 -7.94 12.17 -9.36Q12.96 -10.79 14.35 -11.60Q15.73 -12.41 17.51 -12.41Q19.28 -12.41 20.65 -11.60Q22.02 -10.79 22.82 -9.36Q23.61 -7.93 23.61 -6.10Q23.61 -4.27 22.82 -2.84Q22.03 -1.40 20.65 -0.58Q19.27 0.24 17.51 0.24ZM17.51 -2.45Q18.46 -2.45 19.14 -2.89Q19.82 -3.33 20.18 -4.15Q20.54 -4.97 20.54 -6.10Q20.54 -7.25 20.18 -8.05Q19.82 -8.86 19.14 -9.29Q18.46 -9.72 17.51 -9.72Q16.54 -9.72 15.86 -9.29Q15.17 -8.85 14.81 -8.05Q14.44 -7.25 14.44 -6.10Q14.44 -4.97 14.81 -4.15Q15.17 -3.33 15.86 -2.89Q16.54 -2.45 17.51 -2.45Z M31.06 0.24Q29.59 0.24 28.48 -0.28Q27.37 -0.80 26.63 -1.70Q25.88 -2.60 25.51 -3.74Q25.14 -4.87 25.14 -6.10Q25.14 -7.31 25.51 -8.44Q25.88 -9.58 26.63 -10.47Q27.37 -11.36 28.48 -11.88Q29.59 -12.41 31.06 -12.41Q32.91 -12.41 34.27 -11.52Q35.63 -10.64 36.30 -8.82L33.62 -7.77Q33.33 -8.64 32.72 -9.19Q32.11 -9.75 31.06 -9.75Q30.06 -9.75 29.43 -9.22Q28.79 -8.69 28.50 -7.85Q28.21 -7.02 28.21 -6.10Q28.21 -5.17 28.50 -4.33Q28.79 -3.48 29.43 -2.95Q30.06 -2.43 31.06 -2.43Q32.11 -2.43 32.72 -2.98Q33.33 -3.52 33.62 -4.41L36.30 -3.35Q35.63 -1.53 34.27 -0.65Q32.91 0.24 31.06 0.24Z M46.47 0.00 42.96 -5.56 41.05 -3.42V-7.26L45.71 -12.17H49.61L45.20 -7.62L50.12 0.00ZM38.24 0.00V-17.20H41.32V0.00Z M51.71 5.03V-12.17H54.76V-8.91L54.03 -8.65Q54.36 -10.11 55.00 -10.92Q55.64 -11.74 56.49 -12.07Q57.34 -12.41 58.24 -12.41Q59.85 -12.41 61.02 -11.58Q62.18 -10.75 62.81 -9.32Q63.43 -7.89 63.43 -6.07Q63.43 -4.10 62.74 -2.68Q62.04 -1.26 60.86 -0.51Q59.69 0.24 58.24 0.24Q57.28 0.24 56.42 -0.15Q55.55 -0.54 54.95 -1.34Q54.35 -2.15 54.12 -3.39L54.76 -3.29V5.03ZM57.41 -2.56Q58.31 -2.56 58.97 -2.99Q59.63 -3.42 59.99 -4.21Q60.36 -5.01 60.36 -6.07Q60.36 -7.15 59.99 -7.94Q59.63 -8.74 58.97 -9.17Q58.31 -9.59 57.41 -9.59Q56.52 -9.59 55.86 -9.16Q55.20 -8.72 54.84 -7.93Q54.48 -7.15 54.48 -6.07Q54.48 -5.01 54.84 -4.22Q55.20 -3.44 55.86 -3.00Q56.52 -2.56 57.41 -2.56Z M65.50 0.00V-12.17H68.57V0.00ZM65.41 -14.05V-17.20H68.67V-14.05Z M76.58 0.24Q75.10 0.24 73.99 -0.28Q72.88 -0.80 72.14 -1.70Q71.39 -2.60 71.02 -3.74Q70.65 -4.87 70.65 -6.10Q70.65 -7.31 71.02 -8.44Q71.39 -9.58 72.14 -10.47Q72.88 -11.36 73.99 -11.88Q75.10 -12.41 76.58 -12.41Q78.42 -12.41 79.78 -11.52Q81.15 -10.64 81.81 -8.82L79.13 -7.77Q78.84 -8.64 78.23 -9.19Q77.62 -9.75 76.58 -9.75Q75.57 -9.75 74.94 -9.22Q74.31 -8.69 74.01 -7.85Q73.72 -7.02 73.72 -6.10Q73.72 -5.17 74.01 -4.33Q74.31 -3.48 74.94 -2.95Q75.57 -2.43 76.58 -2.43Q77.62 -2.43 78.23 -2.98Q78.84 -3.52 79.13 -4.41L81.81 -3.35Q81.15 -1.53 79.78 -0.65Q78.42 0.24 76.58 0.24Z M91.98 0.00 88.47 -5.56 86.57 -3.42V-7.26L91.22 -12.17H95.12L90.71 -7.62L95.63 0.00ZM83.75 0.00V-17.20H86.83V0.00Z";
const WORD_W = 95.63;
const wordmark = `<path fill="currentColor" d="${NAME}"/>`;
const LOCKUP_W = 127.13;
const lockupBody = `<g transform="translate(0 1)">${SYMBOL}<path transform="translate(31.5 20.6)" fill="currentColor" d="${NAME}"/></g>`;

const svg = (vb, body, extra = "") => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${vb}" ${extra}>${body}</svg>\n`;
const INK = "#0b0b0b", PAPER = "#f4f4f2";
// The app icon: the mark in the ink colour on a paper-coloured tile (or the reverse), scaled
// around the centre so it has room. The mark itself is never changed.
const tile = (bg, fg, rx = 6) =>
  svg("0 0 24 24", `<rect width="24" height="24" rx="${rx}" fill="${bg}"/><g color="${fg}" transform="translate(4.2 4.2) scale(0.65)">${SYMBOL}</g>`);

fs.rmSync(out, { recursive: true, force: true });
fs.mkdirSync(out, { recursive: true });
const w = (f, c) => fs.writeFileSync(path.join(out, f), c);

// currentColor versions (inline in HTML, follow the text colour)
w("symbol.svg", svg("0 0 24 24", SYMBOL, `width="24" height="24" color="${INK}"`));
w("lockup.svg", svg(`0 0 ${LOCKUP_W} 28`, lockupBody, `color="${INK}"`));
w("wordmark.svg", svg(`0 -17.2 ${WORD_W} 22.23`, wordmark, `color="${INK}"`));
// fixed-colour versions (for <img>, README, other sites): -on-light = dark ink, -on-dark = light ink
for (const [name, color] of [["on-light", INK], ["on-dark", PAPER]]) {
  w(`symbol-${name}.svg`, svg("0 0 24 24", SYMBOL, `width="24" height="24" color="${color}"`));
  w(`lockup-${name}.svg`, svg(`0 0 ${LOCKUP_W} 28`, lockupBody, `width="${LOCKUP_W * 10}" height="280" color="${color}"`));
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
