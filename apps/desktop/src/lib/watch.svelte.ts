// SPDX-License-Identifier: AGPL-3.0-only
// Folder watch (D19): which projects Rust is watching, their alerts, and the
// live report when a re-scan of the project on screen changes something.

import { api, asError, onWatch } from "./api";
import { app, fail, refreshProjects, t, toast, liveReport } from "./state.svelte";
import type { FolderInfo, WatchState, WatchUpdate } from "./types";

export const watch = $state({
  /** By project id. A project missing here is not watched. */
  states: {} as Record<string, WatchState>,
  /** System notifications on (Rust keeps the setting). */
  notify: true,
  /** Project ids with a start or stop on its way. */
  busy: [] as string[],
});

export function watchOf(projectId: string | null | undefined): WatchState | null {
  return projectId ? (watch.states[projectId] ?? null) : null;
}

function nameOf(projectId: string): string {
  return app.projects.find((p) => p.id === projectId)?.name ?? (app.report?.project_id === projectId ? app.report.project_name : "");
}

function onState(s: WatchState) {
  const before = watch.states[s.project_id];
  watch.states[s.project_id] = s;
  // New alert items for a project that is not on screen: say so once.
  const seen = new Set(before?.alert.map((a) => a.fingerprint) ?? []);
  const fresh = s.alert.filter((a) => !seen.has(a.fingerprint));
  const onScreen = app.screen === "report" && app.report?.project_id === s.project_id;
  if (fresh.length && !onScreen) {
    const back = fresh.find((a) => a.regressed);
    const first = back ?? fresh[0];
    toast(t(back ? "watch.toastBack" : "watch.toast", { name: nameOf(s.project_id), rule: first.rule_id }));
  }
}

function onUpdate(u: WatchUpdate) {
  liveReport(u.report);
  refreshProjects();
}

let started = false;

/** Reads what Rust is already watching (resumed at start) and listens for changes. */
export async function initWatch(): Promise<() => void> {
  if (started) return () => {};
  started = true;
  const off = await onWatch({ state: onState, update: onUpdate });
  try {
    for (const s of await api.watchList()) watch.states[s.project_id] = s;
    watch.notify = await api.watchGetNotify();
  } catch {
    /* an older backend has no watch: the switch stays off */
  }
  return () => {
    off();
    started = false;
  };
}

/** Turns the watch of a project on or off. */
export async function setWatching(folder: FolderInfo, on: boolean) {
  const id = folder.project_id;
  if (watch.busy.includes(id)) return;
  watch.busy.push(id);
  try {
    if (on) {
      const s = await api.watchStart(folder.path, app.lang);
      watch.states[id] = s;
      toast(t("watch.started", { name: folder.name }));
    } else {
      await api.watchStop(watch.states[id]?.path ?? folder.path);
      delete watch.states[id];
      toast(t("watch.stopped", { name: folder.name }));
    }
  } catch (e) {
    fail(asError(e));
  } finally {
    watch.busy = watch.busy.filter((x) => x !== id);
  }
}

export async function setWatchNotify(on: boolean) {
  const was = watch.notify;
  watch.notify = on;
  try {
    await api.watchSetNotify(on, app.lang);
  } catch (e) {
    watch.notify = was;
    fail(e);
  }
}

/** A forgotten project is no longer watched (Rust stops it too). */
export function forgetWatch(projectId: string) {
  delete watch.states[projectId];
}
