// SPDX-License-Identifier: AGPL-3.0-only
// Interface text (D30). The catalogs are en.ts and pt.ts; findings bring their
// own text in both languages from the engine. Numbers and dates follow the
// language's locale through Intl, and {n} picks the plural form.

import type { L, Sev } from "../types";
import { clock } from "../clock";
import { en } from "./en";
import { pt } from "./pt";
import type { ArgsOf, Catalog, Key, Mismatch, Text } from "./types";

export type Lang = "pt" | "en";
export const LANGS: Lang[] = ["pt", "en"];
export const LOCALE: Record<Lang, string> = { pt: "pt-BR", en: "en-US" };

// A key with different {placeholders} in pt and en stops the build here.
const placeholdersAgree: [Mismatch<typeof en, typeof pt>] extends [never] ? true : Mismatch<typeof en, typeof pt> = true;
void placeholdersAgree;

const catalogs: Record<Lang, Catalog> = { en, pt };

const plurals = new Map<Lang, Intl.PluralRules>();
const numbers = new Map<Lang, Intl.NumberFormat>();
function rules(lang: Lang) {
  let r = plurals.get(lang);
  if (!r) plurals.set(lang, (r = new Intl.PluralRules(LOCALE[lang])));
  return r;
}
export function fmtNum(lang: Lang, n: number): string {
  let f = numbers.get(lang);
  if (!f) numbers.set(lang, (f = new Intl.NumberFormat(LOCALE[lang], { maximumFractionDigits: 1 })));
  return f.format(n);
}

function form(lang: Lang, text: Text, n: unknown): string {
  if (typeof text === "string") return text;
  return typeof n === "number" && rules(lang).select(n) === "one" ? text.one : text.other;
}

export function translate<K extends Key>(lang: Lang, key: K, ...[vars]: ArgsOf<K>): string {
  const v = (vars ?? {}) as Record<string, string | number>;
  let s = form(lang, catalogs[lang][key] ?? en[key], v.n);
  for (const [k, x] of Object.entries(v)) s = s.replaceAll(`{${k}}`, typeof x === "number" ? fmtNum(lang, x) : x);
  return s;
}

export function pick(lang: Lang, l: L | null | undefined): string {
  return l ? l[lang] : "";
}

export function sevLabel(lang: Lang, s: Sev): string {
  return translate(lang, `sev.${s}`);
}

export function systemLang(): Lang {
  return (navigator.language || "en").toLowerCase().startsWith("pt") ? "pt" : "en";
}

export function fmtDate(lang: Lang, ms: number): string {
  return new Intl.DateTimeFormat(LOCALE[lang], { dateStyle: "medium", timeStyle: "short" }).format(new Date(ms));
}

export function fmtDay(lang: Lang, ms: number): string {
  return new Intl.DateTimeFormat(LOCALE[lang], { day: "numeric", month: "short" }).format(new Date(ms));
}

/** "3 min ago", "yesterday": for lists where the exact time is in a tooltip. */
export function fmtAgo(lang: Lang, ms: number, now = clock.now()): string {
  const rtf = new Intl.RelativeTimeFormat(LOCALE[lang], { numeric: "auto" });
  const s = Math.round((ms - now) / 1000);
  const steps: [number, Intl.RelativeTimeFormatUnit][] = [
    [60, "second"],
    [60, "minute"],
    [24, "hour"],
    [7, "day"],
    [4.35, "week"],
    [12, "month"],
    [Infinity, "year"],
  ];
  let v = s;
  for (const [size, unit] of steps) {
    if (Math.abs(v) < size) return rtf.format(Math.round(v), unit);
    v /= size;
  }
  return fmtDate(lang, ms);
}

export function fmtMs(lang: Lang, ms: number): string {
  if (ms < 1000) return `${fmtNum(lang, ms)} ms`;
  return `${fmtNum(lang, ms / 1000)} s`;
}

export type { Key, ArgsOf };
export type { PlainKey } from "./types";
