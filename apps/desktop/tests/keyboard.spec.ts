// SPDX-License-Identifier: AGPL-3.0-only
// S3 (0.5): no shortcut acts on the screen behind an open dialog, and no key
// writes files unless the focus is on the button that writes them.
import { expect, test, type Page } from "@playwright/test";
import { openState, watchErrors } from "./catalog";

const mod = process.platform === "darwin" ? "Meta" : "Control";
const calls = (page: Page) => page.evaluate(() => (globalThis as { __lockpickCalls?: string[] }).__lockpickCalls ?? []);
const applied = async (page: Page) => (await calls(page)).filter((c) => c === "fix_all_apply").length;

test("Ctrl+Enter in the palette over Fix all writes nothing", async ({ page }) => {
  const done = watchErrors(page);
  await openState(page, "screen-fixall", "dark", "pt");
  await page.locator("button[data-apply]").first().waitFor();
  await page.keyboard.press(`${mod}+k`);
  await expect(page.locator("dialog[open]")).toHaveCount(1);
  await page.keyboard.press(`${mod}+Enter`);
  await page.waitForTimeout(900);
  expect(await applied(page)).toBe(0);
  done();
});

test("Ctrl+Enter on Fix all only focuses the button; a second one writes", async ({ page }) => {
  await openState(page, "screen-fixall", "dark", "pt");
  const button = page.locator("button[data-apply]").first();
  await button.waitFor();
  await page.locator("body").click({ position: { x: 5, y: 5 } });
  await page.keyboard.press(`${mod}+Enter`);
  await expect(button).toBeFocused();
  await page.waitForTimeout(900);
  expect(await applied(page)).toBe(0);
  await page.keyboard.press(`${mod}+Enter`);
  await expect.poll(() => applied(page)).toBe(1);
});

for (const [key, screen] of [
  [",", "settings"],
  ["o", "choose"],
  ["r", "rescan"],
] as const) {
  test(`${mod}+${key} does nothing behind the palette (${screen})`, async ({ page }) => {
    await openState(page, "screen-overview", "dark", "pt");
    const before = await calls(page);
    await page.keyboard.press(`${mod}+k`);
    await expect(page.locator("dialog[open]")).toHaveCount(1);
    const url = page.url();
    await page.keyboard.press(`${mod}+${key}`);
    await page.waitForTimeout(400);
    // Still the palette, on the same screen, and no new scan or folder picker.
    await expect(page.locator("dialog[open]")).toHaveCount(1);
    expect(page.url()).toBe(url);
    const after = (await calls(page)).slice(before.length);
    expect(after.filter((c) => c === "scan_project" || c === "pick_folder")).toEqual([]);
  });
}
