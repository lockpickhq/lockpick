// Shared facts for the two draft home pages (/draft/path and /draft/report), so
// both say exactly the same things: the copy is the landing's, the numbers come
// from facts.ts and example.ts, the code is read from the example app in the
// repository and the report from the one lockpick wrote for it.
import fs from "node:fs";
import path from "node:path";
import { desktop, dl } from "../i18n";
import { landing } from "../i18n-landing";
import { facts } from "./facts";
import { example } from "./example";
import { cliVersion, output } from "./cli";

import report from "../data/report/example.en.md?raw";

const repo = path.resolve(process.cwd(), "../..");
const appDir = path.join(repo, "examples/next-supabase-vulnerable");

/** Lines `from`..`to` (1-based, inclusive) of a file of the example app. */
function source(file: string, from: number, to: number) {
  const all = fs.readFileSync(path.join(appDir, file), "utf8").replace(/\r\n/g, "\n").split("\n");
  if (all.length < to) throw new Error(`draft: ${file} is shorter than line ${to}`);
  return all.slice(from - 1, to).map((text, i) => ({ n: from + i, text }));
}

export function draft() {
  const lang = "en" as const;
  const l = landing.en;
  const ex = example(lang);
  const values: Record<string, string | number> = {
    ...Object.fromEntries(Object.entries(facts).filter(([, v]) => typeof v === "number")),
    version: cliVersion,
    grade: ex.before.grade, score: ex.before.score, after: ex.after.grade, afterScore: ex.after.score,
    problems: ex.problems, spots: ex.spots, fixable: ex.fixable, left: ex.left,
    fixes: ex.recheck.length, files: ex.files.length,
  };
  const fill = (s: string, more: Record<string, string | number> = {}) =>
    s.replace(/\{(\w+)\}/g, (_, k) => String(more[k] ?? values[k] ?? `{${k}}`));

  // The patch for `orders`, cut from the recorded `lockpick fix --dry-run`.
  const fixText = output("fix-vulnerable", lang).text.map((s) => s.trim());
  const patch = [
    ...fixText.filter((s) => s.startsWith("+alter table public.orders")),
    ...fixText.filter((s) => s.startsWith('+create policy "orders_owner_select"')),
    ...fixText.filter((s) => s.startsWith("+  for select") || s.startsWith("+for select")).slice(0, 1),
  ].map((s) => s.slice(1).trim());
  if (patch.length < 3) throw new Error("draft: the recorded fix no longer has the orders patch (src/data/cli)");

  // Score by category, from the recorded report's table.
  const table = report.split("## Score by category")[1]?.split("## Findings")[0] ?? "";
  const areas = [...table.matchAll(/^\| ([A-Z][^|]+?) \| (\d+) \| ([A-F]\+?) \| ([^|]+?) \|$/gm)].map((m) => ({
    name: m[1], score: Number(m[2]), grade: m[3], note: m[4],
  }));
  if (areas.length < 5) throw new Error("draft: the recorded report's category table changed shape");

  // The scan's own output, whole, for the terminal.
  const scan = output("scan-vulnerable", lang);

  const osFiles = JSON.stringify({ windows: dl(desktop.windows[0].file), macos: dl(desktop.macos[0].file), linux: dl(desktop.linux[0].file) });

  return {
    lang, l, ex, fill, cliVersion, osFiles, patch, areas, scan,
    supa: ex.recheck.find((r) => r.id === "LP-SUPA-001")!,
    install: "npm i -g @lockpickhq/cli",
    code: {
      client: source("lib/supabase.ts", 3, 6),
      orders: source("supabase/migrations/20240501120000_init.sql", 11, 18),
    },
    reportPdf: "/landing/laudo-exemplo.en.pdf",
  };
}
