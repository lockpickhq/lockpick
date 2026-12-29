// SPDX-License-Identifier: AGPL-3.0-only
// What the specs walk: every catalog state (from the catalog's own list, so a
// new state is covered the day it is added) in both themes and languages.
import type { Page } from "@playwright/test";
import { expect } from "@playwright/test";
import { states, type Lang } from "../src/demo/catalog/states";

export const themes = ["dark", "light"] as const;
export const langs: Lang[] = ["pt", "en"];
export type Theme = (typeof themes)[number];

export const variants = states.flatMap((s) =>
  themes.flatMap((theme) => langs.map((lang) => ({ id: s.id, theme, lang }))),
);

export function stateUrl(id: string, theme: Theme, lang: Lang) {
  const [state, ...knobs] = id.split("&");
  return `?${knobs.map((k) => k + "&").join("")}state=${encodeURIComponent(state)}&theme=${theme}&lang=${lang}`;
}

/** Fails the test on any page error or console error. */
export function watchErrors(page: Page) {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(`pageerror: ${e.message}`));
  page.on("console", (m) => {
    if (m.type() === "error") errors.push(`console: ${m.text()}`);
  });
  return () => expect(errors, "no errors in the page").toEqual([]);
}

/** Opens one state and waits for the catalog's ready marker (fonts loaded, first frame painted). */
export async function openState(page: Page, id: string, theme: Theme, lang: Lang) {
  await page.emulateMedia({ colorScheme: theme, reducedMotion: "reduce" });
  await page.goto(stateUrl(id, theme, lang));
  await page.locator("[data-catalog-ready]").waitFor();
}
