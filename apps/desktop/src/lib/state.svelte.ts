// SPDX-License-Identifier: AGPL-3.0-only
// App state: one object, read by every screen.

import { api, asError, inTauri } from "./api";
import { noFilters, type Filters } from "./groups";
import { systemLang, translate, type ArgsOf, type Key, type Lang } from "./i18n";
import type { AppError, AppInfo, Finding, FixResult, FolderInfo, ProjectEntry, Progress, Report } from "./types";

export type Screen = "home" | "scanning" | "overview" | "report" | "history" | "compare" | "settings" | "news" | "paths" | "fixall" | "github";

/** Screens about the open project: the sidebar's "Project" section and the title bar's path. */
export function inProject(s: Screen): boolean {
  return s === "overview" || s === "paths" || s === "fixall" || s === "report" || s === "history" || s === "compare" || s === "scanning";
}

/**
 * Whose window buttons the title bar draws (DK1). Windows: ours (no system frame);
 * macOS: the system's traffic lights over our bar; Linux: the system bar. The dev
 * preview draws the Windows one, like the prototypes in design/v0.3.
 */
export const chrome: "windows" | "mac" | "linux" = !inTauri
  ? "windows"
  : /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent)
    ? "mac"
    : /Win/.test(navigator.platform || navigator.userAgent)
      ? "windows"
      : "linux";
export type Theme = "system" | "dark" | "light";
export type Density = "comfortable" | "compact";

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

/** Zoom steps for Ctrl +/- (D8), like a browser's. */
export const ZOOMS = ["0.8", "0.9", "1", "1.1", "1.25", "1.5"] as const;
export type Zoom = (typeof ZOOMS)[number];

/** Above this many files the scan screen warns that it will take a while (D7). */
export const HUGE_PROJECT = 20_000;

export interface ScanRun {
  folder: FolderInfo;
  files: number | null;
  done: number;
  total: number;
  analyzers: { rule_id: string; name: string }[];
  analyzersTotal: number;
  stage: Progress["stage"];
  error: AppError | null;
  /** The user asked to stop; waiting for the engine to let go. */
  cancelling: boolean;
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
  density: stored<Density>("lp.density", "comfortable", ["comfortable", "compact"]),
  zoom: stored<Zoom>("lp.zoom", "1", ZOOMS),
  /** The example tour (D1) was finished or dismissed once. */
  toured: stored<"0" | "1">("lp.toured", "0", ["0", "1"]) === "1",
  screen: "home" as Screen,
  folder: null as FolderInfo | null,
  /** The GitHub repository being downloaded to scan (DK5), if any. */
  fetching: null as string | null,
  report: null as Report | null,
  /** The scan before the one shown, of the same project: deltas (D3) and "new" (D2). */
  baseline: null as Report | null,
  /** The report shown is an older saved scan, not the latest. */
  historic: false,
  /** Facts of the fix a loaded scan came from. */
  fixInfo: null as { rule_id: string; verified: number; backup_id: string | null; undone: boolean } | null,
  resolved: [] as Resolved[],
  /** Selected group (rule id) and place (fingerprint) in the report. */
  selected: null as string | null,
  place: null as string | null,
  filters: noFilters() as Filters,
  /** Narrow window (D10): the detail is a sliding panel, open or not. */
  detailOpen: false,
  /** Two saved scans to compare (D5), older first. */
  compare: null as { a: string; b: string } | null,
  projects: [] as ProjectEntry[],
  run: null as ScanRun | null,
  info: null as AppInfo | null,
  error: null as AppError | null,
  toast: null as string | null,
  /** Overlays (D8). */
  palette: false,
  shortcuts: false,
  /** "Ask Lockpick" (0.3.1): the local chat panel, open or not. */
  ask: false,
  /** N1: the problem whose AI change is being checked again, until the new scan arrives. */
  aiCheck: null as string | null,
  /** N1: what the last check said about it, on the scan it ran. */
  aiResult: null as { fingerprint: string; scan_id: string; outcome: "fixed" | "hidden" | "open" } | null,
  /** Ask the report to open the fix dialog for the selected group (palette, F key). */
  fixRequest: 0,
  /** Ask the report to focus its search field (the / key). */
  searchRequest: 0,
  /** Explanation level shown in the detail (E key): what, then how an attacker uses it, then the fix. */
  explain: 0,
  /** Step of the example tour (D1), or null when it is not running. */
  tour: null as null | 0 | 1 | 2,
  /** The attack path shown (DK2), by its place in the list. */
  pathAt: 0,
});

export function t<K extends Key>(key: K, ...vars: ArgsOf<K>): string {
  return translate(app.lang, key, ...vars);
}

export function setLang(l: Lang) {
  app.lang = l;
  save("lp.lang", l);
}

export function setTheme(th: Theme) {
  app.theme = th;
  save("lp.theme", th);
}

export function setDensity(d: Density) {
  app.density = d;
  save("lp.density", d);
}

export function setZoom(z: Zoom) {
  app.zoom = z;
  save("lp.zoom", z);
}

/** One step bigger (+1) or smaller (-1), or back to 100 % (0). */
export function stepZoom(dir: -1 | 0 | 1) {
  if (dir === 0) return setZoom("1");
  const i = ZOOMS.indexOf(app.zoom);
  setZoom(ZOOMS[Math.max(0, Math.min(ZOOMS.length - 1, i + dir))]);
}

export function endTour() {
  app.tour = null;
  app.toured = true;
  save("lp.toured", "1");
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

/** True while a scan runs: navigation and drops wait for it. */
export function scanning(): boolean {
  return app.screen === "scanning" && !!app.run && !app.run.error;
}

export async function startScan(folder: FolderInfo) {
  if (scanning()) return;
  // S1: a 0.3 journal in the project is never used; say so.
  if (folder.legacy_tx) toast(t("tx.legacy"));
  const sameProject = app.folder?.project_id === folder.project_id;
  app.folder = folder;
  if (!sameProject) {
    app.resolved = [];
    app.filters = noFilters();
    app.pathAt = 0;
  }
  app.run = {
    folder,
    files: null,
    done: 0,
    total: 0,
    analyzers: [],
    analyzersTotal: 0,
    stage: "reading",
    error: null,
    cancelling: false,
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
    run.cancelling = false;
  }
}

/** Stops the scan in progress (D7). Older backends have no cancel: say so. */
export async function cancelScan() {
  const run = app.run;
  if (!run || run.error || run.cancelling) return;
  run.cancelling = true;
  try {
    await api.cancelScan();
  } catch (e) {
    run.cancelling = false;
    fail(e);
  }
}

/** The bundled example project (D1): copied to a temporary folder by Rust, then scanned. */
export async function openExample() {
  if (scanning()) return;
  try {
    const folder = await api.openExample();
    if (!app.toured) app.tour = 0;
    await startScan({ ...folder, example: true });
  } catch (e) {
    fail(e);
  }
}

export function showReport(report: Report, opts: { historic?: boolean; screen?: Screen } = {}) {
  const previous = app.report;
  app.report = report;
  app.historic = opts.historic ?? false;
  if (!opts.historic) app.fixInfo = null;
  const still = new Set(report.findings.map((f) => f.fingerprint));
  app.resolved = app.resolved.filter((r) => !still.has(r.finding.fingerprint));
  if (!app.selected || !report.findings.some((f) => f.rule_id === app.selected)) {
    app.selected = report.findings[0]?.rule_id ?? null;
  }
  keepPlace(report);
  const asked = app.aiCheck;
  app.aiCheck = null;
  if (asked) retested(report, previous, asked);
  // The project's overview first (DK1); a saved scan, the example's tour and a
  // folder with nothing to scan go straight to the report, which explains them.
  app.screen = opts.screen ?? (asked || opts.historic || app.tour !== null || report.status === "empty" ? "report" : "overview");
  setBaseline(report, previous);
}

/**
 * N1: the scan after the AI's change, for the problem the person asked about. Fixed:
 * marked fixed and verified, like an automatic fix. Hidden (a `lockpick-ignore` or a
 * setting made it go): said plainly, it is not a fix. Still there: shown again.
 */
function retested(report: Report, previous: Report | null, fp: string) {
  const was = previous?.findings.find((f) => f.fingerprint === fp);
  if (!was) return;
  const r = report.retest?.find((x) => x.fingerprint === fp);
  // No entry: still there with the same fingerprint, or gone before this scan (the
  // folder watch saved a scan in between, so Rust compared with that one): say nothing.
  const outcome = r?.outcome ?? (report.findings.some((f) => f.fingerprint === fp) ? "open" : null);
  if (!outcome) return;
  const place = outcome === "open" ? (r?.now ?? fp) : fp;
  if (outcome === "fixed") app.resolved = [...app.resolved, { finding: was, rule_id: was.rule_id, backup_id: "" }];
  app.aiResult = { fingerprint: place, scan_id: report.scan_id, outcome };
  toast(t(outcome === "fixed" ? "ai.fixed" : outcome === "hidden" ? "ai.hidden" : "ai.open"));
  if (outcome === "hidden") return;
  app.selected = was.rule_id;
  app.place = place;
  keepPlace(report);
}

/** N1: "Check again" after pasting the text into an AI tool. */
export async function checkAgain(f: Finding) {
  app.aiCheck = f.fingerprint;
  await rescan();
  // A scan that failed or was cancelled leaves nothing to compare.
  app.aiCheck = null;
}

/**
 * The scan right before `report` in its project's history. The one on screen a
 * moment ago when it is that scan (no disk read), else read from the history.
 */
function setBaseline(report: Report, previous: Report | null) {
  if (previous && previous.project_id === report.project_id && previous.scanned_at < report.scanned_at) {
    app.baseline = previous;
    return;
  }
  app.baseline = null;
  const pid = report.project_id;
  api
    .history(pid)
    .then(async (h) => {
      const i = h.findIndex((s) => s.id === report.scan_id);
      const before = i >= 0 ? h[i + 1] : undefined;
      if (!before) return;
      const loaded = await api.load(pid, before.id);
      if (app.report?.scan_id === report.scan_id) app.baseline = loaded.report;
    })
    .catch(() => {
      /* no deltas then; the report itself is fine */
    });
}

export function applyFixResult(before: Finding[], res: FixResult) {
  const verified = new Set(res.verified);
  const gone = before.filter((f) => verified.has(f.fingerprint));
  app.resolved = [
    ...app.resolved.filter((r) => !verified.has(r.finding.fingerprint)),
    ...gone.map((finding) => ({ finding, rule_id: res.rule_id, backup_id: res.backup_id })),
  ];
  app.baseline = app.report;
  app.report = res.report;
  app.historic = false;
  app.fixInfo = null;
  if (!res.report.findings.some((f) => f.rule_id === app.selected)) {
    app.selected = gone[0] ? gone[0].rule_id : (res.report.findings[0]?.rule_id ?? null);
    app.place = gone[0]?.fingerprint ?? null;
  }
  keepPlace(res.report);
}

/** The place shown stays if it still exists (or was just fixed), else the group's first. */
function keepPlace(report: Report) {
  const alive = (fp: string | null) =>
    !!fp && (report.findings.some((f) => f.fingerprint === fp) || app.resolved.some((r) => r.finding.fingerprint === fp));
  if (!alive(app.place)) app.place = report.findings.find((f) => f.rule_id === app.selected)?.fingerprint ?? null;
}

export function afterUndo(report: Report, backupId: string) {
  app.resolved = app.resolved.filter((r) => r.backup_id !== backupId);
  app.baseline = app.report;
  app.report = report;
  app.historic = false;
  app.fixInfo = null;
  keepPlace(report);
}

/**
 * A re-scan by the folder watch (D19). It replaces the report on screen only when that
 * is the latest scan of the same project, so the "new" marks and deltas compare with
 * what the user was just looking at. A saved scan or a scan in progress stays put.
 */
export function liveReport(report: Report) {
  if (!app.report || app.report.project_id !== report.project_id || app.historic || scanning()) return;
  if (report.scanned_at <= app.report.scanned_at) return;
  app.baseline = app.report;
  app.report = report;
  app.fixInfo = null;
  const still = new Set(report.findings.map((f) => f.fingerprint));
  app.resolved = app.resolved.filter((r) => !still.has(r.finding.fingerprint));
  if (!app.selected || !report.findings.some((f) => f.rule_id === app.selected)) {
    app.selected = report.findings[0]?.rule_id ?? null;
  }
  keepPlace(report);
}

export async function openProject(p: ProjectEntry) {
  try {
    const loaded = await api.load(p.id, p.last_scan_id);
    if (app.folder?.project_id !== p.id) {
      app.resolved = [];
      app.filters = noFilters();
    }
    app.folder = { path: p.path, name: p.remote ?? p.name, project_id: p.id, ...(p.remote ? { remote: { full_name: p.remote, branch: "", sha: "", private: true } } : {}) };
    showReport(loaded.report);
  } catch (e) {
    fail(e);
  }
}

export async function rescan() {
  if (!app.folder) return;
  // A GitHub repository's folder is temporary (DK5): download it again first.
  if (app.folder.remote) await scanRepo(app.folder.remote.full_name);
  else await startScan(app.folder);
}

/** Where a project is, for the title bar and the sidebar: a downloaded repository (DK5) shows its address and commit, not the temporary folder. */
export function folderWhere(f: FolderInfo): string {
  if (!f.remote) return f.path;
  const at = f.remote.sha ? ` @ ${f.remote.sha.slice(0, 7)}` : "";
  return `github.com/${f.remote.full_name}${at}`;
}

/** DK5: downloads a GitHub repository (Rust, no git) and scans it like a folder. */
export async function scanRepo(fullName: string) {
  if (scanning() || app.fetching) return;
  app.fetching = fullName;
  try {
    const folder = await api.githubFetch(fullName);
    app.fetching = null;
    await startScan(folder);
  } catch (e) {
    fail(e);
  } finally {
    app.fetching = null;
  }
}

/** Opens one finding of the report (the overview's "View"). */
export function showFinding(ruleId: string, fingerprint: string) {
  if (!app.report) return;
  app.selected = ruleId;
  app.place = fingerprint;
  app.filters = noFilters();
  app.detailOpen = true;
  go("report");
}

/** Navigation that respects a running scan. */
export function go(s: Screen) {
  if (scanning()) return;
  if (((s === "report" || s === "overview" || s === "paths" || s === "fixall") && !app.report) || ((s === "history" || s === "compare") && !app.folder)) return;
  app.screen = s;
}
