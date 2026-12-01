// SPDX-License-Identifier: AGPL-3.0-only
// The report as the list shows it (D2): findings grouped by rule ("×4 places"),
// filtered by category, stack, severity, "has a fix" and "new since the last
// scan", and searched by title, file and rule. Pure: no Svelte, no runtime
// imports, so `node --test` loads it as is and it is cheap to run per keystroke.

import type { CategoryId, Finding, L, Sev } from "./types";
import { categoryOf } from "./score";

const RANK: Record<Sev, number> = { critical: 0, high: 1, medium: 2, low: 3, info: 4 };

export interface Group {
  rule_id: string;
  /** Worst severity among its findings. */
  severity: Sev;
  category: CategoryId;
  stacks: string[];
  title: L;
  autofix: boolean;
  /** In report order. */
  findings: Finding[];
  /** Fingerprints not in the previous scan. */
  fresh: number;
}

/** Rule-id prefix to stack, for findings that do not carry `stack`. */
const PREFIX: Record<string, string> = {
  SUPA: "supabase",
  FB: "firebase",
  STRIPE: "stripe",
  API: "nextjs",
  DEP: "node",
};

export function stacksOf(f: Pick<Finding, "stack" | "rule_id">): string[] {
  const s = (f.stack ?? []).filter((x) => x !== "any");
  if (s.length) return s;
  const p = PREFIX[f.rule_id.split("-")[1] ?? ""];
  return p ? [p] : [];
}

export function group(findings: Finding[], previous: Set<string> | null = null): Group[] {
  const by = new Map<string, Group>();
  for (const f of findings) {
    let g = by.get(f.rule_id);
    if (!g) {
      g = {
        rule_id: f.rule_id,
        severity: f.severity,
        category: categoryOf(f.category, f.rule_id),
        stacks: [],
        title: f.title,
        autofix: f.autofix,
        findings: [],
        fresh: 0,
      };
      by.set(f.rule_id, g);
    }
    if (RANK[f.severity] < RANK[g.severity]) g.severity = f.severity;
    for (const s of stacksOf(f)) if (!g.stacks.includes(s)) g.stacks.push(s);
    g.findings.push(f);
    if (previous && !previous.has(f.fingerprint)) g.fresh++;
  }
  return [...by.values()].sort(
    (a, b) => RANK[a.severity] - RANK[b.severity] || (a.rule_id < b.rule_id ? -1 : a.rule_id > b.rule_id ? 1 : 0),
  );
}

export interface Filters {
  query: string;
  severities: Sev[];
  categories: CategoryId[];
  stacks: string[];
  fixable: boolean;
  fresh: boolean;
}

export const noFilters = (): Filters => ({ query: "", severities: [], categories: [], stacks: [], fixable: false, fresh: false });

export function activeCount(f: Filters): number {
  return f.severities.length + f.categories.length + f.stacks.length + (f.fixable ? 1 : 0) + (f.fresh ? 1 : 0);
}

/** Lowercase, no accents: "configuração" matches "configuracao". */
export function fold(s: string): string {
  return s.normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();
}

/**
 * Groups that pass the filters. A search narrows each group to the findings
 * that match (by file), unless the group matches as a whole (title or rule).
 * `previous` is the fingerprint set of the last scan, for the "new" filter.
 */
export function applyFilters(groups: Group[], f: Filters, lang: keyof L, previous: Set<string> | null): Group[] {
  const terms = fold(f.query).split(/\s+/).filter(Boolean);
  const out: Group[] = [];
  for (const g of groups) {
    if (f.severities.length && !f.severities.includes(g.severity)) continue;
    if (f.categories.length && !f.categories.includes(g.category)) continue;
    if (f.stacks.length && !g.stacks.some((s) => f.stacks.includes(s))) continue;
    if (f.fixable && !g.autofix) continue;
    let findings = g.findings;
    if (f.fresh) {
      if (!previous) continue;
      findings = findings.filter((x) => !previous.has(x.fingerprint));
    }
    if (terms.length) {
      const head = fold(`${g.title[lang]} ${g.rule_id}`);
      findings = findings.filter((x) => {
        const hay = `${head} ${fold(x.file)}:${x.line}`;
        return terms.every((t) => hay.includes(t));
      });
    }
    if (!findings.length) continue;
    out.push(findings === g.findings ? g : { ...g, findings });
  }
  return out;
}

export interface Facets {
  severities: Map<Sev, number>;
  categories: Map<CategoryId, number>;
  stacks: Map<string, number>;
  fixable: number;
  fresh: number;
}

/** How many groups each filter value would keep, for the filter menu. */
export function facets(groups: Group[]): Facets {
  const inc = <K>(m: Map<K, number>, k: K) => m.set(k, (m.get(k) ?? 0) + 1);
  const out: Facets = { severities: new Map(), categories: new Map(), stacks: new Map(), fixable: 0, fresh: 0 };
  for (const g of groups) {
    inc(out.severities, g.severity);
    inc(out.categories, g.category);
    for (const s of g.stacks) inc(out.stacks, s);
    if (g.autofix) out.fixable++;
    if (g.fresh) out.fresh++;
  }
  return out;
}
