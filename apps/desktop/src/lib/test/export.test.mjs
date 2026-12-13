// SPDX-License-Identifier: AGPL-3.0-only
// S6 (B3): the printable report escapes every value, numbers and class names
// included, and its Trusted Types policy only signs the report it just built.
import { test } from "node:test";
import assert from "node:assert/strict";
import { reportBody, reportHtml } from "../export.ts";

const evil = '"><img src=x onerror=alert(1)>';
const report = {
  grade: `B${evil}`,
  score: evil,
  root: evil,
  project_name: evil,
  scanned_at: 0,
  files_scanned: 1,
  duration_ms: 1,
  rules_run: 1,
  engine_version: evil,
  counts: { critical: evil, high: 0, medium: 0, low: 0, info: 0 },
  findings: [
    {
      severity: "high",
      rule_id: evil,
      category: evil,
      client_exposed: false,
      title: { en: evil, pt: evil },
      message: null,
      file: evil,
      line: evil,
      snippet: [{ line: evil, text: evil, highlight: true }],
      explain: { en: evil, pt: evil },
      evidence: null,
      attack: { en: evil, pt: evil },
      fix: { en: evil, pt: evil },
    },
  ],
};

test("no value of the report reaches the markup unescaped", () => {
  const html = reportBody(report, "en");
  assert.ok(!html.includes("<img"), html);
  for (const m of html.matchAll(/class="([^"]*)"/g)) assert.match(m[1], /^[a-z0-9 -]*$/i);
});

test("the policy signs only the report it built", () => {
  const made = [];
  globalThis.trustedTypes = {
    createPolicy(name, rules) {
      assert.equal(name, "lockpick-report");
      made.push(rules);
      return { createHTML: (s) => ({ trusted: rules.createHTML(s) }) };
    },
  };
  try {
    const out = reportHtml(report, "en");
    assert.ok(out.trusted.includes("rp-f"));
    assert.equal(made.length, 1);
    // The policy itself refuses any other string.
    assert.throws(() => made[0].createHTML("<img src=x onerror=alert(1)>"));
  } finally {
    delete globalThis.trustedTypes;
  }
});
