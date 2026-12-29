// Everything the home page says about the example app, in one place: the copy is
// i18n-landing.ts, the numbers come from facts.ts and example.ts, the code is read
// from the example app in the repository and the report is the one lockpick wrote
// for it.
import fs from "node:fs";
import path from "node:path";
import { desktop, dl, type Lang } from "../i18n";
import { landing } from "../i18n-landing";
import shot from "../data/app-shot.json";
import { facts } from "./facts";
import { example } from "./example";
import { cliVersion, output } from "./cli";
import { rules, rulePath, t as ruleText } from "./rules";

const reports = import.meta.glob("../data/report/*.md", { query: "?raw", import: "default", eager: true }) as Record<string, string>;

const repo = path.resolve(process.cwd(), "../..");
const appDir = path.join(repo, "examples/next-supabase-vulnerable");

/** Lines `from`..`to` (1-based, inclusive) of a file of the example app. */
function source(file: string, from: number, to: number) {
  const all = fs.readFileSync(path.join(appDir, file), "utf8").replace(/\r\n/g, "\n").split("\n");
  if (all.length < to) throw new Error(`home: ${file} is shorter than line ${to}`);
  return all.slice(from - 1, to).map((text, i) => ({ n: from + i, text }));
}

export function home(lang: Lang) {
  const l = landing[lang];
  const report = reports[`../data/report/example.${lang}.md`];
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
  if (patch.length < 3) throw new Error("home: the recorded fix no longer has the orders patch (src/data/cli)");

  // The rules that found something in the example app: the report has one
  // "### title · `LP-...`" per problem.
  const fired = new Set([...report.matchAll(/^### .+ · `(LP-[A-Z]+-\d+)`/gm)].map((m) => m[1]));
  if (fired.size !== ex.problems) throw new Error("home: the report and the scan disagree on the number of problems");
  const squares = rules.map((r) => ({ id: r.id, title: r.title[lang], href: rulePath(lang, r.id), fired: fired.has(r.id), sev: ruleText[lang].sev[r.severity] }));
  if (facts.example.score !== ex.before.score || facts.example.afterScore !== ex.after.score)
    throw new Error("home: facts.ts and example.ts disagree on the example's score");

  // The scan's own output, whole, for the terminal.
  const scan = output("scan-vulnerable", lang);

  const osFiles = JSON.stringify({ windows: dl(desktop.windows[0].file), macos: dl(desktop.macos[0].file), linux: dl(desktop.linux[0].file) });

  return {
    lang, l, ex, fill, cliVersion, osFiles, patch, squares, scan,
    supa: ex.recheck.find((r) => r.id === "LP-SUPA-001")!,
    // The install scripts always fetch the latest release (npm and crates.io are
    // stuck at 0.1.2). site.ts swaps in the PowerShell one on Windows.
    install: "curl -fsSL https://getlockpick.com/install | sh",
    installWin: "irm https://getlockpick.com/install.ps1 | iex",
    code: {
      client: source("lib/supabase.ts", 3, 6),
      orders: source("supabase/migrations/20240501120000_init.sql", 11, 18),
    },
    shot,
    reportPdf: `/landing/laudo-exemplo.${lang}.pdf`,
  };
}
