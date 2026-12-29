// SPDX-License-Identifier: AGPL-3.0-only
// Screen states of the catalog: the real App, driven by the mock engine to one
// exact moment (a held scan, an open palette, a finished fix...), so axe and the
// visual regression see the screens people use, not drawings of them.

import { configure, type knobs } from "../mock";
import { api } from "../../lib/api";
import { app, startScan, openExample, go, showFinding } from "../../lib/state.svelte";
import { entries, news } from "../../lib/whatsnew.svelte";
import { sys } from "../../lib/sys.svelte";
import type { Lang } from "../../lib/i18n";

const frame = () => new Promise((r) => requestAnimationFrame(() => r(null)));

/** Waits for a selector to appear (the mock answers in a few hundred ms at most). */
async function until(sel: string, ms = 8000): Promise<HTMLElement> {
  const t0 = performance.now();
  for (;;) {
    const el = document.querySelector<HTMLElement>(sel);
    if (el) return el;
    if (performance.now() - t0 > ms) throw new Error(`catalog screen: ${sel} never appeared`);
    await new Promise((r) => setTimeout(r, 25));
  }
}

async function untilCount(sel: string, n: number) {
  await until(sel);
  while (document.querySelectorAll(sel).length < n) await new Promise((r) => setTimeout(r, 25));
}

const key = (k: string, mod = false) =>
  window.dispatchEvent(new KeyboardEvent("keydown", { key: k, ctrlKey: mod, metaKey: false, bubbles: true }));

/** A finished scan: it lands on the project's overview (DK1). */
async function overview() {
  await startScan(await api.pickFolder().then((f) => f!));
  await until(".overview");
}

async function report() {
  await overview();
  go("report");
  await until(".groups .row");
}

type Setup = { knobs?: Partial<typeof knobs>; run: () => Promise<void> };

export const screenSetups: Record<string, Setup> = {
  "screen-home": { knobs: { fresh: true }, run: async () => {
    await until(".hello");
  } },
  "screen-home-projects": { run: async () => {
    await until(".recent .tr:not(.th)");
    await untilCount(".delta-up", 3);
  } },
  "screen-overview": { run: async () => {
    await overview();
    await until(".overview .trendtxt:not(.wait)");
  } },
  "screen-publish": { run: async () => {
    // N5 "Can I publish?": the checklist with every row, on the overview.
    await overview();
    (await until(".overview .pub summary")).click();
    (await until(".overview .pub")).scrollIntoView({ block: "start" });
  } },
  "screen-ai": { run: async () => {
    // N1 "Ask your AI": the engine's text for one problem, opened.
    await report();
    const open = app.report!.findings.find((f) => f.rule_id === "LP-SUPA-002" && f.ai_prompt)!;
    showFinding(open.rule_id, open.fingerprint);
    await frame();
    await frame();
    (await until(".ai summary")).click();
    await until(".ai details[open] pre");
    (await until(".ai")).scrollIntoView({ block: "center" });
  } },
  "screen-paths": { run: async () => {
    await overview();
    go("paths");
    await until(".route .stop.fail");
  } },
  "screen-fixall": { run: async () => {
    await overview();
    go("fixall");
    await until(".fa .files li");
    // The second file rejected: the plan is made again without its rule.
    (await until(".fa .files li:nth-child(2) input")).click();
    await until(".fa .files li.off");
    while (document.querySelector(".fa .pred .spin")) await new Promise((r) => setTimeout(r, 25));
  } },
  "screen-switcher": { run: async () => {
    await overview();
    await until(".side .proj.current + .sub .item");
  } },
  "screen-whats-new": { run: async () => {
    await until(".recent .tr:not(.th)");
    news.open = entries[0];
    await until("dialog.wn[open]");
  } },
  "screen-first-run": { knobs: { fresh: true }, run: async () => {
    // X9: a fresh install has answered nothing yet; the mock's list says it has.
    await until(".hello");
    while (!sys.net.length) await new Promise((r) => setTimeout(r, 25));
    sys.net = sys.net.map((f) => ({ ...f, enabled: false, asked: false }));
    await until("dialog.fr[open]");
  } },
  "screen-stale": { run: async () => {
    // X9: a build from more than 60 days ago, by the clock; updates are off in the mock.
    await until(".recent .tr:not(.th)");
    while (!app.info) await new Promise((r) => setTimeout(r, 25));
    app.info = { ...app.info, built: "2026-09-01", stale: true };
    await until(".stale");
  } },
  "screen-news": { run: async () => {
    go("news");
    await until(".ver .notes");
  } },
  "screen-scanning": { knobs: { hold: "4" }, run: async () => {
    void startScan((await api.pickFolder())!);
    await untilCount(".row.sub", 4);
  } },
  "screen-report": { run: report },
  "screen-filters": { run: async () => {
    await report();
    (await until("#filter-btn")).click();
    await until(".filters .menu");
  } },
  "screen-search": { run: async () => {
    await report();
    app.filters.query = "route.ts";
    await frame();
  } },
  "screen-palette": { run: async () => {
    await report();
    key("k", true);
    await until("dialog.pal[open]");
  } },
  "screen-ask": { run: async () => {
    await report();
    key("j", true);
    (await until(".ask .chips button:not([disabled])")).click();
    await until(".ask .msg.bot");
  } },
  "screen-shortcuts": { run: async () => {
    await report();
    key("?");
    await until("dialog.keys[open]");
  } },
  "screen-fix-done": { run: async () => {
    await report();
    const row = [...document.querySelectorAll<HTMLElement>(".groups .row")].find((r) => r.textContent?.includes("Stripe") && /webhook/i.test(r.textContent) && r.querySelector(".fx"));
    row?.click();
    app.fixRequest++;
    await until(".patches");
    [...document.querySelectorAll<HTMLButtonElement>("dialog footer .btn")].at(-1)?.click();
    await until(".done .impact");
  } },
  "screen-github-code": { knobs: { fresh: true }, run: async () => {
    // DK4: the device flow's code, waiting for the user on github.com.
    go("github");
    (await until(".connect .btn")).click();
    await until(".code .big");
  } },
  "screen-github": { knobs: { github: true }, run: async () => {
    // DK4: connected, the repositories the App can read.
    go("github");
    await untilCount(".gh .list .tr", 4);
  } },
  "screen-github-scanned": { knobs: { github: true }, run: async () => {
    // DK5: a repository downloaded and scanned, back on its overview.
    go("github");
    (await until(".gh .list .tr .btn")).click();
    await until(".overview");
  } },
  "screen-github-pr": { knobs: { github: true }, run: async () => {
    // DK6: "Fix all" on a downloaded repository opens a pull request.
    go("github");
    (await until(".gh .list .tr .btn")).click();
    await until(".overview");
    go("fixall");
    await until(".fa .files li");
    while (document.querySelector(".fa .pred .spin")) await new Promise((r) => setTimeout(r, 25));
    (await until(".fa .bar .btn.lg:not(:disabled)")).click();
    await until(".fa .bar .done");
  } },
  "screen-leak": { run: async () => {
    // DK10: the Supabase service_role key, its steps and the check of the files and the history.
    await report();
    const sec = app.report!.findings.find((f) => f.rule_id === "LP-SEC-001")!;
    showFinding(sec.rule_id, sec.fingerprint);
    (await until(".leak .check .btn")).click();
    // The assistant sits below the finding's text: bring its check result into the picture.
    (await until(".leak .facts")).closest(".leak")!.scrollIntoView({ block: "end" });
  } },
  "screen-history": { run: async () => {
    await report();
    go("history");
    await until(".trend svg");
  } },
  "screen-compare": { run: async () => {
    await report();
    const h = await api.history(app.report!.project_id);
    app.compare = { a: h[4].id, b: h[0].id };
    app.screen = "compare";
    await until(".cols");
  } },
  "screen-tour": { knobs: { fresh: true }, run: async () => {
    await openExample();
    await until(".tour");
  } },
  "screen-compact": { run: async () => {
    app.density = "compact";
    await report();
  } },
  "screen-settings": { run: async () => {
    go("settings");
    await until(".seg");
  } },
  "screen-cancelled": { knobs: { hold: "2" }, run: async () => {
    void startScan((await api.pickFolder())!);
    await until(".row.sub");
    key("Escape");
    await until(".panel");
  } },
  "screen-no-permission": { knobs: { scanerror: "permission" }, run: async () => {
    await startScan((await api.pickFolder())!);
    await until(".panel");
  } },
  "screen-not-project": { knobs: { empty: true }, run: async () => {
    await startScan((await api.pickFolder())!);
    await until(".center .panel");
  } },
  "screen-huge": { knobs: { huge: true, hold: "2" }, run: async () => {
    void startScan((await api.pickFolder())!);
    await until(".huge");
    await until(".row.sub");
  } },
};

/** Sets the mock and the app's language and theme; call before mounting the App. */
export function prepareScreen(id: string, lang: Lang, theme: "dark" | "light") {
  configure(screenSetups[id].knobs ?? {});
  // Every state starts without the "What's new" dialog; screen-whats-new opens it.
  news.skip = true;
  app.lang = lang;
  app.theme = theme;
}

/** Drives the mounted App to the state; resolves once it is ready to look at. */
export async function runScreen(id: string) {
  await screenSetups[id].run();
  await document.fonts.ready;
  // Two frames: the last state change painted, nothing left half-drawn.
  await frame();
  await frame();
}
