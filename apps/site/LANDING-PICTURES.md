# Landing pictures

The captures in `public/landing`. The landing (`src/components/Landing.astro`, `slot`) has a fixed frame for each
capture of the desktop app, so a new capture drops in by replacing the file:
nothing else moves. Every capture is of the example app
(`examples/next-supabase-vulnerable`) and must show the numbers the rest of the
page shows, from the recorded CLI run in `src/data/cli`: grade **F, 36 of 100**
before the fix and **D, 46** after it, 16 problems in 21 places.

WebP, quality about 82, one file per language (`en`, `pt`), the app in that
language and in its dark theme.

| File | Size (px) | Ratio | Where |
|---|---|---|---|
| `app-overview.<lang>.2560.webp` | 2560 × 1600 | 16:10 | Hero, computer, 2x |
| `app-overview.<lang>.1280.webp` | 1280 × 800 | 16:10 | Hero, computer, 1x |
| `app-score.<lang>.webp` | 840 × 504 | 5:3 | Hero on a phone (up to 760 px wide): a crop of the grade card, 2x |
| `app-route.<lang>.webp` | 720 × 800 | 9:10 | The Desktop card: the attack path panel, 2x; the card shows its top 300 px or so |
| `laudo-exemplo.<lang>.pdf` | | | The full report (`lockpick report --format pdf`), linked from the report section |

The hero frame is the app alone: no title bar, window buttons or system chrome,
square top corners (the frame rounds them). The stage behind it is dark in both
themes, so the app's dark theme is the one to capture.

Today's captures are a little off these sizes (and still show the old grade, 28),
so they sit in their frames with `object-fit`; captures at the sizes above fill
them exactly.
