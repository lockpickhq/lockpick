// SPDX-License-Identifier: AGPL-3.0-only
// Every action the keyboard can take (D8), in one list: the command palette
// shows it, "?" prints it, and App.svelte's key handler runs it. A shortcut
// that is not in this list does not exist, so the help can never lie.

import { api } from "./api";
import { fold } from "./groups";
import type { PlainKey } from "./i18n";
import {
  app,
  t,
  go,
  rescan,
  fail,
  startScan,
  openExample,
  stepZoom,
  setTheme,
  setDensity,
  scanning,
} from "./state.svelte";

export type Section = "go" | "report" | "project" | "view";

export interface Command {
  id: string;
  section: Section;
  label: PlainKey;
  /** Shortcut as shown, "Mod" being Ctrl (Windows/Linux) or ⌘ (macOS). */
  keys?: string[];
  /** Extra words the palette search matches. */
  also?: string;
  enabled: () => boolean;
  run: () => void | Promise<void>;
}

const onReport = () => app.screen === "report" && !!app.report && app.report.status !== "empty";
const selectedFixable = () =>
  onReport() && !!app.report?.findings.find((f) => f.fingerprint === app.place && f.rule_id === app.selected)?.autofix;

async function chooseFolder() {
  try {
    const f = await api.pickFolder();
    if (f) await startScan(f);
  } catch (e) {
    fail(e);
  }
}

export const commands: Command[] = [
  { id: "palette", section: "go", label: "cmd.palette", keys: ["Mod", "K"], enabled: () => true, run: () => void (app.palette = true) },
  { id: "home", section: "go", label: "nav.home", enabled: () => !scanning(), run: () => go("home") },
  { id: "overview", section: "go", label: "nav.overview", enabled: () => !!app.report && !scanning(), run: () => go("overview") },
  { id: "paths", section: "go", label: "nav.paths", enabled: () => !!app.report && !scanning(), run: () => go("paths") },
  { id: "fixall", section: "go", label: "nav.fixAll", enabled: () => !!app.report && !!app.folder && !app.historic && app.report.findings.some((f) => f.autofix) && !scanning(), run: () => go("fixall") },
  { id: "report", section: "go", label: "nav.findings", enabled: () => !!app.report && !scanning(), run: () => go("report") },
  { id: "history", section: "go", label: "nav.history", enabled: () => !!app.folder && !scanning(), run: () => go("history") },
  { id: "news", section: "go", label: "nav.news", enabled: () => !scanning(), run: () => go("news") },
  { id: "settings", section: "go", label: "nav.settings", keys: ["Mod", ","], enabled: () => !scanning(), run: () => go("settings") },
  { id: "ask", section: "go", label: "cmd.ask", keys: ["Mod", "J"], also: "chat perguntar pergunte question explain explicar", enabled: () => true, run: () => void (app.ask = !app.ask) },
  { id: "shortcuts", section: "go", label: "cmd.shortcuts", keys: ["?"], enabled: () => true, run: () => void (app.shortcuts = true) },

  { id: "search", section: "report", label: "cmd.search", keys: ["/"], enabled: onReport, run: () => void app.searchRequest++ },
  { id: "next", section: "report", label: "cmd.next", keys: ["J"], also: "↓", enabled: onReport, run: () => move(1) },
  { id: "prev", section: "report", label: "cmd.prev", keys: ["K"], also: "↑", enabled: onReport, run: () => move(-1) },
  { id: "open", section: "report", label: "cmd.open", keys: ["Enter"], enabled: onReport, run: () => openDetail() },
  { id: "fix", section: "report", label: "cmd.fix", keys: ["F"], enabled: selectedFixable, run: () => void app.fixRequest++ },
  { id: "explain", section: "report", label: "cmd.explain", keys: ["E"], enabled: onReport, run: () => void (app.explain = (app.explain + 1) % 3) },
  { id: "rescan", section: "project", label: "cmd.rescan", keys: ["Mod", "R"], enabled: () => !!app.folder && !scanning(), run: () => rescan() },
  { id: "choose", section: "project", label: "home.choose", keys: ["Mod", "O"], also: "folder pasta", enabled: () => !scanning(), run: chooseFolder },
  { id: "example", section: "project", label: "cmd.example", enabled: () => !scanning(), run: () => openExample() },

  { id: "zoom-in", section: "view", label: "cmd.zoomIn", keys: ["Mod", "+"], enabled: () => true, run: () => stepZoom(1) },
  { id: "zoom-out", section: "view", label: "cmd.zoomOut", keys: ["Mod", "−"], enabled: () => true, run: () => stepZoom(-1) },
  { id: "zoom-reset", section: "view", label: "cmd.zoomReset", keys: ["Mod", "0"], enabled: () => true, run: () => stepZoom(0) },
  { id: "dark", section: "view", label: "cmd.dark", also: "theme tema", enabled: () => true, run: () => setTheme("dark") },
  { id: "light", section: "view", label: "cmd.light", also: "theme tema", enabled: () => true, run: () => setTheme("light") },
  {
    id: "density",
    section: "view",
    label: "cmd.density",
    also: "compact compacta comfortable confortável",
    enabled: () => true,
    run: () => setDensity(app.density === "compact" ? "comfortable" : "compact"),
  },
];

/** Hooks the report screen registers, so commands can move its list. */
const reportHooks: { move?: (d: number) => void; open?: () => void } = {};
export function registerReport(h: typeof reportHooks) {
  Object.assign(reportHooks, h);
  return () => {
    reportHooks.move = undefined;
    reportHooks.open = undefined;
  };
}
function move(d: number) {
  reportHooks.move?.(d);
}
function openDetail() {
  reportHooks.open?.();
}

export const isMac = typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent);
export function keyLabel(k: string): string {
  if (k === "Mod") return isMac ? "⌘" : "Ctrl";
  return k;
}

/** Palette search: every word must appear in the label (folded) or the extra words. */
export function matches(c: Command, q: string): boolean {
  const words = fold(q).split(/\s+/).filter(Boolean);
  if (!words.length) return true;
  const hay = fold(`${t(c.label)} ${c.also ?? ""} ${c.id}`);
  return words.every((w) => hay.includes(w));
}

/** True while the user types in a field: single-letter shortcuts stay out of the way. */
export function typing(e: KeyboardEvent): boolean {
  const el = e.target as HTMLElement | null;
  if (!el) return false;
  return el.isContentEditable || el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.tagName === "SELECT";
}

/** The global key handler (App.svelte). Returns true when it handled the key. */
export function handleKey(e: KeyboardEvent): boolean {
  const mod = isMac ? e.metaKey : e.ctrlKey;
  const k = e.key;
  const run = (id: string) => {
    const c = commands.find((x) => x.id === id);
    if (!c || !c.enabled()) return false;
    e.preventDefault();
    void c.run();
    return true;
  };
  if (e.defaultPrevented) return false;
  if (mod && !e.altKey && (k === "k" || k === "K")) {
    e.preventDefault();
    app.palette = !app.palette;
    return true;
  }
  // S3: with a dialog open (the palette, a confirmation, What's new...) no
  // shortcut acts on the screen behind it; Ctrl+K above still toggles the
  // palette.
  if (document.querySelector("dialog[open]")) return false;
  if (mod && !e.altKey) {
    if (k === ",") return run("settings");
    if (k === "j" || k === "J") return run("ask");
    if (k === "r" || k === "R") return run("rescan");
    if (k === "o" || k === "O") return run("choose");
    if (k === "+" || k === "=") return run("zoom-in");
    if (k === "-" || k === "_") return run("zoom-out");
    if (k === "0") return run("zoom-reset");
    return false;
  }
  if (e.altKey || e.ctrlKey || e.metaKey || typing(e) || app.palette || app.shortcuts) return false;
  if (k === "?") return run("shortcuts");
  if (k === "/") return run("search");
  if (app.screen !== "report") return false;
  // Inside the list, the list's own handler already moved. Arrows elsewhere
  // scroll what has focus; only with nothing focused do they move the list.
  const target = e.target as HTMLElement | null;
  const inList = !!target?.closest?.(".groups");
  const free = target === document.body;
  if (!inList && (k === "j" || (k === "ArrowDown" && free))) return run("next");
  if (!inList && (k === "k" || (k === "ArrowUp" && free))) return run("prev");
  if (k === "f" || k === "F") return run("fix");
  if (k === "e" || k === "E") return run("explain");
  return false;
}
