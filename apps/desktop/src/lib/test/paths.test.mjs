// SPDX-License-Identifier: AGPL-3.0-only
// Attack paths (DK2): one per rule, worst first, the step to break and what each step is called.
import { test } from "node:test";
import assert from "node:assert/strict";

import { breakAt, pathsOf, rolesOf } from "../paths.ts";

const L = (s) => ({ en: s, pt: s });
const step = (kind, text, at = null, finding = null) => ({ kind, text: L(text), file: at && at[0], line: at && at[1], finding });

function finding(rule_id, severity, fingerprint, path) {
  return {
    fingerprint, rule_id, severity, confidence: "high", category: "data", title: L(rule_id), message: null,
    file: "a.sql", line: 1, column: 1, snippet: [], evidence: null, explain: L(""), attack: L(""), fix: L(""),
    client_exposed: false, autofix: true, references: [], path,
  };
}

const rls = [step("entry", "anon key in the bundle", [".env", 2]), step("weakness", "orders without RLS", ["a.sql", 1], "f1"), step("impact", "reads every order")];

test("one path per rule, worst first, the other places counted", () => {
  const report = {
    status: "ok",
    findings: [
      finding("LP-SEC-008", "high", "h1", [step("entry", "x"), step("weakness", "y"), step("impact", "z")]),
      finding("LP-SUPA-001", "critical", "f1", rls),
      finding("LP-SUPA-001", "critical", "f2", rls),
      finding("LP-CFG-001", "low", "n1", undefined),
    ],
  };
  const p = pathsOf(report);
  assert.deepEqual(p.map((x) => x.finding.rule_id), ["LP-SUPA-001", "LP-SEC-008"]);
  assert.equal(p[0].more, 1);
  assert.equal(p[0].finding.fingerprint, "f1");
  assert.deepEqual(pathsOf({ ...report, status: "empty" }), []);
});

test("the first entry is the way in, the next ones the access; break at the hole", () => {
  const steps = [step("entry", "a"), step("entry", "b"), step("weakness", "c"), step("impact", "d")];
  assert.deepEqual(rolesOf(steps), ["entry", "access", "hole", "damage"]);
  assert.equal(breakAt({ finding: { fingerprint: "zz" }, steps }), 2);
  const noHole = [step("entry", "a"), step("other", "b", ["x", 1], "me"), step("impact", "c")];
  assert.equal(breakAt({ finding: { fingerprint: "me" }, steps: noHole }), 1);
});
