// SPDX-License-Identifier: AGPL-3.0-only
// The only door to the Rust side. In a plain browser (dev only) it falls back
// to recorded engine output, so screens can be previewed and captured.

import { Channel, invoke } from "@tauri-apps/api/core";
import type {
  AppError,
  AppInfo,
  BackupStatus,
  DbStatus,
  DbUpdate,
  DeviceCode,
  FixAllPreview,
  FixPreview,
  FixResult,
  FolderInfo,
  GithubStatus,
  LeakCheck,
  Loaded,
  NetFeature,
  NetFeatureId,
  ProjectEntry,
  PullResult,
  Progress,
  Recovered,
  RepoList,
  Report,
  ScanSummary,
  UpdateChannel,
  UpdateInfo,
  UpdateProgress,
  WatchState,
  WatchUpdate,
  ChatRuleRaw,
} from "./types";

export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (inTauri) return invoke<T>(cmd, args);
  if (import.meta.env.DEV) {
    const demo = await import("../demo/mock");
    return demo.call<T>(cmd, args);
  }
  throw { en: "Lockpick must run inside its desktop app.", pt: "O Lockpick precisa rodar no app desktop." };
}

export function asError(e: unknown): AppError {
  if (e && typeof e === "object" && "en" in e && "pt" in e) return e as AppError;
  const s = String(e);
  return { en: s, pt: s };
}

/** The error's code (docs/adr/0002 section 2); unknown or missing is "other". */
export function codeOf(e: AppError | null | undefined): string {
  return e?.code ?? "other";
}

export const api = {
  pickFolder: () => call<FolderInfo | null>("pick_folder"),
  inspectFolder: (path: string) => call<FolderInfo>("inspect_folder", { path }),
  scan(path: string, onProgress: (p: Progress) => void): Promise<Report> {
    if (inTauri) {
      const ch = new Channel<Progress>();
      ch.onmessage = onProgress;
      return invoke<Report>("scan_project", { path, onProgress: ch });
    }
    return call<Report>("scan_project", { path, onProgress });
  },
  projects: () => call<ProjectEntry[]>("list_projects"),
  history: (projectId: string) => call<ScanSummary[]>("list_history", { projectId }),
  load: (projectId: string, scanId: string) => call<Loaded>("load_scan", { projectId, scanId }),
  forget: (projectId: string) => call<unknown>("forget_project", { projectId }),
  cancelScan: () => call<void>("cancel_scan"),
  openExample: () => call<FolderInfo>("open_example"),
  /** S1: Rust lists what it puts back in a system dialog and recovers only after the user says yes. */
  txRecover: (path: string, lang: string) => call<Recovered[]>("tx_recover", { path, lang }),
  /** S2: one secret the reviewed fix hides in its diff, by index; `ruleId` for one rule, else the "Fix all" rules. */
  fixReveal: (path: string, token: string, index: number, plan: { ruleId?: string; rules?: string[] }) =>
    call<string>("fix_reveal", { path, token, index, ruleId: plan.ruleId ?? null, rules: plan.rules ?? null }),
  /** S4, S6: where the backup key is (keychain or file, and why), and how many scans are kept. */
  backupStatus: () => call<BackupStatus>("backup_status"),
  historySetLimit: (limit: number) => call<BackupStatus>("history_set_limit", { limit }),
  /** The window starts hidden and shows on this, after the first paint (D29). */
  windowReady: () => call<void>("window_ready"),
  /** The title bar's own buttons and drag (DK1); the page has no window permission. */
  windowControl: (action: "minimize" | "toggle-maximize" | "close" | "drag") => call<void>("window_control", { action }),
  fixPreview: (path: string, ruleId: string) => call<FixPreview>("fix_preview", { path, ruleId }),
  fixApply: (path: string, ruleId: string, token: string) =>
    call<FixResult>("fix_apply", { path, ruleId, token }),
  /** "Fix all" (DK3): `rules` are the ones kept; none for every rule with a fix. */
  fixAllPreview: (path: string, rules?: string[]) => call<FixAllPreview>("fix_all_preview", { path, rules: rules ?? null }),
  fixAllApply: (path: string, rules: string[] | undefined, token: string) =>
    call<FixResult>("fix_all_apply", { path, rules: rules ?? null, token }),
  /** GitHub (DK4): the device flow and the token are Rust's; the page sees the code and the login. */
  githubStatus: () => call<GithubStatus>("github_status"),
  githubConnect: () => call<DeviceCode>("github_connect"),
  githubWait: () => call<GithubStatus>("github_wait"),
  githubCancel: () => call<void>("github_cancel"),
  githubDisconnect: () => call<GithubStatus>("github_disconnect"),
  githubRepos: () => call<RepoList>("github_repos"),
  /** GitHub's own pages, by name: the device page, the App's install page, the authorizations page. */
  githubOpen: (page: "device" | "install" | "authorizations") => call<void>("github_open", { page }),
  /** DK6: a pull request's page; Rust builds the URL from the repository and the number. */
  githubOpenPull: (repo: string, number: number) => call<void>("github_open", { page: "pull", repo, number }),
  /** DK6: the reviewed "Fix all" (same rules and token as fix_all_apply) as a pull request on GitHub. */
  githubOpenPr: (path: string, rules: string[] | undefined, token: string, lang: string) =>
    call<PullResult>("github_open_pr", { path, rules: rules ?? null, token, lang }),
  /** DK5: the newest commit of the default branch, downloaded (no git) into a temporary folder, ready to scan. */
  githubFetch: (fullName: string) => call<FolderInfo>("github_fetch", { fullName }),
  /** DK10: is the leaked value of this finding still in the files and in the git history? */
  leakCheck: (path: string, fingerprint: string) => call<LeakCheck>("leak_check", { path, fingerprint }),
  /** DK10: the provider's key page, in the system browser. Rust holds the URLs; the page names the provider. */
  openProvider: (id: string) => call<void>("open_provider", { id }),
  fixUndo: (backupId: string) => call<Report>("fix_undo", { backupId }),
  /** Rendered and saved in Rust, where the user picks the path. */
  exportReport: (projectId: string, scanId: string, format: "html" | "pdf" | "sarif" | "json", lang: string) =>
    call<string | null>("export_report", { projectId, scanId, format, lang }),
  print: () => call<void>("print_report"),
  info: () => call<AppInfo>("app_info"),
  /** The tray icon shows this scan's grade; Rust reads it from the history and warns once when it got worse (0.3.1). */
  trayShow: (projectId: string, scanId: string, lang: string) => call<void>("tray_show", { projectId, scanId, lang }),
  /** "Ask Lockpick" (0.3.1): the built-in rules, for the chat core. Local: no request. */
  chatRules: (lang: string) => call<ChatRuleRaw[]>("chat_rules", { lang }),
  /** Network features and their switches (D26). Rust does the connecting. */
  privacy: () => call<NetFeature[]>("privacy_list"),
  setPrivacy: (id: NetFeatureId, enabled: boolean) => call<NetFeature[]>("privacy_set", { id, enabled }),
  updateCheck: () => call<UpdateInfo | null>("update_check"),
  /** D23: Rust downloads what the last check found, verifies the signature, installs and restarts. */
  updateInstall(onProgress: (p: UpdateProgress) => void): Promise<void> {
    if (inTauri) {
      const ch = new Channel<UpdateProgress>();
      ch.onmessage = onProgress;
      return invoke<void>("update_install", { onProgress: ch });
    }
    return call<void>("update_install", { onProgress });
  },
  setUpdateChannel: (channel: UpdateChannel) => call<void>("update_set_channel", { channel }),
  /** The advisory base (F7); updating goes through the `advisory-db` switch. */
  dbStatus: () => call<DbStatus>("db_status"),
  dbUpdate: () => call<DbUpdate>("db_update"),
  /** Folder watch (D19): Rust watches, re-scans and notifies; the page only shows it. */
  watchStart: (path: string, lang: string) => call<WatchState>("watch_start", { path, lang }),
  watchStop: (path: string) => call<void>("watch_stop", { path }),
  watchList: () => call<WatchState[]>("watch_list"),
  watchSetNotify: (enabled: boolean, lang: string) => call<void>("watch_set_notify", { enabled, lang }),
  watchGetNotify: () => call<boolean>("watch_get_notify"),
};

/** The folder watch's events (D19): its state after every step, and each re-scan that changed something. */
export async function onWatch(handlers: {
  state: (s: WatchState) => void;
  update: (u: WatchUpdate) => void;
}): Promise<() => void> {
  if (!inTauri) {
    if (!import.meta.env.DEV) return () => {};
    const demo = await import("../demo/mock");
    return demo.onWatch(handlers);
  }
  const { listen } = await import("@tauri-apps/api/event");
  const offs = await Promise.all([
    listen<WatchState>("watch-state", (e) => handlers.state(e.payload)),
    listen<WatchUpdate>("watch-update", (e) => handlers.update(e.payload)),
  ]);
  return () => offs.forEach((off) => off());
}

/** The background check (updates on) found a newer release. */
export async function onUpdateAvailable(handler: (u: UpdateInfo) => void): Promise<() => void> {
  if (!inTauri) return () => {};
  const { listen } = await import("@tauri-apps/api/event");
  return listen<UpdateInfo>("update-available", (e) => handler(e.payload));
}

/** A folder handed to the app from outside (dropped on its icon, D24): already authorized. */
export async function onOpenFolder(handler: (f: FolderInfo) => void): Promise<() => void> {
  if (!inTauri) return () => {};
  const { listen } = await import("@tauri-apps/api/event");
  return listen<FolderInfo>("open-folder", (e) => handler(e.payload));
}

/** Folder drops on the window (Tauri's own drag-and-drop, real paths). */
export async function onFolderDrop(handlers: {
  over: (on: boolean) => void;
  drop: (path: string) => void;
}): Promise<() => void> {
  if (!inTauri) return () => {};
  const { getCurrentWebview } = await import("@tauri-apps/api/webview");
  return getCurrentWebview().onDragDropEvent((e) => {
    const p = e.payload;
    if (p.type === "enter" || p.type === "over") handlers.over(true);
    else if (p.type === "leave") handlers.over(false);
    else if (p.type === "drop") {
      handlers.over(false);
      if (p.paths.length) handlers.drop(p.paths[0]);
    }
  });
}
