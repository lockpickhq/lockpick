// SPDX-License-Identifier: AGPL-3.0-only
// Errors and edge states (D7): each error code (docs/adr/0002 section 2) gets its
// own title, a sentence that says what to do, a mark and the actions that make
// sense. The engine's own message stays available as the detail line.

import type { IconName } from "../components/icons";
import { translate, type Lang } from "./i18n";
import type { AppError } from "./types";

export type Action = "retry" | "choose" | "example" | "back" | "copy" | "recover" | "settings";

export interface Edge {
  icon: IconName;
  tone: "neutral" | "warn" | "error" | "ok";
  title: string;
  body: string;
  /** First is the main action. */
  actions: Action[];
}

/** Codes with their own text; anything else is "other" (the ADR's rule). */
const KNOWN = [
  "cancelled",
  "not-found",
  "not-a-folder",
  "permission",
  "not-authorized",
  "not-utf8",
  "too-many-files",
  "stale-plan",
  "conflict",
  "edited-since",
  "pending-tx",
  "no-autofix",
  "network-off",
  "offline",
  "keychain",
  "github-auth",
  "connect-cancelled",
] as const;
type Known = (typeof KNOWN)[number];

export function known(code: string | undefined): Known | "other" {
  return (KNOWN as readonly string[]).includes(code ?? "") ? (code as Known) : "other";
}

const LOOK: Record<Known | "other", Pick<Edge, "icon" | "tone" | "actions">> = {
  cancelled: { icon: "close", tone: "neutral", actions: ["retry", "back"] },
  "not-found": { icon: "folder", tone: "warn", actions: ["choose", "back"] },
  "not-a-folder": { icon: "folder", tone: "warn", actions: ["choose", "back"] },
  permission: { icon: "lock", tone: "warn", actions: ["retry", "choose"] },
  "not-authorized": { icon: "lock", tone: "warn", actions: ["choose", "back"] },
  "not-utf8": { icon: "warning", tone: "warn", actions: ["back"] },
  "too-many-files": { icon: "warning", tone: "warn", actions: ["choose", "back"] },
  "stale-plan": { icon: "rescan", tone: "warn", actions: ["retry"] },
  conflict: { icon: "warning", tone: "warn", actions: ["back"] },
  "edited-since": { icon: "edit", tone: "warn", actions: ["back"] },
  "pending-tx": { icon: "undo", tone: "warn", actions: ["recover", "back"] },
  "no-autofix": { icon: "info", tone: "neutral", actions: ["back"] },
  // S8: network and account states, each with the action that solves it.
  "network-off": { icon: "lock", tone: "neutral", actions: ["settings", "back"] },
  offline: { icon: "warning", tone: "warn", actions: ["retry", "back"] },
  keychain: { icon: "lock", tone: "warn", actions: ["back", "copy"] },
  "github-auth": { icon: "lock", tone: "warn", actions: ["retry", "back"] },
  "connect-cancelled": { icon: "close", tone: "neutral", actions: ["retry", "back"] },
  other: { icon: "error", tone: "error", actions: ["retry", "copy"] },
};

export function edgeFor(lang: Lang, e: AppError): Edge {
  const k = known(e.code);
  return { ...LOOK[k], title: translate(lang, `err.${k}.title`), body: translate(lang, `err.${k}.body`) };
}

/** Every code the page gives its own state (S8: the test checks Rust's list against it). */
export const KNOWN_CODES: readonly string[] = KNOWN;

/**
 * Title and text for an error shown inline (fix dialog, error toast). Rust
 * sends every message in both languages (S8); its technical text comes
 * apart, as copyable details.
 */
export function errorText(lang: Lang, e: AppError): { title: string; body: string; detail: string | null } {
  const k = known(e.code);
  const detail = e.detail ?? null;
  if (k === "other") return { title: translate(lang, "err.generic"), body: e[lang], detail };
  // A cancelled scan has its own screen; here it is any question the user said no to.
  const title = k === "cancelled" ? translate(lang, "err.cancelled.short") : translate(lang, `err.${k}.title`);
  return { title, body: e[lang] || translate(lang, `err.${k}.body`), detail };
}
