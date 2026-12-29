// SPDX-License-Identifier: AGPL-3.0-only
// The overview's "3 things to do now" and its predictions (DK1).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { afterFixAll, afterTodos, byScore, sparkPath, todos, trend, DAY } from "../overview.ts";
import { computeScorecard } from "../score.ts";

const fixture = JSON.parse(readFileSync(new URL("../../demo/fixture.json", import.meta.url), "utf8"));
const report = { ...fixture.report, status: "ok", scorecard: undefined };

const f = (rule_id, severity, category, autofix = false) => ({
  fingerprint: `${rule_id}-${Math.random()}`,
  rule_id,
  severity,
  category,
  autofix,
});

test("worst severity first, then the bigger gain", () => {
  const findings = [
    f("LP-CFG-001", "low", "config", true),
    f("LP-SUPA-001", "critical", "data", true),
    f("LP-SEC-004", "high", "secrets", true),
    f("LP-STRIPE-001", "critical", "payments"),
    f("LP-STRIPE-001", "critical", "payments"),
  ];
  const list = todos({ findings, status: "ok" });
  assert.deepEqual(
    list.map((t) => t.group.rule_id),
    // Two criticals in payments hold the overall score down more than one in data.
    ["LP-STRIPE-001", "LP-SUPA-001", "LP-SEC-004"],
  );
  assert.deepEqual(
    list.map((t) => t.handoff),
    ["manual", "auto", "rotate"],
  );
  for (const t of list) assert.ok(t.after > t.before, `${t.group.rule_id} raises its category`);
});

test("the predictions are the score of the findings left", () => {
  const list = todos(report);
  assert.equal(list.length, 3);
  const ids = new Set(list.map((t) => t.group.rule_id));
  const left = computeScorecard(report.findings.filter((x) => !ids.has(x.rule_id)));
  const next = afterTodos(report, list);
  assert.deepEqual([next.score, next.grade], [left.overall, left.grade]);
  assert.equal(next.capped, left.overall < 100 && left.overall === Math.min(...left.categories.map((c) => c.score)) + 25);
  const all = afterFixAll(report);
  const noAuto = computeScorecard(report.findings.filter((x) => !x.autofix));
  for (const c of noAuto.categories) assert.equal(all.get(c.id), c.score);
});

test("an empty folder has nothing to do", () => {
  assert.deepEqual(todos({ findings: [], status: "empty" }), []);
});

test("categories worst first", () => {
  assert.deepEqual(
    byScore([{ id: "data", score: 60 }, { id: "auth", score: 35 }, { id: "config", score: 81 }]).map((c) => c.id),
    ["auth", "data", "config"],
  );
});

test("trend: only the last 30 days, oldest first", () => {
  const now = 100 * DAY;
  const h = [
    { scanned_at: now, score: 58 },
    { scanned_at: now - 10 * DAY, score: 50 },
    { scanned_at: now - 29 * DAY, score: 46 },
    { scanned_at: now - 40 * DAY, score: 10 },
  ];
  assert.deepEqual(trend(h, now), { points: [46, 50, 58], delta: 12 });
  assert.equal(trend(h.slice(0, 1), now), null);
  assert.match(sparkPath([0, 100], 100, 20, 0), /^M0\.0 20\.0 L100\.0 0\.0$/);
});
