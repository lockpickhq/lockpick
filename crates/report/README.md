# lockpick-report

Renders a Lockpick report (`lockpick.report.v1`, crate `lockpick-report-schema`) as the
document people read: a self-contained **HTML** page, **Markdown** for pull requests, and a
**PDF** typeset by [Typst](https://typst.app) (feature `pdf`, on by default). The CLI
(`--format html|md|pdf`) and the desktop app call the same functions, so the same report
renders to the same bytes on both (plan items C14, D20, D21).

```rust
let report: lockpick_report_schema::Report = serde_json::from_str(&json)?;
let opts = lockpick_report::Options {
    date: lockpick_report::Date::new(2026, 3, 4),
    ..Default::default()
};
let html = lockpick_report::html(&report, &opts)?;
let md = lockpick_report::markdown(&report, &opts)?;
let pdf = lockpick_report::pdf(&report, &opts)?; // Vec<u8>
```

```
src/model.rs        the view: every number, label and sentence, built once
src/html.rs         HTML (escapes everything, CSP by hash)
src/markdown.rs     GitHub-flavored Markdown (escapes everything)
src/pdf.rs          the Typst world: template + data + fonts, nothing else
src/brand.rs        agency branding, validated
src/i18n.rs         the renderer's own words in pt and en
assets/report.css   the HTML stylesheet (on top of tokens.css)
assets/report.typ   the PDF template
assets/tokens.css   copy of packages/tokens/dist/tokens.css (a test keeps it in sync)
assets/lockup.svg   copy of apps/site/public/brand/lockup.svg
fonts/              Geist and Geist Mono, SIL OFL 1.1 (fonts/OFL.txt)
tests/golden/       HTML and Markdown of every schema fixture, byte for byte
```

## What it guarantees

- **Deterministic.** No clock, no environment, no network, no system fonts. The scan date
  and the branding come in `Options`. `tests/golden` pins the HTML and Markdown; the PDF
  test renders twice and compares bytes.
- **Self-contained HTML.** Fonts and images are `data:` URLs, there are no scripts, and the
  page declares
  `default-src 'none'; style-src 'sha256-…'; img-src data:; font-src data:; base-uri 'none'; form-action 'none'`:
  the one stylesheet is allowed by its hash (no `'unsafe-inline'`), so even markup that
  slipped past escaping could not run or load anything. Links leave the page only for
  `https://` references, with `rel="noopener noreferrer"`. The page follows the system
  theme on screen and prints in the light theme.
- **The PDF reads the report as data.** The view is serialized to JSON and the fixed
  template reads it with `json(...)`; nothing from a report is ever parsed as Typst. The
  compiler sees only the template, that JSON, the Lockpick lockup and the agency logo. It
  is tagged and conforms to **PDF/UA-1** (text is selectable and read in order by screen
  readers), with title, author, language and date in the metadata.
- **Branding is validated** (`Brand`): names up to 80 characters with no control or bidi
  override characters; accent exactly `#rrggbb` (used for marks, never for text, so it
  cannot break contrast); logo PNG, JPEG or SVG up to 512 KB whose bytes match the format.
  An SVG logo may not contain scripts, `foreignObject`, entities, `@import` or any
  reference outside itself.

## Updating

```sh
LOCKPICK_BLESS=1 cargo test -p lockpick-report   # rewrite tests/golden after a change
cargo run -p lockpick-report --example render -- report.json out/ --date 2026-03-04 \
    --agency "Estúdio Exemplo" --client "Padaria Aurora" --accent '#0f6e66' --logo logo.svg
```

After `packages/tokens` changes, copy `dist/tokens.css` to `assets/tokens.css` (the test
`tokens_are_in_sync` fails until you do).
