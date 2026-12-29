# Landing pictures

The home page shows one picture of the desktop app, in the "how it works"
section. The one there now is temporary (screenshots taken before the 0.5.0
release).

To swap it:

1. Put the new screenshots in `src/assets/app-shot/`. For the attack paths
   screen, with the orders table path selected, name them `paths.en.png` and
   `paths.pt.png`; both must be there, and they then replace `en.png` / `pt.png`
   (the overview).
2. The phone gets a crop set at the top of `scripts/build-app-shot.mjs`: for the
   paths screen, the column with the path, by window width (960 or 1028 px; a
   different width stops the build until a crop is added).
3. `npm run build-app-shot` writes `public/landing/app.<lang>.webp`,
   `app.<lang>.phone.webp` and `src/data/app-shot.json`, which records which
   screen it used so the page picks the matching text.
4. Check the alt text and the caption (`pathsAlt`, `pathsCap`, or `shotAlt`,
   `shotCap`, in `src/i18n-landing.ts`), and open the phone crop.

A final capture must be of the released version, of the example app
(`examples/next-supabase-vulnerable`), with the numbers of the rest of the page:
grade F, 36 of 100 before the fix and D, 46 after it, 16 problems in 21 places,
and ideally the attack path on the orders table.

The other `app-*.webp` files in `public/landing` are older and unused.

`laudo-exemplo.<lang>.pdf` is the full report, linked from the report section.
