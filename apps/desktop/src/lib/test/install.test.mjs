// SPDX-License-Identifier: AGPL-3.0-only
// X9: when the first-run network question and the "this version is old" reminder show.
import { test } from "node:test";
import assert from "node:assert/strict";

import { FIRST_RUN, needsAsk, readSnooze, showStale, snoozeUntil, SNOOZE_DAYS } from "../install.ts";

const feature = (id, asked, enabled = false) => ({ id, asked, enabled, hosts: [], purpose: { en: "", pt: "" }, sends: { en: "", pt: "" } });

test("asks once, before anything was answered", () => {
  // Not loaded yet: nothing to ask about.
  assert.equal(needsAsk([]), false);
  // A fresh install, or an older one that never touched the switches.
  assert.equal(needsAsk([feature("updates", false), feature("advisory-db", false), feature("github", false)]), true);
  // Any answer, on or off, means the user already chose.
  assert.equal(needsAsk([feature("updates", true), feature("advisory-db", false), feature("github", false)]), false);
  assert.equal(needsAsk([feature("updates", false), feature("advisory-db", false), feature("github", true, true)]), false);
});

test("the first run asks only about what it can turn on by itself", () => {
  assert.deepEqual(FIRST_RUN, ["updates", "advisory-db"]);
});

test("the reminder follows the build's age and the user's snooze", () => {
  const now = Date.UTC(2027, 2, 1);
  const old = { version: "0.5.0", engine: "", rules: 0, advisories: 0, built: "2026-12-01", stale: true };
  const fresh = { ...old, built: "2027-02-20", stale: false };
  assert.equal(showStale(null, null, now), false);
  assert.equal(showStale(fresh, null, now), false);
  // An older backend says nothing about the build: no reminder.
  assert.equal(showStale({ version: "0.3.1", engine: "", rules: 0, advisories: 0 }, null, now), false);
  assert.equal(showStale(old, null, now), true);
  // "Not now" puts it off for SNOOZE_DAYS, then it comes back.
  const until = snoozeUntil(now);
  assert.equal(until - now, SNOOZE_DAYS * 24 * 60 * 60 * 1000);
  assert.equal(showStale(old, until, now), false);
  assert.equal(showStale(old, until, until - 1), false);
  assert.equal(showStale(old, until, until), true);
  // A snooze further off than one (the clock went back) does not hold.
  assert.equal(showStale(old, snoozeUntil(now) + 1, now), true);
});

test("a stored snooze is a number or nothing", () => {
  assert.equal(readSnooze(null), null);
  assert.equal(readSnooze(""), null);
  assert.equal(readSnooze("abc"), null);
  assert.equal(readSnooze("-5"), null);
  assert.equal(readSnooze("1e30"), null);
  assert.equal(readSnooze("1798761600000"), 1798761600000);
});
