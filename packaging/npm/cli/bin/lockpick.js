#!/usr/bin/env node
// SPDX-License-Identifier: AGPL-3.0-only
// Runs the native lockpick binary that npm installed for this platform
// (one of the @lockpickhq/cli-<os>-<cpu> optional dependencies).
"use strict";

const { spawnSync } = require("node:child_process");
const fs = require("node:fs");

const PLATFORMS = {
  "win32 x64": "@lockpickhq/cli-win32-x64",
  "win32 arm64": "@lockpickhq/cli-win32-arm64",
  "darwin x64": "@lockpickhq/cli-darwin-x64",
  "darwin arm64": "@lockpickhq/cli-darwin-arm64",
  "linux x64": "@lockpickhq/cli-linux-x64",
  "linux arm64": "@lockpickhq/cli-linux-arm64",
};

function fail(message) {
  process.stderr.write(`error: ${message}\n`);
  process.exit(2);
}

function findBinary() {
  if (process.env.LOCKPICK_BINARY) return process.env.LOCKPICK_BINARY;
  const key = `${process.platform} ${process.arch}`;
  const pkg = PLATFORMS[key];
  if (!pkg) {
    fail(
      `no prebuilt lockpick for ${key} yet. Build it from source with Rust:\n` +
        "    cargo install lockpick-cli",
    );
  }
  const exe = process.platform === "win32" ? "lockpick.exe" : "lockpick";
  try {
    return require.resolve(`${pkg}/bin/${exe}`);
  } catch {
    fail(
      `the package ${pkg} is missing, so npm did not install the lockpick binary.\n` +
        "This happens when optional dependencies are skipped (--no-optional, --omit=optional)\n" +
        "or when node_modules was copied from another OS. Reinstall without those flags, or use:\n" +
        "    curl -fsSL https://getlockpick.com/install | sh        (Linux, macOS)\n" +
        "    irm https://getlockpick.com/install.ps1 | iex          (Windows)",
    );
  }
}

const bin = findBinary();
if (process.platform !== "win32") {
  // Some package managers drop the executable bit when unpacking.
  try {
    if ((fs.statSync(bin).mode & 0o111) === 0) fs.chmodSync(bin, 0o755);
  } catch {}
}

const result = spawnSync(bin, process.argv.slice(2), { stdio: "inherit", windowsHide: false });
if (result.error) fail(`could not run ${bin}: ${result.error.message}`);
if (result.signal) process.kill(process.pid, result.signal);
process.exit(result.status ?? 2);
