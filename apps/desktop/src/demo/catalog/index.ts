// SPDX-License-Identifier: AGPL-3.0-only
// Entry for the dev-only state catalog (see states.ts). main.ts imports this only
// behind import.meta.env.DEV, so production builds drop it; assert-not-in-build.mjs checks.
import { mount } from "svelte";
import Catalog from "./Catalog.svelte";

export const CATALOG_MARKER = "lockpick-state-catalog";

export function mountCatalog(target: HTMLElement) {
  target.dataset.view = CATALOG_MARKER;
  return mount(Catalog, { target });
}
