// SPDX-License-Identifier: AGPL-3.0-only
// Tauri isolation hook (S18, ADR 0002 section 5): a convenience filter, not
// a security boundary. Only the commands of ADR 0002 and the event/channel
// plumbing of @tauri-apps/api are forwarded as sent. A script already in
// the page can get around it (Tauri encrypts the arguments, not the command
// name, and has no replay protection), so the boundary is Rust: Tauri's
// access control (capabilities/main.json) and the checks in every command.
"use strict";

const COMMANDS = new Set([
  "pick_folder",
  "inspect_folder",
  "scan_project",
  "cancel_scan",
  "open_example",
  "list_projects",
  "list_history",
  "load_scan",
  "forget_project",
  "fix_preview",
  "fix_apply",
  "fix_all_preview",
  "fix_all_apply",
  "github_status",
  "github_connect",
  "github_wait",
  "github_cancel",
  "github_disconnect",
  "github_repos",
  "github_open",
  "github_fetch",
  "github_open_pr",
  "leak_check",
  "open_provider",
  "fix_undo",
  "tx_recover",
  "fix_reveal",
  "history_set_limit",
  "watch_start",
  "watch_stop",
  "watch_list",
  "watch_set_notify",
  "watch_get_notify",
  "backup_status",
  "backup_set_retention",
  "privacy_list",
  "privacy_set",
  "update_check",
  "update_install",
  "update_set_channel",
  "db_status",
  "db_update",
  "export_report",
  "print_report",
  "app_info",
  "window_ready",
  "window_control",
  "tray_show",
  "chat_rules",
]);

// Internal commands @tauri-apps/api uses for events and channels.
const PLUMBING = /^plugin:(event|__TAURI_CHANNEL__)\|[a-z_]+$/;

// Paths and ids are short. Reports are rendered in Rust, never sent by the page.
const MAX_STRING = 32 * 1024;

function saneArgs(payload) {
  if (payload === null || payload === undefined) return true;
  if (typeof payload !== "object" || Array.isArray(payload)) return false;
  for (const value of Object.values(payload)) {
    if (typeof value !== "string") continue;
    if (value.includes("\0")) return false;
    if (value.length > MAX_STRING) return false;
  }
  return true;
}

// A refused message still reaches Rust, renamed to a command that does not
// exist, so the caller's promise rejects with "not allowed" instead of
// hanging. Its arguments are dropped.
const REFUSED = "lockpick_refused_by_isolation";

window.__TAURI_ISOLATION_HOOK__ = (payload) => {
  const cmd = payload && payload.cmd;
  const allowed =
    typeof cmd === "string" &&
    (PLUMBING.test(cmd) || (COMMANDS.has(cmd) && saneArgs(payload.payload)));
  if (allowed) return payload;
  return { ...payload, cmd: REFUSED, payload: {} };
};
