// SPDX-License-Identifier: AGPL-3.0-only
// App state: one object, read by every screen.

import { api, asError } from "./api";
import { systemLang, translate, type Key, type Lang } from "./i18n";
import type { AppError, AppInfo, Finding, FixResult, FolderInfo, ProjectEntry, Progress, Report } from "./types";

export type Screen = "home" | "scanning" | "report" | "history" | "settings";
export type Theme = "system" | "dark" | "light";

function stored<T extends string>(key: string, fallback: T, allowed: readonly T[]): T {
  try {
    const v = localStorage.getItem(key) as T | null;
    return v && allowed.includes(v) ? v : fallback;
  } catch {
    return fallback;
  }
}

function save(key: string, v: string) {
  try {
    localStorage.setItem(key, v);
  } catch {
    /* settings just won't persist */
  }
}

export interface ScanRun {
  folder: FolderInfo;
  files: number | null;
  done: number;
  total: number;
  analyzers: { rule_id: string; name: string }[];
  analyzersTotal: number;
  stage: Progress["stage"];
  error: AppError | null;
}

/** A fix applied in this session, to mark findings "fixed and verified". */
export interface Resolved {
  finding: Finding;
  rule_id: string;
  backup_id: string;
}

export const app = $state({
  lang: stored<Lang>("lp.lang", systemLang(), ["pt", "en"]),
  theme: stored<Theme>("lp.theme", "system", ["system", "dark", "light"]),
  screen: "home" as Screen,
  folder: null as FolderInfo | null,
  report: null as Report | null,
  /** The report shown is an older saved scan, not the latest. */
  historic: false,
  /** Facts of the fix a loaded scan came from. */
  fixInfo: null as { rule_id: string; verified: number; backup_id: string | null; undone: boolean } | null,
  resolved: [] as Resolved[],
  selected: null as string | null,
  projects: [] as ProjectEntry[],
  run: null as ScanRun | null,
  info: null as AppInfo | null,
  error: null as AppError | null,
  toast: null as string | null,
});

export function t(key: Key, vars?: Record<string, string | number>): string {
  return translate(app.lang, key, vars);
}

export function setLang(l: Lang) {
  app.lang = l;
  save("lp.lang", l);
}

export function setTheme(th: Theme) {
  app.theme = th;
  save("lp.theme", th);
}

export function fail(e: unknown) {
  app.error = asError(e);
}

let toastTimer: ReturnType<typeof setTimeout> | undefined;
export function toast(msg: string) {
  app.toast = msg;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => (app.toast = null), 4000);
}

export async function refreshProjects() {
  try {
    app.projects = await api.projects();
  } catch (e) {
    fail(e);
  }
}

export async function startScan(folder: FolderInfo) {
  if (app.run && !app.run.error && app.screen === "scanning") return;
  const sameProject = app.folder?.project_id === folder.project_id;
  app.folder = folder;
  if (!sameProject) app.resolved = [];
  app.run = {
    folder,
    files: null,
    done: 0,
    total: 0,
    analyzers: [],
    analyzersTotal: 0,
    stage: "reading",
    error: null,
  };
  app.screen = "scanning";
  const run = app.run;
  try {
    const report = await api.scan(folder.path, (p) => {
      run.stage = p.stage;
      if (p.stage === "read") run.files = p.files;
      if (p.stage === "files") {
        run.done = p.done;
        run.total = p.total;
      }
      if (p.stage === "analyzer") {
        run.analyzers.push({ rule_id: p.rule_id, name: p.name });
        run.analyzersTotal = p.total;
      }
    });
    if (app.run !== run) return;
    showReport(report);
    app.run = null;
    await refreshProjects();
  } catch (e) {
    run.error = asError(e);
  }
}

export function showReport(report: Report, opts: { historic?: boolean } = {}) {
  app.report = report;
  app.historic = opts.historic ?? false;
  if (!opts.historic) app.fixInfo = null;
  const still = new Set(report.findings.map((f) => f.fingerprint));
  app.resolved = app.resolved.filter((r) => !still.has(r.finding.fingerprint));
  if (!app.selected || !report.findings.some((f) => f.fingerprint === app.selected)) {
    app.selected = report.findings[0]?.fingerprint ?? null;
  }
  app.screen = "report";
}

export function applyFixResult(before: Finding[], res: FixResult) {
  const verified = new Set(res.verified);
  const gone = before.filter((f) => verified.has(f.fingerprint));
  app.resolved = [
    ...app.resolved.filter((r) => !verified.has(r.finding.fingerprint)),
    ...gone.map((finding) => ({ finding, rule_id: res.rule_id, backup_id: res.backup_id })),
  ];
  app.report = res.report;
  app.historic = false;
  app.fixInfo = null;
  const first = res.report.findings[0]?.fingerprint ?? null;
  if (!res.report.findings.some((f) => f.fingerprint === app.selected)) {
    app.selected = gone[0]?.fingerprint ?? first;
  }
}

export function afterUndo(report: Report, backupId: string) {
  app.resolved = app.resolved.filter((r) => r.backup_id !== backupId);
  app.report = report;
  app.historic = false;
  app.fixInfo = null;
}

export async function openProject(p: ProjectEntry) {
  try {
    const loaded = await api.load(p.id, p.last_scan_id);
    app.folder = { path: p.path, name: p.name, project_id: p.id };
    app.resolved = [];
    showReport(loaded.report);
  } catch (e) {
    fail(e);
  }
}
