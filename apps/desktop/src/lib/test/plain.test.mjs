// SPDX-License-Identifier: AGPL-3.0-only
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { inApp } from "../rich.ts";

test("the app never sends its user to the terminal", () => {
  assert.equal(inApp("e.g. `x`. `lockpick fix` writes this migration for you.", "en"), "e.g. `x`. The Fix all button writes this migration for you.");
  assert.equal(inApp("sem o prefixo (o lockpick fix faz isso), e", "pt"), "sem o prefixo (o botão Corrigir tudo faz isso), e");
  assert.equal(inApp("por exemplo `x`. O `lockpick fix` escreve", "pt"), "por exemplo `x`. O botão Corrigir tudo escreve");
});

test("no fix text of the demo report keeps the command", () => {
  const fixture = JSON.parse(readFileSync(new URL("../../demo/fixture.json", import.meta.url), "utf8"));
  for (const f of fixture.report.findings) for (const lang of ["en", "pt"]) assert.doesNotMatch(inApp(f.fix[lang], lang), /lockpick fix/);
});
