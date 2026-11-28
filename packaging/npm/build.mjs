#!/usr/bin/env node
// SPDX-License-Identifier: AGPL-3.0-only
// Builds the npm packages from the release archives:
//   <out>/cli/                 @lockpickhq/cli, the launcher (bin: lockpick)
//   <out>/cli-<os>-<cpu>/      one package per platform with the native binary
//
// Usage: node packaging/npm/build.mjs --version 0.1.0 --dist <dir with lockpick-<target>.{tar.gz,zip}> --out <dir>
// Platforms whose archive is missing from --dist are skipped (tests build only the host's).
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, "../..");

const TARGETS = [
  { target: "x86_64-pc-windows-msvc", os: "win32", cpu: "x64" },
  { target: "aarch64-pc-windows-msvc", os: "win32", cpu: "arm64" },
  { target: "x86_64-apple-darwin", os: "darwin", cpu: "x64" },
  { target: "aarch64-apple-darwin", os: "darwin", cpu: "arm64" },
  { target: "x86_64-unknown-linux-musl", os: "linux", cpu: "x64" },
  { target: "aarch64-unknown-linux-musl", os: "linux", cpu: "arm64" },
];

const common = {
  license: "AGPL-3.0-only",
  author: "EduardoxDev",
  homepage: "https://getlockpick.com",
  repository: { type: "git", url: "git+https://github.com/lockpickhq/lockpick.git" },
  bugs: { url: "https://github.com/lockpickhq/lockpick/issues" },
};

function args() {
  const out = {};
  const argv = process.argv.slice(2);
  for (let i = 0; i < argv.length; i += 2) {
    if (!argv[i].startsWith("--") || argv[i + 1] === undefined) usage();
    out[argv[i].slice(2)] = argv[i + 1];
  }
  if (!out.version || !out.dist || !out.out) usage();
  return out;
}

function usage() {
  console.error("usage: build.mjs --version X.Y.Z --dist <dir> --out <dir>");
  process.exit(2);
}

// On Windows, use the system bsdtar: a GNU tar from Git Bash may come first on PATH.
const TAR = process.platform === "win32" ? path.join(process.env.SystemRoot || "C:\\Windows", "System32", "tar.exe") : "tar";

function extract(archive, dest) {
  fs.mkdirSync(dest, { recursive: true });
  // bsdtar (Windows, macOS) reads zip; GNU tar (Linux) does not.
  if (archive.endsWith(".zip") && process.platform === "linux") {
    execFileSync("unzip", ["-o", "-q", archive, "-d", dest]);
  } else {
    execFileSync(TAR, ["-xf", archive, "-C", dest]);
  }
}

function write(file, data) {
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, typeof data === "string" ? data : JSON.stringify(data, null, 2) + "\n");
}

const { version, dist, out } = args();
if (!/^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/.test(version)) usage();
fs.rmSync(out, { recursive: true, force: true });
const license = fs.readFileSync(path.join(root, "LICENSE"), "utf8");
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "lockpick-npm-"));
const built = [];

for (const t of TARGETS) {
  const windows = t.os === "win32";
  const archive = path.join(dist, `lockpick-${t.target}.${windows ? "zip" : "tar.gz"}`);
  if (!fs.existsSync(archive)) {
    console.warn(`skip ${t.target}: ${archive} not found`);
    continue;
  }
  const unpacked = path.join(tmp, t.target);
  extract(archive, unpacked);
  const exe = windows ? "lockpick.exe" : "lockpick";
  const name = `@lockpickhq/cli-${t.os}-${t.cpu}`;
  const dir = path.join(out, `cli-${t.os}-${t.cpu}`);
  fs.mkdirSync(path.join(dir, "bin"), { recursive: true });
  fs.copyFileSync(path.join(unpacked, exe), path.join(dir, "bin", exe));
  if (!windows) fs.chmodSync(path.join(dir, "bin", exe), 0o755);
  write(path.join(dir, "package.json"), {
    name,
    version,
    description: `The lockpick binary for ${t.os}-${t.cpu}. Install @lockpickhq/cli instead.`,
    ...common,
    os: [t.os],
    cpu: [t.cpu],
    files: ["bin/"],
    preferUnplugged: true,
  });
  write(path.join(dir, "README.md"), `# ${name}\n\nThe \`lockpick\` binary for ${t.os}-${t.cpu} (${t.target}). Use [@lockpickhq/cli](https://www.npmjs.com/package/@lockpickhq/cli) instead of installing this directly.\n`);
  write(path.join(dir, "LICENSE"), license);
  built.push(name);
}
fs.rmSync(tmp, { recursive: true, force: true });

const cli = path.join(out, "cli");
fs.cpSync(path.join(here, "cli"), cli, { recursive: true });
write(path.join(cli, "LICENSE"), license);
write(path.join(cli, "package.json"), {
  name: "@lockpickhq/cli",
  version,
  description: "We pick your app's locks before attackers do. Security scanner for AI-built apps.",
  keywords: ["security", "scanner", "supabase", "firebase", "stripe", "nextjs", "sast", "cli"],
  ...common,
  bin: { lockpick: "bin/lockpick.js" },
  files: ["bin/"],
  engines: { node: ">=16" },
  optionalDependencies: Object.fromEntries(TARGETS.map((t) => [`@lockpickhq/cli-${t.os}-${t.cpu}`, version])),
});

console.log(`built @lockpickhq/cli ${version} with ${built.length} platform package(s): ${built.join(", ") || "none"}`);
