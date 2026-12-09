// SPDX-License-Identifier: AGPL-3.0-only
// Q6: every catalog state compared pixel by pixel with its baseline, in pt/en
// and dark/light. A change on purpose is accepted with `npm run visual:update`
// (in the Playwright Linux image for the CI baselines, see README.md).
import { expect, test } from "@playwright/test";
import { openState, variants, watchErrors } from "./catalog";

for (const { id, theme, lang } of variants) {
  test(`${id} · ${theme} · ${lang}`, async ({ page }) => {
    const noErrors = watchErrors(page);
    await openState(page, id, theme, lang);
    // A whole screen fits the window: anything hanging below it (an absolute
    // element escaping its scrolling list) lets focus scroll the window.
    if (id.startsWith("screen-")) {
      const { doc, win } = await page.evaluate(() => ({ doc: document.documentElement.scrollHeight, win: innerHeight }));
      expect(doc, "page taller than the window").toBeLessThanOrEqual(win);
    }
    await expect(page).toHaveScreenshot(`${id}-${theme}-${lang}.png`, { fullPage: true });
    noErrors();
  });
}
