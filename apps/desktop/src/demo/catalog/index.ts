// SPDX-License-Identifier: AGPL-3.0-only
// Entry for the dev-only state catalog (see states.ts). main.ts imports this only
// behind import.meta.env.DEV, so production builds drop it; assert-not-in-build.mjs checks.
import { mount } from "svelte";
import Catalog from "./Catalog.svelte";
import App from "../../App.svelte";
import { prepareScreen, runScreen, screenSetups } from "./screens";

export const CATALOG_MARKER = "lockpick-state-catalog";

export function mountCatalog(target: HTMLElement) {
  target.dataset.view = CATALOG_MARKER;
  const params = new URLSearchParams(location.search);
  const id = params.get("state") ?? "";
  if (id in screenSetups) {
    // A screen state: the real App, driven to one moment, then marked ready.
    prepareScreen(id, params.get("lang") === "en" ? "en" : "pt", params.get("theme") === "light" ? "light" : "dark");
    const app = mount(App, { target });
    runScreen(id).then(
      () => (target.dataset.catalogReady = ""),
      (e) => console.error(e),
    );
    return app;
  }
  return mount(Catalog, { target });
}
