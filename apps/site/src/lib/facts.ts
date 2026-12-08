// Numbers the landing shows, read from the repository at build time so they
// can never drift from the source: the rule files, the public benchmark and
// the recorded CLI output (scripts/capture-cli.mjs).
import fs from "node:fs";
import path from "node:path";
import { cliVersion, output } from "./cli";

// npm scripts run from apps/site.
const repo = path.resolve(process.cwd(), "../..");

const ruleFiles = fs.readdirSync(path.join(repo, "crates/engine/rules")).filter((f) => /^LP-.*\.ya?ml$/.test(f));
const baseline = JSON.parse(fs.readFileSync(path.join(repo, "bench/baseline.json"), "utf8")) as {
  overall: { tp: number; fp: number; fn: number; precision: number; recall: number };
};
const synthetic = fs.readdirSync(path.join(repo, "bench/synthetic"), { withFileTypes: true }).filter((e) => e.isDirectory());

// "F   GRADE F · 36 of 100" and "Score  F  →  D   36 → 46/100".
const scan = output("scan-vulnerable", "en").text.join("\n");
const fix = output("fix-vulnerable", "en").text.join("\n");
const grade = /^\s*([A-F])\s+GRADE [A-F] · (\d+) of 100/m.exec(scan);
const fixed = /([A-F])\s+→\s+([A-F])\s+(\d+)\s+→\s+(\d+)\/100/.exec(fix);
if (!grade || !fixed) throw new Error("facts: the recorded scan or fix output changed shape (src/data/cli)");

export const facts = {
  rules: ruleFiles.length,
  tp: baseline.overall.tp,
  fp: baseline.overall.fp,
  recall: Math.round(baseline.overall.recall),
  precision: Math.round(baseline.overall.precision),
  apps: synthetic.length,
  example: {
    grade: grade[1], score: Number(grade[2]),
    after: fixed[2], afterScore: Number(fixed[4]),
  },
};

// Features that arrive with 0.3 (attack path, fix all, GitHub on the desktop, the
// new CLI screens) carry an "in 0.3" tag until the recorded CLI is 0.3 or newer.
const [maj, min] = cliVersion.split(".").map(Number);
export const has03 = maj > 0 || min >= 3;
