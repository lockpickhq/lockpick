// SPDX-License-Identifier: AGPL-3.0-only
import "@fontsource-variable/geist";
import "@fontsource-variable/geist-mono";
import "./app.css";
import "./lib/report.css";
import { mount } from "svelte";
import App from "./App.svelte";

const target = document.getElementById("app")!;

// Dev only: ?catalog or ?state=<id> opens the state catalog (src/demo/catalog).
// The whole branch is dropped from production builds.
if (import.meta.env.DEV && /[?&](catalog|state)\b/.test(location.search)) {
  import("./demo/catalog").then((c) => c.mountCatalog(target));
} else {
  mount(App, { target });
}
