// SPDX-License-Identifier: AGPL-3.0-only
// Score per category (ADR 0001, 1.5). The engine computes it (Report::scorecard)
// and the Rust side sends it as `report.scorecard`; reports saved before that
// field existed get the same numbers from this mirror of crates/engine/src/model.rs.
// Kept free of runtime imports so `node --test` can load it as is.

import type { CategoryId, CategoryScore, Finding, Report, Scorecard, Sev } from "./types";

/** Report order (Category::ALL). */
export const CATEGORIES: CategoryId[] = [
  "data",
  "secrets",
  "auth",
  "payments",
  "dependencies",
  "config",
  "ai-cost",
  "privacy",
  "other",
];

/** What the v0.1 rules covered; a report that does not say which ran gets these. */
const V1: CategoryId[] = ["data", "secrets", "auth", "payments", "dependencies", "config"];

const WEIGHT: Record<Sev, number> = { critical: 60, high: 30, medium: 12, low: 4, info: 0 };
const ORDER: Sev[] = ["critical", "high", "medium", "low", "info"];

/** Category::from_rule: rule format 2 uses the ids, format 1 named stacks. */
export function categoryOf(category: string, ruleId: string): CategoryId {
  switch (category) {
    case "supabase":
    case "firebase":
      return "data";
    case "nextjs":
      return "auth";
  }
  if ((CATEGORIES as string[]).includes(category)) return category as CategoryId;
  switch (ruleId.split("-")[1] ?? "") {
    case "SUPA":
    case "FB":
      return "data";
    case "SEC":
      return "secrets";
    case "API":
      return "auth";
    case "STRIPE":
      return "payments";
    case "DEP":
      return "dependencies";
    case "CFG":
      return "config";
  }
  return "other";
}

/** category_tenths: 0-1000, logarithmic in the count, never 0. */
export function categoryTenths(sevs: Iterable<Sev>): number {
  const n: Record<Sev, number> = { critical: 0, high: 0, medium: 0, low: 0, info: 0 };
  for (const s of sevs) n[s]++;
  const penalty = ORDER.reduce((p, s) => p + WEIGHT[s] * Math.log2(1 + n[s]), 0);
  return Math.round((1000 * 40) / (40 + penalty));
}

export function grade(score: number): string {
  if (score >= 97) return "A+";
  if (score >= 90) return "A";
  if (score >= 75) return "B";
  if (score >= 60) return "C";
  if (score >= 40) return "D";
  return "F";
}

const weightOf = (c: CategoryId) => (c === "data" || c === "secrets" ? 2 : 1);

/**
 * Report::scorecard from the findings, for reports that do not carry it.
 * `ran`: categories the engine already listed for this project; they stay in the
 * mean even with no finding left (ai-cost ran and found nothing).
 */
export function computeScorecard(findings: Pick<Finding, "category" | "rule_id" | "severity">[], empty = false, ran: CategoryId[] = []): Scorecard {
  if (empty) return { overall: null, grade: null, categories: [] };
  const per = new Map<CategoryId, Sev[]>();
  const inPlay = new Set<CategoryId>([...V1, ...ran]);
  for (const f of findings) {
    const c = categoryOf(f.category, f.rule_id);
    inPlay.add(c);
    per.set(c, [...(per.get(c) ?? []), f.severity]);
  }
  const categories: CategoryScore[] = CATEGORIES.filter((c) => inPlay.has(c)).map((id) => {
    const sevs = per.get(id) ?? [];
    const tenths = categoryTenths(sevs);
    const score = Math.floor((tenths + 5) / 10);
    const worst = ORDER.find((s) => sevs.includes(s)) ?? null;
    return { id, score, tenths, grade: grade(score), findings: sevs.length, worst };
  });
  let sum = 0;
  let weights = 0;
  for (const c of categories) {
    sum += c.score * weightOf(c.id);
    weights += weightOf(c.id);
  }
  const mean = weights === 0 ? 100 : Math.round(sum / weights);
  const worst = categories.length ? Math.min(...categories.map((c) => c.score)) : 100;
  const overall = Math.min(mean, worst + 25, 100);
  return { overall, grade: grade(overall), categories };
}

/** The scorecard of a report: the engine's when it came with one. */
export function scorecardOf(r: Pick<Report, "findings" | "scorecard" | "status">): Scorecard {
  return r.scorecard ?? computeScorecard(r.findings, r.status === "empty");
}

export interface CategoryDelta {
  id: CategoryId;
  score: number;
  tenths: number;
  grade: string;
  findings: number;
  worst: Sev | null;
  /** Score before, when there is a previous scan to compare with. */
  before: number | null;
  /** Change in whole points, or in tenths (as a fraction) when the whole score did not move. */
  delta: number;
}

/** Each category of `now` next to the same category in `before` (ADR 0001: tenths when the integer did not move). */
export function deltas(now: Scorecard, before: Scorecard | null): CategoryDelta[] {
  return now.categories.map((c) => {
    const b = before?.categories.find((x) => x.id === c.id) ?? null;
    let delta = 0;
    if (b) delta = c.score !== b.score ? c.score - b.score : (c.tenths - b.tenths) / 10;
    return { ...c, before: b?.score ?? null, delta };
  });
}
