# Landing pictures

The home page shows one picture of the desktop app, in the "how it works"
section: the attack paths screen with the orders table path, light and dark
following the site theme. The sidebar is cropped out.

To swap it:

1. Capture that screen at 1200x800, per language and theme, named
   `site-caminho-pedidos-{en,pt}-{light,dark}-1200.png`.
2. `npm run build-app-shot -- <folder with those files>` copies them to
   `src/assets/app-shot/` and writes `public/landing/app.<lang>[.dark].webp`,
   the `.phone.webp` crops (the column with the path) and `src/data/app-shot.json`.
   Another window size stops the build until the crops are adjusted.
3. Check the alt text and the caption (`shotAlt`, `shotCap` in
   `src/i18n-landing.ts`), and open the crops.

A final capture must be of the released version, of the example app
(`examples/next-supabase-vulnerable`), with the numbers of the rest of the page:
grade F, 36 of 100 before the fix and D, 46 after it, 16 problems in 21 places.

The other `app-*.webp` files in `public/landing` are older and unused.

`laudo-exemplo.<lang>.pdf` is the full report, linked from the report section.
