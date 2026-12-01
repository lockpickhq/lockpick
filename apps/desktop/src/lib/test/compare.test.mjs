// SPDX-License-Identifier: AGPL-3.0-only
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { diffScans } from "../compare.ts";

const fx = JSON.parse(readFileSync(new URL("../../demo/fixture.json", import.meta.url), "utf8"));

test("the recorded fix: what it closed is fixed, nothing new, the rest persists", () => {
  const d = diffScans(fx.report, fx.fix.report);
  assert.deepEqual(d.fixed.map((f) => f.fingerprint).sort(), [...fx.fix.verified].sort());
  assert.equal(d.added.length, 0);
  assert.equal(d.persistent.length, fx.fix.report.findings.length);
});

test("a finding that moved lines keeps its fingerprint: persistent, with where it was", () => {
  const older = { findings: fx.report.findings };
  const newer = { findings: fx.report.findings.map((f, i) => (i === 0 ? { ...f, line: f.line + 10 } : f)) };
  const d = diffScans(older, newer);
  assert.equal(d.added.length, 0);
  assert.equal(d.fixed.length, 0);
  const moved = d.persistent.filter((p) => p.from);
  assert.equal(moved.length, 1);
  assert.equal(moved[0].from.line, fx.report.findings[0].line);
});

test("new and fixed by fingerprint only", () => {
  const [a, b, ...rest] = fx.report.findings;
  const d = diffScans({ findings: [a, ...rest] }, { findings: [b, ...rest] });
  assert.deepEqual(d.added.map((f) => f.fingerprint), [b.fingerprint]);
  assert.deepEqual(d.fixed.map((f) => f.fingerprint), [a.fingerprint]);
});
