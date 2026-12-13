// The example app (examples/next-supabase-vulnerable) as the landing tells it,
// cut out of the recorded CLI output (scripts/capture-cli.mjs) and the report
// recorded from it (src/data/report), so every number on the page is the same
// run: the scan, the fix with its re-check, the pull request and the report.
import type { Lang } from "../i18n";
import { output } from "./cli";

const raw = import.meta.glob("../data/report/*.md", { query: "?raw", import: "default", eager: true }) as Record<string, string>;

const fail = (what: string): never => {
  throw new Error(`example: ${what} changed shape (src/data/cli, src/data/report)`);
};

export function example(lang: Lang) {
  const scan = output("scan-vulnerable", lang).text;
  const fix = output("fix-vulnerable", lang).text;

  // "16 problemas em 21 lugares" / "16 problems in 21 places".
  const sum = scan.map((s) => /^\s+(\d+) \D+ (\d+) \D+$/.exec(s)).find(Boolean) ?? fail("the scan summary");
  // "■ 11 críticas · ◆ 6 altas · ▲ 2 médias · ● 2 baixas".
  const sevLine = scan.find((s) => /■ \d+ .*◆ \d+ .*▲ \d+ .*● \d+/.test(s)) ?? fail("the severity counts");
  const sev = [...sevLine.matchAll(/[■◆▲●] (\d+)/g)].map((m) => Number(m[1]));
  // "# corrige 8 lugares e reconfere" / "# fixes 8 places and re-checks".
  const places = /#\D+(\d+)/.exec(scan.find((s) => s.includes("lockpick fix") && s.includes("#")) ?? "") ?? fail("the next step");

  // The re-check: "✓ LP-SUPA-001    1 → 0  Tabela do Supabase sem ...".
  const recheck = fix
    .map((s) => /✓ (LP-[A-Z]+-\d+)\s+(\d+) → (\d+)\s+(.+)$/.exec(s.trim()))
    .filter((m): m is RegExpExecArray => !!m)
    .map((m) => ({ id: m[1], from: Number(m[2]), to: Number(m[3]), title: m[4] }));
  if (recheck.length < 2) fail("the re-check");
  // "Nota  F  →  D   36 → 46/100 · ainda 12 brechas".
  const score = /([A-F])\s+→\s+([A-F])\s+(\d+)\s+→\s+(\d+)\/100\D+(\d+)/.exec(fix.join("\n")) ?? fail("the score line");

  // Each file block of the diff: "  .env  alterado · LP-SEC-009", then its +/- lines.
  const files: { file: string; add: number; del: number }[] = [];
  for (const s of fix) {
    const head = /^ {2}(\S+) {2}\S.* · LP-[A-Z]+-\d+/.exec(s);
    if (head) files.push({ file: head[1], add: 0, del: 0 });
    else if (files.length && /^ {4}[+-]/.test(s)) files[files.length - 1][s[4] === "+" ? "add" : "del"]++;
  }
  if (files.length < 2) fail("the diff");

  // "Ainda depende de você" / "Still on you": bullets that may wrap.
  const from = fix.findIndex((s) => /^ {2}(Ainda depende de você|Still on you)$/.test(s));
  if (from < 0) fail("the notes");
  const notes: string[] = [];
  for (const s of fix.slice(from + 1)) {
    if (/^ {2}• /.test(s)) notes.push(s.trim().slice(2));
    else if (/^ {4}\S/.test(s) && notes.length) notes[notes.length - 1] += " " + s.trim();
    else if (notes.length) break;
  }

  return {
    problems: Number(sum[1]), spots: Number(sum[2]),
    sev: { critical: sev[0], high: sev[1], medium: sev[2], low: sev[3] },
    fixable: Number(places[1]),
    before: { grade: score[1], score: Number(score[3]) },
    after: { grade: score[2], score: Number(score[4]) },
    left: Number(score[5]),
    recheck, files, notes,
    report: report(lang),
  };
}

// The recorded report (lockpick report --format md): the summary and one finding.
function report(lang: Lang) {
  const md = raw[`../data/report/example.${lang}.md`] ?? fail(`the report example.${lang}.md`);
  const plain = (s: string) =>
    s.replace(/\\([()_<>*[\]-])/g, "$1").replace(/\*\*/g, "").replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&amp;/g, "&").trim();
  // A paragraph as runs of text and `code`: the odd indexes are code.
  const runs = (s: string) => plain(s).split("`");
  const verdict = /^> (.+)$/m.exec(md) ?? fail("the report verdict");
  const sec = /^### (.+?) · `LP-SUPA-001`\n([\s\S]+?)(?=\n### |\n## )/m.exec(md) ?? fail("the report's LP-SUPA-001");
  const para = (label: RegExp) => {
    const m = new RegExp(`^\\*\\*(?:${label.source})\\.\\*\\* (.+)$`, "m").exec(sec[2]) ?? fail(`the report paragraph ${label}`);
    return runs(m[1]);
  };
  const where = /^- `([^`]+)`/m.exec(sec[2]) ?? fail("the report's location");
  const cover = /^(?:Laudo de segurança|Security report) · (.+)$/m.exec(md) ?? fail("the report cover line");
  return {
    cover: plain(cover[1]),
    verdict: plain(verdict[1]),
    title: plain(sec[1]),
    where: where[1],
    // "Crítica · Dados · 1 local · correção automática".
    meta: plain(/^\*\*.+$/m.exec(sec[2])?.[0] ?? fail("the report's severity line")),
    what: para(/O que está errado|What is wrong/),
    attack: para(/Como um invasor usaria|How an attacker would use it/),
    how: para(/Como corrigir|How to fix/),
  };
}
