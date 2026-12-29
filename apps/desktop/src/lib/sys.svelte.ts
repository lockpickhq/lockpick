// SPDX-License-Identifier: AGPL-3.0-only
// What the sidebar's foot shows (DK1): the advisory base the scans use and which
// network features are on. Settings changes both and writes them back here.

import { api } from "./api";
import type { DbStatus, NetFeature, UpdateInfo } from "./types";

export const sys = $state({
  net: [] as NetFeature[],
  db: null as DbStatus | null,
  /** A newer release, found by the background check or by "Check now". */
  update: null as UpdateInfo | null,
});

export function refreshSys() {
  api.privacy().then(
    (l) => (sys.net = l),
    () => {},
  );
  api.dbStatus().then(
    (s) => (sys.db = s),
    () => {},
  );
}

/** DD/MM in Portuguese, MM/DD in English. */
export function shortDate(lang: "pt" | "en", iso: string): string {
  return new Date(`${iso}T00:00:00Z`).toLocaleDateString(lang === "pt" ? "pt-BR" : "en-US", { day: "2-digit", month: "2-digit", timeZone: "UTC" });
}
