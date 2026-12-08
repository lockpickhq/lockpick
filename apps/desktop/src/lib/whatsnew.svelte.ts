// SPDX-License-Identifier: AGPL-3.0-only
// What's new (DK0): opens the dialog of the running version once, on the first
// start after an update, and remembers that it did. When to show is news.ts.

import { entries } from "./news-data";
import { minor, toShow, type NewsEntry } from "./news";

const SEEN = "lp.news";

export const news = $state({
  /** The entry the dialog shows, or null when it is closed. */
  open: null as NewsEntry | null,
  /** The catalog drives the dialog itself: the start-up check stays out of its way. */
  skip: false,
});

function read(): string | null {
  try {
    return localStorage.getItem(SEEN);
  } catch {
    return null;
  }
}

function write(v: string) {
  try {
    localStorage.setItem(SEEN, v);
  } catch {
    /* it shows again next time, which is harmless */
  }
}

/** An older copy of the app saved a setting here (every key of it starts "lp."). */
function settingsSaved(): boolean {
  try {
    return Object.keys(localStorage).some((k) => k.startsWith("lp.") && k !== SEEN);
  } catch {
    return false;
  }
}

/**
 * Called once the app knows its version and the saved projects. A fresh install
 * marks the version seen without showing it; after an update the entry opens,
 * and is marked seen right away so a crash does not bring it back.
 */
export function checkNews(version: string, hasProjects: boolean) {
  if (news.skip) return;
  const seen = read();
  const e = toShow(entries, version, seen, hasProjects || settingsSaved());
  if (e) news.open = e;
  if (seen !== minor(version) && entries.some((x) => x.version === minor(version))) write(minor(version));
}

export function closeNews() {
  news.open = null;
}

export { entries };
