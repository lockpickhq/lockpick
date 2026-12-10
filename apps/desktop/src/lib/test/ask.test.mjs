// SPDX-License-Identifier: AGPL-3.0-only
import { test } from "node:test";
import assert from "node:assert/strict";
import { rulesCache } from "../ask.ts";

test("one load per language", async () => {
  const calls = [];
  const get = rulesCache(async (lang) => (calls.push(lang), [lang]));
  assert.deepEqual(await get("pt"), ["pt"]);
  assert.deepEqual(await get("pt"), ["pt"]);
  assert.deepEqual(await get("en"), ["en"]);
  assert.deepEqual(calls, ["pt", "en"]);
});

test("a failed load is not remembered: the next try loads again", async () => {
  let fail = true;
  let calls = 0;
  const get = rulesCache(async () => {
    calls++;
    if (fail) throw new Error("refused");
    return ["LP-SUPA-001"];
  });
  await assert.rejects(get("pt"), /refused/);
  fail = false;
  assert.deepEqual(await get("pt"), ["LP-SUPA-001"]);
  assert.equal(calls, 2);
});
