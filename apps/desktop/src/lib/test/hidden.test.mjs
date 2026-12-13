// SPDX-License-Identifier: AGPL-3.0-only
// S2: the markers Rust puts where a secret was become "hidden value" parts.
import { test } from "node:test";
import assert from "node:assert/strict";
import { hiddenParts } from "../hidden.ts";

test("plain lines stay one text part", () => {
  assert.deepEqual(hiddenParts("const x = 1;"), [{ kind: "text", text: "const x = 1;" }]);
  assert.deepEqual(hiddenParts(""), [{ kind: "text", text: "" }]);
});

test("a marker becomes a secret part with its index and length", () => {
  assert.deepEqual(hiddenParts('const k = "\uE000secret:0:28\uE001";'), [
    { kind: "text", text: 'const k = "' },
    { kind: "secret", index: 0, chars: 28 },
    { kind: "text", text: '";' },
  ]);
  const two = hiddenParts("\uE000secret:1:9\uE001=\uE000secret:2:40\uE001");
  assert.deepEqual(
    two.filter((p) => p.kind === "secret").map((p) => p.index),
    [1, 2],
  );
});

test("no secret text survives a marker", () => {
  const parts = hiddenParts("a\uE000secret:3:12\uE001b");
  assert.ok(parts.every((p) => p.kind !== "text" || !p.text.includes("\uE000")));
});
