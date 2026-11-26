// Records the real terminal output of the Lockpick CLI on the repository's example apps.
// The site renders these files verbatim (ANSI colors -> HTML at build time); nothing is hand-written.
//
//   LOCKPICK_BIN=../../target/release/lockpick LOCKPICK_ROOT=../.. npm run capture-cli
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(process.env.LOCKPICK_ROOT ?? path.join(here, "../../.."));
const bin = process.env.LOCKPICK_BIN ?? path.join(root, "target/release/lockpick");
const out = path.join(here, "../src/data/cli");
fs.mkdirSync(out, { recursive: true });

const runs = {
  "scan-vulnerable": ["scan", "examples/next-supabase-vulnerable"],
  "fix-vulnerable": ["fix", "examples/next-supabase-vulnerable", "--dry-run"],
  "scan-safe": ["scan", "examples/next-supabase-safe"],
  "scan-firebase": ["scan", "examples/vite-firebase-vulnerable"],
};

const run = (args) => {
  try {
    return execFileSync(bin, args, { cwd: root, env: { ...process.env, CLICOLOR_FORCE: "1" }, encoding: "utf8" });
  } catch (e) {
    if (typeof e.stdout === "string" && e.stdout) return e.stdout; // exit 1 = findings, still a valid report
    throw e;
  }
};

const version = run(["--version"]).trim();
for (const lang of ["en", "pt"]) {
  for (const [name, args] of Object.entries(runs)) {
    fs.writeFileSync(path.join(out, `${name}.${lang}.ansi`), run([...args, "--lang", lang]));
  }
}
for (const lang of ["en", "pt"]) fs.writeFileSync(path.join(out, `rules.${lang}.json`), run(["rules", "--json", "--lang", lang]));
fs.writeFileSync(
  path.join(out, "meta.json"),
  JSON.stringify({ version, capturedAt: new Date().toISOString().slice(0, 10), commands: runs }, null, 2) + "\n",
);
console.log(`captured ${version} -> ${path.relative(process.cwd(), out)}`);
