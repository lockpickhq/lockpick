// Tests the npm packages end to end on this machine: builds a fake binary,
// packs @lockpickhq/cli and this platform's package, installs both into an
// empty project and runs `npx lockpick`. Needs rustc, tar and npm.
import { execFileSync, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, "../..");
const work = fs.mkdtempSync(path.join(os.tmpdir(), "lp-npm-"));
const win = process.platform === "win32";
const npm = win ? "npm.cmd" : "npm";
const npx = win ? "npx.cmd" : "npx";
const run = (cmd, args, opts = {}) => spawnSync(cmd, args, { encoding: "utf8", shell: win, ...opts });

const targets = {
  "win32 x64": "x86_64-pc-windows-msvc", "win32 arm64": "aarch64-pc-windows-msvc",
  "darwin x64": "x86_64-apple-darwin", "darwin arm64": "aarch64-apple-darwin",
  "linux x64": "x86_64-unknown-linux-musl", "linux arm64": "aarch64-unknown-linux-musl",
};
const target = targets[`${process.platform} ${process.arch}`];
if (!target) throw new Error(`unsupported test host ${process.platform} ${process.arch}`);
const plat = `cli-${process.platform}-${process.arch}`;

let fails = 0;
const check = (name, ok, detail) => {
  console.log(`${ok ? "ok  " : "FAIL"} - ${name}`);
  if (!ok) { fails++; if (detail) console.log(detail); }
};

try {
  // A release archive for this host only.
  const stage = path.join(work, "stage");
  const dist = path.join(work, "dist");
  fs.mkdirSync(stage); fs.mkdirSync(dist);
  const exe = win ? "lockpick.exe" : "lockpick";
  execFileSync("rustc", ["-O", "-o", path.join(stage, exe), path.join(here, "fake-lockpick.rs")]);
  const archive = path.join(dist, `lockpick-${target}.${win ? "zip" : "tar.gz"}`);
  execFileSync(win ? path.join(process.env.SystemRoot || "C:\\Windows", "System32", "tar.exe") : "tar", win ? ["-a", "-cf", archive, "-C", stage, exe] : ["-czf", archive, "-C", stage, exe]);

  const out = path.join(work, "npm");
  execFileSync(process.execPath, [path.join(root, "packaging/npm/build.mjs"), "--version", "0.1.0", "--dist", dist, "--out", out], { stdio: "inherit" });

  const pkg = JSON.parse(fs.readFileSync(path.join(out, "cli/package.json"), "utf8"));
  check("launcher lists all six platforms", Object.keys(pkg.optionalDependencies).length === 6 && pkg.bin.lockpick === "bin/lockpick.js");
  const platPkg = JSON.parse(fs.readFileSync(path.join(out, plat, "package.json"), "utf8"));
  check("platform package is restricted to its os/cpu", platPkg.os[0] === process.platform && platPkg.cpu[0] === process.arch);

  const tgz = (dir) => {
    const r = run(npm, ["pack", "--silent", "--pack-destination", work], { cwd: dir });
    if (r.status !== 0) throw new Error(r.stderr);
    return path.join(work, r.stdout.trim().split(/\r?\n/).pop());
  };
  const cliTgz = tgz(path.join(out, "cli"));
  const platTgz = tgz(path.join(out, plat));

  const proj = path.join(work, "proj");
  fs.mkdirSync(proj);
  fs.writeFileSync(path.join(proj, "package.json"), '{ "name": "proj", "private": true }\n');
  // The other platforms' packages are not on any registry here; npm must skip them.
  const inst = run(npm, ["install", "--no-audit", "--no-fund", "--registry", "http://127.0.0.1:9/", "--fetch-retries", "0", platTgz, cliTgz], { cwd: proj });
  check("npm install of the launcher and the platform package", inst.status === 0, inst.stdout + inst.stderr);

  const v = run(npx, ["--no-install", "lockpick", "--version"], { cwd: proj });
  check("npx lockpick --version runs the native binary", v.status === 0 && v.stdout.trim() === "lockpick 0.1.0", v.stdout + v.stderr);

  const a = run(npx, ["--no-install", "lockpick", "scan", "./my-app", "--lang", "pt"], { cwd: proj });
  check("arguments are passed through", a.stdout.includes("args: scan ./my-app --lang pt"), a.stdout + a.stderr);

  const e = run(npx, ["--no-install", "lockpick", "--exit", "3"], { cwd: proj });
  check("exit code is passed through", e.status === 3, `status ${e.status}\n${e.stderr}`);

  fs.rmSync(path.join(proj, "node_modules/@lockpickhq", plat), { recursive: true, force: true });
  const m = run(npx, ["--no-install", "lockpick", "--version"], { cwd: proj });
  check("missing platform package gives a clear error", m.status === 2 && m.stderr.includes("did not install the lockpick binary"), m.stdout + m.stderr);
} finally {
  fs.rmSync(work, { recursive: true, force: true });
}

if (fails) { console.log(`${fails} npm test(s) failed`); process.exit(1); }
console.log("all npm tests passed");
