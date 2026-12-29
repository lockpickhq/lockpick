// SPDX-License-Identifier: AGPL-3.0-only
// The mirror of the engine's score must give the engine's numbers
// (crates/engine/src/model.rs, category_score_is_logarithmic_and_never_saturates).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { categoryOf, categoryTenths, computeScorecard, deltas, grade } from "../score.ts";

const score = (sevs) => Math.floor((categoryTenths(sevs) + 5) / 10);
const n = (s, k) => Array(k).fill(s);

test("one finding alone: 40 / 57 / 77 / 91 / 100", () => {
  assert.equal(score([]), 100);
  assert.equal(score(["critical"]), 40);
  assert.equal(score(["high"]), 57);
  assert.equal(score(["medium"]), 77);
  assert.equal(score(["low"]), 91);
  assert.equal(score(["info"]), 100);
});

test("every fix moves the score: whole points up to 5, tenths up to 25", () => {
  for (const s of ["critical", "high", "medium", "low"]) {
    for (let k = 1; k <= 25; k++) assert.ok(categoryTenths(n(s, k - 1)) > categoryTenths(n(s, k)), `${s} ${k}`);
    for (let k = 1; k <= 5; k++) assert.ok(score(n(s, k - 1)) > score(n(s, k)), `${s} ${k}`);
    assert.ok(score(n(s, 1000)) > 0);
  }
});

test("grades follow v0.1", () => {
  assert.deepEqual([97, 96, 90, 75, 60, 40, 39].map(grade), ["A+", "A", "A", "B", "C", "D", "F"]);
});

test("format 1 stack names and rule ids map to categories", () => {
  assert.equal(categoryOf("supabase", "LP-SUPA-001"), "data");
  assert.equal(categoryOf("nextjs", "LP-API-001"), "auth");
  assert.equal(categoryOf("ai-cost", "LP-X-001"), "ai-cost");
  assert.equal(categoryOf("weird", "LP-STRIPE-001"), "payments");
  assert.equal(categoryOf("weird", "LP-ZZZ-001"), "other");
});

test("the scorecard matches the engine's, when the fixture recorded one", (t) => {
  // Fixtures recorded before the v0.2 IPC (docs/adr/0002) carry the v0.1 score,
  // which saturated at 0; those only show the mirror gives a real, rising score.
  const fx = JSON.parse(readFileSync(new URL("../../demo/fixture.json", import.meta.url), "utf8"));
  const [before, after] = [fx.report, fx.fix.report].map((r) => computeScorecard(r.findings));
  assert.ok(after.overall > before.overall, "the recorded fix raises the overall score");
  if (!fx.report.scorecard) return t.skip("fixture predates the v0.2 scorecard: regenerate after #13");
  for (const r of [fx.report, fx.fix.report]) {
    // The engine also lists a category whose rules ran and found nothing (ai-cost).
    const card = computeScorecard(r.findings, false, r.scorecard.categories.map((c) => c.id));
    assert.deepEqual(card, r.scorecard, r.scan_id);
    assert.equal(card.overall, r.score, r.scan_id);
  }
});

test("an empty folder has no score", () => {
  assert.deepEqual(computeScorecard([], true), { overall: null, grade: null, categories: [] });
});

test("delta uses tenths when the whole score did not move", () => {
  const before = computeScorecard(n("critical", 30).map((severity) => ({ severity, category: "data", rule_id: "LP-SUPA-001" })));
  const after = computeScorecard(n("critical", 29).map((severity) => ({ severity, category: "data", rule_id: "LP-SUPA-001" })));
  const d = deltas(after, before).find((c) => c.id === "data");
  assert.ok(d.delta > 0 && d.delta < 1, String(d.delta));
  assert.equal(deltas(after, null)[0].before, null);
});

test("a category that ran and found nothing stays in the mean", () => {
  const one = [{ severity: "critical", category: "data", rule_id: "LP-SUPA-001" }];
  const without = computeScorecard(one);
  const withAi = computeScorecard(one, false, ["ai-cost"]);
  assert.equal(withAi.categories.find((c) => c.id === "ai-cost").score, 100);
  assert.ok(withAi.overall >= without.overall);
});
