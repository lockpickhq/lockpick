// SPDX-License-Identifier: AGPL-3.0-only
// S18: the app's CSP requires Trusted Types for every script sink
// (require-trusted-types-for 'script'). The dev server sends no CSP, so the
// Trusted Types part of the real one (from tauri.conf.json) is added to the
// page here; the screens and the printable report must work under it with no
// violation.
import { readFileSync } from "node:fs";
import { expect, test, type Page } from "@playwright/test";
import { states } from "../src/demo/catalog/states";
import { openState, watchErrors } from "./catalog";

const conf = JSON.parse(readFileSync(new URL("../src-tauri/tauri.conf.json", import.meta.url), "utf8"));
const csp: Record<string, string> = conf.app.security.csp;
const policy = ["require-trusted-types-for", "trusted-types"]
  .map((d) => {
    expect(csp[d], `tauri.conf.json sets ${d}`).toBeTruthy();
    return `${d} ${csp[d]}`;
  })
  .join("; ");

async function withPolicy(page: Page) {
  await page.route(
    (url) => url.searchParams.has("state"),
    async (route) => {
      const res = await route.fetch();
      await route.fulfill({ response: res, headers: { ...res.headers(), "content-security-policy": policy } });
    },
  );
  await page.addInitScript(() => {
    (window as unknown as { violations: string[] }).violations = [];
    document.addEventListener("securitypolicyviolation", (e) =>
      (window as unknown as { violations: string[] }).violations.push(`${e.violatedDirective}: ${e.sample}`),
    );
  });
}

// The page answered through page.route loses its "local" address space, and
// Chrome would then block Vite's WebSocket back to localhost.
test.use({ launchOptions: { args: ["--disable-features=LocalNetworkAccessChecks"] } });

const violations = (page: Page) => page.evaluate(() => (window as unknown as { violations: string[] }).violations);

test("the policy is enforced", async ({ page }) => {
  await withPolicy(page);
  await openState(page, "screen-overview", "dark", "pt");
  const refused = await page.evaluate(() => {
    try {
      document.createElement("div").innerHTML = "<b>x</b>";
      return false;
    } catch {
      return true;
    }
  });
  expect(refused, "a raw string reaching innerHTML is refused").toBe(true);
});

test("the printed report renders under Trusted Types", async ({ page }) => {
  const noErrors = watchErrors(page);
  await withPolicy(page);
  await openState(page, "screen-overview", "light", "en");
  await page.emulateMedia({ media: "print" });
  const report = page.locator(".print-only");
  await expect(report).toBeVisible();
  await expect(report).not.toBeEmpty();
  expect(await report.locator("*").count(), "the report's markup was built").toBeGreaterThan(5);
  expect(await violations(page)).toEqual([]);
  noErrors();
});

for (const { id } of states.filter((s) => s.group === "screens")) {
  test(`${id} has no Trusted Types violation`, async ({ page }) => {
    const noErrors = watchErrors(page);
    await withPolicy(page);
    await openState(page, id, "dark", "pt");
    expect(await violations(page)).toEqual([]);
    noErrors();
  });
}
