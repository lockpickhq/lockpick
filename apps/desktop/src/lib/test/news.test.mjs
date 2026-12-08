// SPDX-License-Identifier: AGPL-3.0-only
// When "What's new" shows (DK0), and that every entry is complete in both languages.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

import { minor, toShow } from "../news.ts";

const data = JSON.parse(readFileSync(new URL("../whats-new.json", import.meta.url), "utf8"));
const v = data.versions;

test("shows once after an update, never on a fresh install", () => {
  assert.equal(minor("0.3.1-beta.2"), "0.3");
  assert.equal(toShow(v, "0.3.0", null, true)?.version, "0.3");
  assert.equal(toShow(v, "0.3.2", "0.2", true)?.version, "0.3");
  assert.equal(toShow(v, "0.3.0", "0.3", true), null);
  assert.equal(toShow(v, "0.3.0", null, false), null);
  assert.equal(toShow(v, "0.2.0", null, true), null);
});

test("every entry has 3 cards and its text in pt and en", () => {
  const pictures = new Set(["overview", "path", "fix"]);
  for (const e of data.versions) {
    assert.match(e.version, /^\d+\.\d+$/);
    assert.equal(e.cards.length, 3, e.version);
    for (const t of [e.title, e.lead, ...e.cards.flatMap((c) => [c.title, c.body])]) {
      assert.ok(t.pt?.trim() && t.en?.trim(), JSON.stringify(t));
    }
    for (const c of e.cards) assert.ok(pictures.has(c.picture), c.picture);
    assert.equal(e.notes.pt.length, e.notes.en.length, `${e.version} notes`);
  }
});
