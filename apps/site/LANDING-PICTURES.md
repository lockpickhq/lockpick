# Landing pictures

The home page shows one picture of the desktop app, in the "how it works"
section. The one there now is temporary (screenshots taken before the 0.5.0
release).

To swap it:

1. Put the new screenshots in `src/assets/app-shot/en.png` and `pt.png`.
2. Adjust the phone crop at the top of `scripts/build-app-shot.mjs` (a phone
   gets the title bar and the grade with its headline, at a readable size).
3. `npm run build-app-shot` writes `public/landing/app.<lang>.webp`,
   `app.<lang>.phone.webp` and `src/data/app-shot.json`.
4. Check the alt text and the caption (`shotAlt`, `shotCap` in
   `src/i18n-landing.ts`).

A final capture must be of the released version, of the example app
(`examples/next-supabase-vulnerable`), with the numbers of the rest of the page:
grade F, 36 of 100 before the fix and D, 46 after it, 16 problems in 21 places,
and ideally the attack path on the orders table.

The other `app-*.webp` files in `public/landing` are older and unused.

`laudo-exemplo.<lang>.pdf` is the full report, linked from the report section.
