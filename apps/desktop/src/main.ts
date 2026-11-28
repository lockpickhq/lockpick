// SPDX-License-Identifier: AGPL-3.0-only
import "@fontsource-variable/geist";
import "@fontsource-variable/geist-mono";
import "./app.css";
import "./lib/report.css";
import { mount } from "svelte";
import App from "./App.svelte";

mount(App, { target: document.getElementById("app")! });
