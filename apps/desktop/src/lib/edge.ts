// SPDX-License-Identifier: AGPL-3.0-only
// Errors and edge states (D7): each error code (docs/adr/0002 section 2) gets its
// own title, a sentence that says what to do, a mark and the actions that make
// sense. The engine's own message stays available as the detail line.

import type { IconName } from "../components/icons";
import { translate, type Lang } from "./i18n";
import type { AppError } from "./types";

export type Action = "retry" | "choose" | "example" | "back" | "copy" | "recover";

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
  other: { icon: "error", tone: "error", actions: ["retry", "copy"] },
};

export function edgeFor(lang: Lang, e: AppError): Edge {
  const k = known(e.code);
  return { ...LOOK[k], title: translate(lang, `err.${k}.title`), body: translate(lang, `err.${k}.body`) };
}

/** Title and text for an error shown inline (fix dialog, error toast). */
export function errorText(lang: Lang, e: AppError): { title: string; body: string } {
  const k = known(e.code);
  // With no code, the engine's own message is the best explanation there is.
  if (k === "other") return { title: translate(lang, "err.generic"), body: e[lang] };
  return { title: translate(lang, `err.${k}.title`), body: translate(lang, `err.${k}.body`) };
}
