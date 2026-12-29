// The app picture on the home page. To swap it: put the new screenshots in
// src/assets/app-shot/ and run `npm run build-app-shot`. With paths.en.png and
// paths.pt.png there (the attack paths screen) they are used; otherwise en.png and
// pt.png (the overview). Then check the alt text and caption (i18n-landing.ts).
import fs from "node:fs";
import sharp from "sharp";

// The phone gets a part of the window at a readable size: the title bar and,
// under it, the grade with its headline. In pixels of the source screenshot.
const phone = {
  en: [{ left: 0, top: 0, width: 360, height: 40 }, { left: 232, top: 132, width: 446, height: 162 }],
  pt: [{ left: 0, top: 0, width: 360, height: 40 }, { left: 232, top: 132, width: 446, height: 162 }],
};

// Attack paths screen: the phone gets the column with the orders path, by window width.
const paths = {
  960: { left: 545, top: 150, width: 400, height: 400 },
  1028: { left: 540, top: 150, width: 454, height: 365 },
};

const dir = "src/assets/app-shot";
const kind = ["en", "pt"].every((l) => fs.existsSync(`${dir}/paths.${l}.png`)) ? "paths" : "overview";
const size = { kind };
for (const lang of ["en", "pt"]) {
  const src = `${dir}/${kind === "paths" ? "paths." : ""}${lang}.png`;
  const full = await sharp(src).webp({ quality: 90 }).toFile(`public/landing/app.${lang}.webp`);
  if (kind === "paths") {
    const crop = paths[full.width];
    if (!crop) throw new Error(`build-app-shot: no phone crop for a ${full.width}px wide window`);
    await sharp(src).extract(crop).webp({ quality: 90 }).toFile(`public/landing/app.${lang}.phone.webp`);
    size[lang] = { width: full.width, height: full.height, phoneWidth: crop.width, phoneHeight: crop.height };
    continue;
  }
  const [bar, main] = phone[lang];
  // The rest of the title bar is its own empty colour, not a half-cut search box.
  const [r, g, b] = await sharp(src).extract({ left: bar.width - 1, top: 4, width: 1, height: 1 }).removeAlpha().raw().toBuffer();
  const parts = [
    { input: await sharp({ create: { width: main.width, height: bar.height, channels: 3, background: { r, g, b } } }).png().toBuffer(), left: 0, top: 0 },
    { input: await sharp(src).extract(bar).png().toBuffer(), left: 0, top: 0 },
    { input: await sharp(src).extract(main).png().toBuffer(), left: 0, top: bar.height },
  ];
  const width = main.width;
  const top = bar.height + main.height;
  await sharp({ create: { width, height: top, channels: 3, background: { r, g, b } } })
    .composite(parts).webp({ quality: 90 }).toFile(`public/landing/app.${lang}.phone.webp`);
  size[lang] = { width: full.width, height: full.height, phoneWidth: width, phoneHeight: top };
}
fs.writeFileSync("src/data/app-shot.json", JSON.stringify(size, null, 2) + "\n");
