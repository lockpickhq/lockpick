// SPDX-License-Identifier: AGPL-3.0-only
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { applyFilters, facets, fold, group, noFilters, stacksOf } from "../groups.ts";

const fx = JSON.parse(readFileSync(new URL("../../demo/fixture.json", import.meta.url), "utf8"));
const findings = fx.report.findings;

test("one group per rule, worst first, every finding kept", () => {
  const g = group(findings);
  assert.equal(new Set(findings.map((f) => f.rule_id)).size, g.length);
  assert.equal(g.reduce((n, x) => n + x.findings.length, 0), findings.length);
  const rank = { critical: 0, high: 1, medium: 2, low: 3, info: 4 };
  for (let i = 1; i < g.length; i++) assert.ok(rank[g[i - 1].severity] <= rank[g[i].severity]);
  assert.ok(g.length < findings.length, "the example has repeated rules");
});

test("search folds accents and case, and narrows a group to the matching places", () => {
  const g = group(findings);
  const multi = g.find((x) => x.findings.length > 1);
  const file = multi.findings[0].file;
  const out = applyFilters(g, { ...noFilters(), query: file.toUpperCase() }, "pt", null);
  const hit = out.find((x) => x.rule_id === multi.rule_id);
  assert.ok(hit);
  assert.ok(hit.findings.every((f) => f.file === file));
  assert.equal(fold("Configuração"), "configuracao");
  assert.deepEqual(applyFilters(g, { ...noFilters(), query: "zzz-nothing" }, "pt", null), []);
  const byRule = applyFilters(g, { ...noFilters(), query: multi.rule_id.toLowerCase() }, "en", null);
  assert.equal(byRule.find((x) => x.rule_id === multi.rule_id).findings.length, multi.findings.length);
});

test("filters by severity, category, fix and new-since-last", () => {
  const g = group(findings);
  const crit = applyFilters(g, { ...noFilters(), severities: ["critical"] }, "pt", null);
  assert.ok(crit.length && crit.every((x) => x.severity === "critical"));
  const fix = applyFilters(g, { ...noFilters(), fixable: true }, "pt", null);
  assert.ok(fix.length && fix.every((x) => x.autofix));
  const data = applyFilters(g, { ...noFilters(), categories: ["data"] }, "pt", null);
  assert.ok(data.every((x) => x.category === "data"));
  // Without a previous scan, "new" has nothing to compare with.
  assert.deepEqual(applyFilters(g, { ...noFilters(), fresh: true }, "pt", null), []);
  const prev = new Set(findings.slice(1).map((f) => f.fingerprint));
  const fresh = applyFilters(group(findings, prev), { ...noFilters(), fresh: true }, "pt", prev);
  assert.equal(fresh.reduce((n, x) => n + x.findings.length, 0), 1);
  assert.equal(facets(group(findings, prev)).fresh, 1);
});

test("stack comes from the finding, or from the rule id", () => {
  assert.deepEqual(stacksOf({ rule_id: "LP-SEC-001", stack: ["supabase", "any"] }), ["supabase"]);
  assert.deepEqual(stacksOf({ rule_id: "LP-SUPA-003" }), ["supabase"]);
  assert.deepEqual(stacksOf({ rule_id: "LP-SEC-004" }), []);
});

test("search answers in under 16 ms on 1,000 findings", () => {
  const many = Array.from({ length: 1000 }, (_, i) => ({ ...findings[i % findings.length], fingerprint: String(i), file: `src/f${i}.ts` }));
  const g = group(many);
  const t0 = performance.now();
  for (const q of ["s", "se", "sec", "secr", "src/f9"]) applyFilters(g, { ...noFilters(), query: q }, "pt", null);
  const per = (performance.now() - t0) / 5;
  assert.ok(per < 16, `${per.toFixed(2)} ms per search`);
});
