// SPDX-License-Identifier: AGPL-3.0-only
// What's new (DK0): the entries of whats-new.json, and when to show one. The
// entry of the running version shows once, on the first start after an update;
// a fresh install starts without it (nothing changed for someone who never saw
// the old app). Pure: the entries come in as an argument (news-data.ts loads
// the JSON for the app), so `node --test` loads this file as is.

export interface Text {
  pt: string;
  en: string;
}
export type Picture = "overview" | "path" | "fix";
export interface NewsCard {
  picture: Picture;
  title: Text;
  body: Text;
}
export interface NewsEntry {
  version: string;
  date: string;
  title: Text;
  lead: Text;
  cards: NewsCard[];
  notes: { pt: string[]; en: string[] };
}

/** "0.3.1" -> "0.3": entries are per minor version. */
export function minor(version: string): string {
  return version.split(/[.-]/).slice(0, 2).join(".");
}

export function entryFor(entries: NewsEntry[], version: string): NewsEntry | null {
  return entries.find((e) => e.version === minor(version)) ?? null;
}

/**
 * The entry to show now, or null. `seen` is the last minor version whose news
 * was shown (or skipped on a fresh install); `usedBefore` says an older copy of
 * the app ran here (it saved settings or projects).
 */
export function toShow(entries: NewsEntry[], version: string, seen: string | null, usedBefore: boolean): NewsEntry | null {
  const e = entryFor(entries, version);
  if (!e) return null;
  if (seen === e.version) return null;
  if (seen === null && !usedBefore) return null;
  return e;
}
