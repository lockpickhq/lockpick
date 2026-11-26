// Loads the recorded CLI output (see scripts/capture-cli.mjs) and cuts excerpts out of it.
// Excerpts are always whole lines of the real output, never rewritten.
import type { Lang } from "../i18n";
import { ansiToLines, stripAnsi } from "./ansi";
import meta from "../data/cli/meta.json";
import rulesEn from "../data/cli/rules.en.json";
import rulesPt from "../data/cli/rules.pt.json";

const raw = import.meta.glob("../data/cli/*.ansi", { query: "?raw", import: "default", eager: true }) as Record<string, string>;

export const cliMeta = meta as { version: string; capturedAt: string };
export const cliVersion = cliMeta.version.replace(/^lockpick\s+/, "");

export type Rule = { id: string; severity: "critical" | "high" | "medium" | "low"; title: string; category: string; autofix: string | null };
export const rules = (lang: Lang) => (lang === "pt" ? rulesPt : rulesEn) as Rule[];

export interface Out {
  html: string[];
  text: string[];
}

export function output(name: string, lang: Lang): Out {
  const src = raw[`../data/cli/${name}.${lang}.ansi`];
  if (!src) throw new Error(`missing CLI capture ${name}.${lang}`);
  const html = ansiToLines(src);
  return { html, text: html.map((l) => stripAnsi(l.replace(/<[^>]+>/g, "")).replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&amp;/g, "&")) };
}

const slice = (o: Out, a: number, b: number) => ({ html: o.html.slice(a, b), text: o.text.slice(a, b) });

/** Removes the common indentation of an excerpt (the CLI indents everything by 2+ columns). */
export function dedent(o: Out): Out {
  const n = Math.min(...o.text.filter((l) => l.trim()).map((l) => l.length - l.trimStart().length));
  if (!n) return o;
  const cut = (h: string) => {
    // remove n leading spaces, which may sit inside the first <span>
    let left = n;
    return h.replace(/^((?:<[^>]+>)*)( +)/, (_m, tags: string, sp: string) => {
      const k = Math.min(left, sp.length);
      left -= k;
      return tags + sp.slice(k);
    });
  };
  return { html: o.html.map(cut), text: o.text.map((t) => t.slice(n)) };
}

/** The finding block (headline to blank line) whose text mentions `id`; `nth` picks among repeats. */
export function finding(o: Out, id: string, nth = 0): Out {
  const isHead = (t: string) => /^\s{2}[◆●▬■] /.test(t);
  let seen = 0;
  for (let i = 0; i < o.text.length; i++) {
    if (!isHead(o.text[i])) continue;
    let j = i + 1;
    while (j < o.text.length && o.text[j].trim() && !isHead(o.text[j])) j++;
    if (o.text.slice(i, j).some((t) => t.includes(id)) && seen++ === nth) return dedent(slice(o, i, j));
  }
  throw new Error(`finding ${id} not in output`);
}

/** Lines from the first one matching `from` up to (and including, if `inclusive`) the first matching `to`. */
export function between(o: Out, from: RegExp, to: RegExp, inclusive = true): Out {
  const a = o.text.findIndex((t) => from.test(t));
  if (a < 0) throw new Error(`no line matches ${from}`);
  let b = o.text.findIndex((t, i) => i > a && to.test(t));
  if (b < 0) b = o.text.length - 1;
  return dedent(slice(o, a, inclusive ? b + 1 : b));
}
