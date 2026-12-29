# Landing pictures

The home page shows one picture of the desktop app, in the "how it works"
section. The one there now is temporary (screenshots taken before the 0.5.0
release).

To swap it:

1. Capture the attack paths screen with the orders table path selected, light
   theme, 1200x800, one per language, named
   `site-caminho-pedidos-{en,pt}-light-1200.png`.
2. `npm run build-app-shot -- <folder with those files>` copies them to
   `src/assets/app-shot/` and writes `public/landing/app.<lang>.webp`,
   `app.<lang>.phone.webp` (the column with the path) and `src/data/app-shot.json`.
   Another window size stops the build until the phone crop is adjusted.
3. Check the alt text and the caption (`shotAlt`, `shotCap` in
   `src/i18n-landing.ts`), and open the phone crop.

A final capture must be of the released version, of the example app
(`examples/next-supabase-vulnerable`), with the numbers of the rest of the page:
grade F, 36 of 100 before the fix and D, 46 after it, 16 problems in 21 places.

The other `app-*.webp` files in `public/landing` are older and unused.

`laudo-exemplo.<lang>.pdf` is the full report, linked from the report section.
