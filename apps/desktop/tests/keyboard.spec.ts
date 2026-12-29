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

// Every dialog the app opens, not only the palette: the shortcuts that change
// the screen, scan or pick a folder do nothing while it is open.
for (const [state, dialog] of [
  ["screen-palette", "dialog.pal"],
  ["screen-shortcuts", "dialog.keys"],
  ["screen-whats-new", "dialog.wn"],
  ["screen-fix-done", "dialog:has(.done)"],
] as const) {
  test(`no shortcut acts behind ${dialog} (${state})`, async ({ page }) => {
    const done = watchErrors(page);
    await openState(page, state, "dark", "pt");
    await expect(page.locator(`${dialog}[open]`)).toHaveCount(1);
    const before = await calls(page);
    const url = page.url();
    for (const key of [`${mod}+,`, `${mod}+o`, `${mod}+r`, `${mod}+j`, "?", "/", "f", "j"]) {
      await page.keyboard.press(key);
    }
    await page.waitForTimeout(400);
    await expect(page.locator(`${dialog}[open]`)).toHaveCount(1);
    await expect(page.locator(".ask")).toHaveCount(0);
    expect(page.url()).toBe(url);
    const after = (await calls(page)).slice(before.length);
    expect(after.filter((c) => ["scan_project", "pick_folder", "fix_apply", "fix_all_apply"].includes(c))).toEqual([]);
    done();
  });
}

// The smallest window the app allows (tauri.conf.json: 960 x 620).
test("the filter menu opens inside the smallest window", async ({ page }) => {
  await page.setViewportSize({ width: 960, height: 620 });
  await page.goto("?state=screen-filters&theme=dark&lang=pt");
  await page.locator("[data-catalog-ready]").waitFor();
  const menu = await page.locator(".filters .menu").boundingBox();
  const main = await page.locator("#main").boundingBox();
  expect(menu!.x, "left edge").toBeGreaterThanOrEqual(main!.x);
  expect(menu!.x + menu!.width, "right edge").toBeLessThanOrEqual(960);
});

// A project name of any length stays inside its list: nothing scrolls
// sideways, the hover text has it in full and the focus unfolds it.
for (const width of [960, 1920]) {
  test(`a huge project name stays inside the lists at ${width}`, async ({ page }) => {
    await page.setViewportSize({ width, height: width === 960 ? 620 : 1032 });
    for (const state of ["screen-home-projects", "screen-overview", "screen-history"]) {
      await openState(page, `${state}&longname`, "dark", "pt");
      const wide = await page.evaluate(() =>
        [...document.querySelectorAll<HTMLElement>("html, .side, .side .projects, .titlebar, .page, .scroll, .list")]
          .filter((e) => e.scrollWidth > e.clientWidth + 1)
          .map((e) => e.className || e.tagName),
      );
      expect(wide, state).toEqual([]);
    }
    const row = page.locator(".side button.proj").first();
    await expect(row).toHaveAttribute("title", /agora-vai/);
  });
}

test("a newer version can be installed from Settings, by keyboard", async ({ page }) => {
  await page.goto("/?state=screen-settings&update&lang=en");
  await page.getByRole("button", { name: "Check now" }).press("Enter");
  await expect(page.getByText("Version 0.5.1 is available.").first()).toBeVisible();
  await page.getByRole("button", { name: "Update and restart" }).press("Enter");
  await expect(page.getByRole("button", { name: "Update and restart" })).toBeEnabled();
});
