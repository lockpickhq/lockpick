// The app picture on the home page: the attack paths screen with the orders table
// path selected, 1200x800, light and dark. To swap it, pass the folder that holds
// the new captures: `npm run build-app-shot -- <folder>` (files named
// site-caminho-pedidos-{en,pt}-{light,dark}-1200.png). Without a folder it
// rebuilds from src/assets/app-shot/. Then check the alt text and caption.
import fs from "node:fs";
import path from "node:path";
import sharp from "sharp";

// Both in pixels of the screenshot. The sidebar and title bar stay out: the
// sidebar lists the capture machine's temporary folders as recent projects.
const screen = { left: 248, top: 56, width: 928, height: 744 };
// The phone gets only the column with the path, at a readable size.
const phone = { left: 574, top: 158, width: 568, height: 366 };

const from = process.argv[2];
for (const lang of ["en", "pt"]) {
  for (const theme of ["light", "dark"]) {
    const name = theme === "dark" ? `${lang}.dark` : lang;
    const src = `src/assets/app-shot/${name}.png`;
    if (from) fs.copyFileSync(path.resolve(from, `site-caminho-pedidos-${lang}-${theme}-1200.png`), src);
    const { width, height } = await sharp(src).metadata();
    if (width !== 1200 || height !== 800) throw new Error(`build-app-shot: ${src} is ${width}x${height}, the crops expect 1200x800`);
    await sharp(src).extract(screen).webp({ quality: 90 }).toFile(`public/landing/app.${name}.webp`);
    await sharp(src).extract(phone).webp({ quality: 90 }).toFile(`public/landing/app.${name}.phone.webp`);
  }
}
const size = { width: screen.width, height: screen.height, phoneWidth: phone.width, phoneHeight: phone.height };
fs.writeFileSync("src/data/app-shot.json", JSON.stringify(size, null, 2) + "\n");
