// The app picture on the home page: the attack paths screen with the orders table
// path selected, light theme, 1200x800. To swap it, pass the folder that holds the
// new captures: `npm run build-app-shot -- <folder>` (files named
// site-caminho-pedidos-{en,pt}-light-1200.png). Without a folder it rebuilds from
// src/assets/app-shot/{en,pt}.png. Then check the alt text and caption (i18n-landing.ts).
import fs from "node:fs";
import path from "node:path";
import sharp from "sharp";

// The phone gets the column with the path, at a readable size. In pixels of the screenshot.
const phone = { left: 574, top: 158, width: 568, height: 366 };

const from = process.argv[2];
const size = {};
for (const lang of ["en", "pt"]) {
  const src = `src/assets/app-shot/${lang}.png`;
  if (from) fs.copyFileSync(path.resolve(from, `site-caminho-pedidos-${lang}-light-1200.png`), src);
  const full = await sharp(src).webp({ quality: 90 }).toFile(`public/landing/app.${lang}.webp`);
  if (full.width !== 1200 || full.height !== 800) throw new Error(`build-app-shot: ${src} is ${full.width}x${full.height}, the phone crop expects 1200x800`);
  await sharp(src).extract(phone).webp({ quality: 90 }).toFile(`public/landing/app.${lang}.phone.webp`);
  size[lang] = { width: full.width, height: full.height, phoneWidth: phone.width, phoneHeight: phone.height };
}
fs.writeFileSync("src/data/app-shot.json", JSON.stringify(size, null, 2) + "\n");
