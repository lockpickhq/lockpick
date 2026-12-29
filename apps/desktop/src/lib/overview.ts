// SPDX-License-Identifier: AGPL-3.0-only
// The project overview (DK1): what to do first and where it leads. Every
// "after" number is the engine's own formula (score.ts) run on the findings
// that would be left, so it is the score the next scan gives when those
// findings are gone. Pure, like groups.ts, so `node --test` loads it as is.

import type { CategoryId, Finding, Report, ScanSummary, Sev } from "./types";
import { group, type Group } from "./groups";
import { categoryOf, computeScorecard, scorecardOf } from "./score";

const RANK: Record<Sev, number> = { critical: 0, high: 1, medium: 2, low: 3, info: 4 };

/** Who closes it: the fixer alone, the fixer plus a key the user rotates, or the user. */
export type Handoff = "auto" | "rotate" | "manual";

export interface Todo {
  group: Group;
  /** The finding the "View" button opens. */
  first: Finding;
  category: CategoryId;
  /** The category's score now and with this group gone. */
  before: number;
  after: number;
  /** The overall score with this group gone. */
  overall: number;
  handoff: Handoff;
}

/** Secrets the fixer moves out of the code: the old value still has to be revoked. */
function handoffOf(g: Group): Handoff {
  if (!g.autofix) return "manual";
  return g.category === "secrets" ? "rotate" : "auto";
}

/** The score with some findings gone, over the same categories the report has. */
function without(report: Pick<Report, "findings" | "scorecard">, gone: (f: Finding) => boolean) {
  const ran = report.scorecard?.categories.map((c) => c.id);
  return computeScorecard(report.findings.filter((f) => !gone(f)), false, ran);
}

/**
 * The groups to fix first, at most `n`: worst severity first, then the one
 * that raises the overall score the most, then the one with more places.
 */
export function todos(report: Pick<Report, "findings" | "scorecard" | "status">, n = 3): Todo[] {
  if (report.status === "empty") return [];
  const now = scorecardOf(report);
  const cat = (id: CategoryId) => now.categories.find((c) => c.id === id)?.score ?? 100;
  const ranked = group(report.findings).map((g) => {
    const left = without(report, (f) => f.rule_id === g.rule_id);
    const category = g.category;
    return {
      group: g,
      first: g.findings[0],
      category,
      before: cat(category),
      after: left.categories.find((c) => c.id === category)?.score ?? 100,
      overall: left.overall ?? 100,
      handoff: handoffOf(g),
    } satisfies Todo;
  });
  ranked.sort(
    (a, b) =>
      RANK[a.group.severity] - RANK[b.group.severity] ||
      b.overall - a.overall ||
      b.group.findings.length - a.group.findings.length ||
      (a.group.rule_id < b.group.rule_id ? -1 : 1),
  );
  return ranked.slice(0, n);
}

/** The overall score and grade with every finding of these groups gone. */
export function afterTodos(report: Pick<Report, "findings" | "scorecard">, list: Todo[]): { score: number; grade: string; capped: boolean } {
  const ids = new Set(list.map((t) => t.group.rule_id));
  const s = without(report, (f) => ids.has(f.rule_id));
  // ADR 0001: the overall score never passes the weakest area by more than 25.
  const worst = s.categories.length ? Math.min(...s.categories.map((c) => c.score)) : 100;
  return { score: s.overall ?? 100, grade: s.grade ?? "A+", capped: s.overall !== null && s.overall < 100 && s.overall === worst + 25 };
}

/** Each category's score once every finding with an automatic fix is gone ("after Fix all"). */
export function afterFixAll(report: Pick<Report, "findings" | "scorecard">): Map<CategoryId, number> {
  const s = without(report, (f) => f.autofix);
  return new Map(s.categories.map((c) => [c.id, c.score]));
}

/** Findings an automatic fix can close. */
export function fixableCount(report: Pick<Report, "findings">): number {
  return report.findings.filter((f) => f.autofix).length;
}

/** Categories worst first, as the overview lists them. */
export function byScore<T extends { id: CategoryId; score: number }>(cats: T[]): T[] {
  return [...cats].sort((a, b) => a.score - b.score);
}

export const DAY = 24 * 60 * 60 * 1000;

/**
 * The trend of the last `days`: the scores in time order (oldest first) and
 * the change since the oldest one. Null with fewer than two scans.
 */
export function trend(history: Pick<ScanSummary, "scanned_at" | "score">[], now: number, days = 30): { points: number[]; delta: number } | null {
  const recent = history.filter((s) => s.scanned_at >= now - days * DAY).sort((a, b) => a.scanned_at - b.scanned_at);
  if (recent.length < 2) return null;
  const points = recent.map((s) => s.score);
  return { points, delta: points[points.length - 1] - points[0] };
}

/** A sparkline path in a `w`×`h` box, scores 0-100 bottom to top. */
export function sparkPath(points: number[], w: number, h: number, pad = 2): string {
  if (points.length < 2) return "";
  const step = (w - pad * 2) / (points.length - 1);
  const y = (v: number) => pad + (h - pad * 2) * (1 - Math.max(0, Math.min(100, v)) / 100);
  return points.map((v, i) => `${i ? "L" : "M"}${(pad + i * step).toFixed(1)} ${y(v).toFixed(1)}`).join(" ");
}

/** Category of a finding, for callers that only have the finding. */
export function categoryOfFinding(f: Pick<Finding, "category" | "rule_id">): CategoryId {
  return categoryOf(f.category, f.rule_id);
}
