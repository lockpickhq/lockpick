// SPDX-License-Identifier: AGPL-3.0-only
// D9 measured: axe on every catalog state and on the real screens (driven by
// the mock), in both themes and languages. Serious and critical violations
// fail; moderate and minor ones are printed so they can be worked down.
import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Page } from "@playwright/test";
import { langs, openState, themes, variants, watchErrors, type Theme } from "./catalog";

const WCAG = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"];

// Serious violations already reported to the folder's owner, each pinned to one
// state, rule and element. They are printed, not failed, and an entry whose
// violation is gone fails the run so the list only ever shrinks.
const known: { state: string; rule: string; target: string; why: string }[] = [];

async function audit(page: Page, where: string, state?: string) {
  const { violations } = await new AxeBuilder({ page }).withTags(WCAG).analyze();
  const expected = known.filter((k) => k.state === state);
  const isKnown = (id: string, target: string) => expected.some((k) => k.rule === id && k.target === target);
  for (const k of expected) {
    const seen = violations.some((v) => v.id === k.rule && v.nodes.some((n) => n.target.join(" ") === k.target));
    expect(seen, `known violation ${k.rule} on ${k.target} in ${state} is gone: remove it from the list`).toBe(true);
    console.log(`[${where}] known ${k.rule} on ${k.target}: ${k.why}`);
  }
  for (const v of violations) v.nodes = v.nodes.filter((n) => !isKnown(v.id, n.target.join(" ")));
  const blocking = violations.filter((v) => v.nodes.length > 0 && (v.impact === "serious" || v.impact === "critical"));
  for (const v of violations.filter((v) => v.nodes.length > 0 && !blocking.includes(v))) {
    console.log(`[${where}] ${v.impact} ${v.id}: ${v.help} (${v.nodes.length})`);
  }
  const report = blocking.map(
    (v) => `${v.impact} ${v.id}: ${v.help}\n${v.nodes.map((n) => `  ${n.target.join(" ")}\n    ${n.failureSummary?.replace(/\n/g, "\n    ")}`).join("\n")}`,
  );
  expect(report, `serious or critical axe violations in ${where}`).toEqual([]);
}

for (const { id, theme, lang } of variants) {
  test(`state ${id} · ${theme} · ${lang}`, async ({ page }) => {
    const noErrors = watchErrors(page);
    await openState(page, id, theme, lang);
    await audit(page, `${id}/${theme}/${lang}`, id);
    noErrors();
  });
}

test("the catalog index", async ({ page }) => {
  const noErrors = watchErrors(page);
  await page.goto("?catalog");
  await page.locator("[data-catalog-ready]").waitFor();
  await audit(page, "index");
  noErrors();
});

// The real screens, fed by src/demo/mock.ts instead of the Tauri backend.
async function openApp(page: Page, query: string, theme: Theme, lang: string) {
  await page.emulateMedia({ colorScheme: theme, reducedMotion: "reduce" });
  // The "What's new" dialog (DK0) has its own catalog state; here it stays closed.
  await page.addInitScript((l) => (localStorage.setItem("lp.lang", l), localStorage.setItem("lp.news", "0.3")), lang);
  await page.goto(query);
  await page.locator(".win").waitFor();
  await page.evaluate(() => document.fonts.ready);
}

for (const theme of themes) {
  for (const lang of langs) {
    test(`screen home, first run · ${theme} · ${lang}`, async ({ page }) => {
      const noErrors = watchErrors(page);
      await openApp(page, "?fresh", theme, lang);
      await audit(page, `home-fresh/${theme}/${lang}`);
      noErrors();
    });

    test(`screen report · ${theme} · ${lang}`, async ({ page }) => {
      const noErrors = watchErrors(page);
      await openApp(page, "", theme, lang);
      await page.getByRole("button", { name: lang === "pt" ? "Escolher pasta" : "Choose folder" }).first().click();
      await page.locator(".overview").waitFor();
      await audit(page, `overview/${theme}/${lang}`);
      await page.locator(".side .item", { hasText: lang === "pt" ? "Achados" : "Findings" }).click();
      await page.locator(".summary").waitFor();
      await audit(page, `report/${theme}/${lang}`);
      noErrors();
    });
  }
}

// The project menu (DK1) leaves the nav under it inert while open, so every way
// out closes it: Esc (focus back on the switcher), a click outside, Tab out.
test("the project menu closes on Esc, Tab out and Shift+Tab out", async ({ page }) => {
  const noErrors = watchErrors(page);
  await openApp(page, "", "dark", "en");
  await page.getByRole("button", { name: "Choose folder" }).first().click();
  await page.locator(".overview").waitFor();
  const switcher = page.locator(".switcher");
  const menu = page.locator("#project-menu");

  await switcher.click();
  await expect(menu).toBeVisible();
  await expect(page.locator("#project-menu button").first()).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(menu).toHaveCount(0);
  await expect(switcher).toBeFocused();

  await switcher.click();
  await expect(menu).toBeVisible();
  const items = await page.locator("#project-menu button").count();
  for (let i = 0; i < items; i++) await page.keyboard.press("Tab");
  await expect(menu).toHaveCount(0);
  await expect(page.locator(".side nav.nav")).not.toHaveAttribute("inert", /.*/);

  // Shift+Tab: back to the switcher (the menu stays), then out of it (it closes).
  await switcher.click();
  await expect(menu).toBeVisible();
  await page.keyboard.press("Shift+Tab");
  await expect(switcher).toBeFocused();
  await expect(menu).toBeVisible();
  await page.keyboard.press("Shift+Tab");
  await expect(menu).toHaveCount(0);
  noErrors();
});
