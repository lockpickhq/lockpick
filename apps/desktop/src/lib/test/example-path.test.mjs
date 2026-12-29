// SPDX-License-Identifier: AGPL-3.0-only
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { EXAMPLE_PATH } from "../example-path.ts";

const fixture = JSON.parse(readFileSync(new URL("../../demo/fixture.json", import.meta.url), "utf8"));

test("the path on the start screen is the engine's, word for word", () => {
  const finding = fixture.report.findings.find((f) => f.rule_id === "LP-SUPA-001");
  const shape = (s) => ({ kind: s.kind, file: s.file ?? null, line: s.line ?? null, text: s.text });
  assert.deepEqual(EXAMPLE_PATH.map(shape), finding.path.map(shape));
});
