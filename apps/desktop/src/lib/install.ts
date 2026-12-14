// SPDX-License-Identifier: AGPL-3.0-only
// X9: when the first-run network question and the "this version is old"
// reminder show. Neither connects anywhere: the question only records switches
// (Rust holds them), and the age comes from the build's date (app_info).

import type { AppInfo, NetFeature, NetFeatureId } from "./types";

/** What the first run asks about. GitHub turns on when the user connects it. */
export const FIRST_RUN: NetFeatureId[] = ["updates", "advisory-db"];

/** True until the user has answered for any network feature (a fresh install, or one that never chose). */
export function needsAsk(net: NetFeature[]): boolean {
  return net.length > 0 && !net.some((f) => f.asked);
}

/** "Not now" on the reminder puts it off for this long. */
export const SNOOZE_DAYS = 14;
const DAY = 24 * 60 * 60 * 1000;

export function snoozeUntil(now: number): number {
  return now + SNOOZE_DAYS * DAY;
}

/**
 * The reminder shows for an old build, unless the user put it off and the time
 * has not come. A time further off than one snooze (the clock went back) does
 * not count, so the reminder cannot be put off for good by accident.
 */
export function showStale(info: AppInfo | null, snoozedUntil: number | null, now: number): boolean {
  if (info?.stale !== true) return false;
  return snoozedUntil === null || now >= snoozedUntil || snoozedUntil > snoozeUntil(now);
}

/** A stored "until" time, or null for anything that is not one. */
export function readSnooze(v: string | null): number | null {
  if (v === null || !/^\d{1,15}$/.test(v)) return null;
  return Number(v);
}
