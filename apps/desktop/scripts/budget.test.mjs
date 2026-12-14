// SPDX-License-Identifier: AGPL-3.0-only
// The desktop budget (X8): what scripts/budget.mjs measures and when it fails.
import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { check, classify, measureBundle, measureFront, report, summarizeRuns } from "./budget.mjs";
import { budgets } from "./budgets.mjs";

function tree(files) {
  const root = mkdtempSync(join(tmpdir(), "lp-budget-"));
  for (const [path, body] of Object.entries(files)) {
    mkdirSync(join(root, path, ".."), { recursive: true });
    writeFileSync(join(root, path), body);
  }
  return root;
}

test("a number over its limit fails, one at the limit passes", () => {
  const rows = check({ exe: 101, nsis: 100 }, { exe: 100, nsis: 100 });
  assert.deepEqual(
    rows.map((r) => [r.metric, r.ok]),
    [["exe", false], ["nsis", true]],
  );
  const { problems } = report("desktop windows", rows);
  assert.equal(problems.length, 1);
  assert.match(problems[0], /exe is .* over its budget/);
});

test("a budgeted file that is missing fails, and so does a file with no budget", () => {
  const rows = check({ exe: 1, dmg: 1 }, { exe: 10, msi: 10 });
  assert.deepEqual(
    rows.map((r) => [r.metric, r.ok]),
    [["exe", true], ["msi", false], ["dmg", false]],
  );
  const { problems } = report("desktop windows", rows);
  assert.match(problems[0], /msi was not measured/);
  assert.match(problems[1], /dmg has no budget/);
});

test("the files of tauri build, on every system", () => {
  const kinds = {
    "release/lockpick-desktop.exe": "exe",
    "release/lockpick-desktop": "exe",
    "universal-apple-darwin/release/lockpick-desktop": "exe",
    "release/bundle/msi/Lockpick_0.5.0_x64_en-US.msi": "msi_en_us",
    "release/bundle/msi/Lockpick_0.5.0_x64_pt-BR.msi": "msi_pt_br",
    "release/bundle/msi/Lockpick.msi": "msi",
    "release\\bundle\\nsis\\Lockpick_0.5.0_x64-setup.exe": "nsis",
    "release/bundle/deb/Lockpick_0.5.0_amd64.deb": "deb",
    "release/bundle/rpm/Lockpick-0.5.0-1.x86_64.rpm": "rpm",
    "release/bundle/appimage/Lockpick_0.5.0_amd64.AppImage": "appimage",
    "universal-apple-darwin/release/bundle/dmg/Lockpick_0.5.0_universal.dmg": "dmg",
    "release/bundle/appimage/lockpick-desktop.AppDir/usr/share/icons/x.png": null,
    "release/bundle/appimage/lockpick-desktop.AppDir/usr/bin/lockpick-desktop": null,
    "release/bundle/macos/Lockpick.app/Contents/MacOS/lockpick-desktop": null,
    "release/lockpick-desktop.pdb": null,
    "release/bundle/nsis/other.exe": null,
  };
  for (const [path, kind] of Object.entries(kinds)) assert.equal(classify(path), kind, path);
});

test("bundle: sizes by kind, and two of one kind is an error", () => {
  const one = tree({
    "release/lockpick-desktop.exe": "x".repeat(70),
    "release/bundle/nsis/Lockpick_0.5.0_x64-setup.exe": "x".repeat(20),
    "release/bundle/msi/Lockpick_0.5.0_x64_en-US.msi": "x".repeat(30),
    "release/bundle/msi/Lockpick_0.5.0_x64_pt-BR.msi": "x".repeat(31),
  });
  try {
    assert.deepEqual(measureBundle(one), {
      measured: { exe: 70, nsis: 20, msi_en_us: 30, msi_pt_br: 31 },
      errors: [],
    });
    writeFileSync(join(one, "release/bundle/msi/Lockpick_0.4.0_x64_en-US.msi"), "old");
    assert.equal(measureBundle(one).errors.length, 1);
    // The installers and the executable come as two artifacts in CI.
    const two = tree({ "lockpick-desktop.exe": "x".repeat(70) });
    rmSync(join(one, "release/lockpick-desktop.exe"));
    rmSync(join(one, "release/bundle/msi/Lockpick_0.4.0_x64_en-US.msi"));
    try {
      assert.deepEqual(measureBundle(one, two), {
        measured: { nsis: 20, msi_en_us: 30, msi_pt_br: 31, exe: 70 },
        errors: [],
      });
      // A file named directly counts as itself.
      assert.deepEqual(measureBundle(join(two, "lockpick-desktop.exe")).measured, { exe: 70 });
    } finally {
      rmSync(two, { recursive: true });
    }
  } finally {
    rmSync(one, { recursive: true });
  }
});

test("front: JS and CSS gzipped, fonts as they are, unused subsets flagged", () => {
  const dist = tree({
    "index.html": "<!doctype html>",
    "assets/index-a.js": "const a = 1;\n".repeat(1000),
    "assets/index-b.css": ".a{color:red}\n".repeat(1000),
    "assets/geist-latin-wght-normal-x.woff2": "f".repeat(300),
    "assets/geist-cyrillic-wght-normal-y.woff2": "f".repeat(100),
  });
  try {
    const { measured, errors } = measureFront(dist);
    assert.ok(measured.js_gzip > 0 && measured.js_gzip < 13000, "gzipped");
    assert.ok(measured.css_gzip > 0 && measured.css_gzip < 14000, "gzipped");
    assert.equal(measured.fonts, 400);
    assert.deepEqual(errors, ["unused font subset in the build: geist-cyrillic-wght-normal-y.woff2"]);
  } finally {
    rmSync(dist, { recursive: true });
  }
});

test("launches: the first one alone, then the median of the warm ones", () => {
  const run = (window_ms, mib) => ({ window_ms, private_bytes: mib * 1024 * 1024, working_set_bytes: 0, processes: 8 });
  assert.deepEqual(summarizeRuns([run(3000, 230), run(900, 240), run(700, 220), run(800, 260)]), {
    first_window_ms: 3000,
    window_ms: 800,
    private_bytes: 240 * 1024 * 1024,
  });
  assert.equal(summarizeRuns([run(3000, 230), run(900, 240), run(700, 220)]).window_ms, 800);
  assert.throws(() => summarizeRuns([run(3000, 230)]));
});

test("every system has a budget for what its build makes", () => {
  assert.deepEqual(Object.keys(budgets.front).sort(), ["css_gzip", "fonts", "js_gzip"]);
  assert.deepEqual(Object.keys(budgets.windows).sort(), [
    "exe",
    "first_window_ms",
    "msi_en_us",
    "msi_pt_br",
    "nsis",
    "private_bytes",
    "window_ms",
  ]);
  assert.deepEqual(Object.keys(budgets.linux).sort(), ["appimage", "deb", "exe", "rpm"]);
  assert.deepEqual(Object.keys(budgets.macos).sort(), ["dmg", "exe"]);
  // The goals of the 0.5 plan (4.6) that are already met may not be lost.
  assert.ok(budgets.front.js_gzip <= 120 * 1024);
  // The NSIS goal (16.4 MiB) gave way to the embedded WebView2 bootstrapper
  // (X9); its limit may still not grow past the one written for it.
  assert.ok(budgets.windows.nsis <= 19 * 1024 * 1024);
  assert.ok(budgets.windows.private_bytes <= 200 * 1024 * 1024);
});
