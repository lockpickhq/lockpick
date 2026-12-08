// SPDX-License-Identifier: AGPL-3.0-only
// Attack paths (DK2): the findings whose report carries the attacker's path, one
// per rule, worst first, and what each step is called. Pure, like overview.ts,
// so `node --test` loads it as is.

import type { Finding, PathStep, Report } from "./types";
import { todos } from "./overview";

const RANK = { critical: 0, high: 1, medium: 2, low: 3, info: 4 } as const;

export interface AttackPath {
  /** The finding the path leads to (the rule's first one with a path). */
  finding: Finding;
  steps: PathStep[];
  /** Other places of the same rule, each with its own path. */
  more: number;
}

/**
 * One path per rule, worst severity first, then in the order of the overview's
 * "things to do now" (the fix that raises the score most first).
 */
export function pathsOf(report: Pick<Report, "findings" | "scorecard" | "status">): AttackPath[] {
  if (report.status === "empty") return [];
  const order = new Map(todos(report, Infinity).map((t, i) => [t.group.rule_id, i]));
  const by = new Map<string, AttackPath>();
  for (const f of report.findings) {
    if (!f.path?.length) continue;
    const p = by.get(f.rule_id);
    if (p) p.more++;
    else by.set(f.rule_id, { finding: f, steps: f.path, more: 0 });
  }
  return [...by.values()].sort(
    (a, b) =>
      RANK[a.finding.severity] - RANK[b.finding.severity] ||
      (order.get(a.finding.rule_id) ?? 0) - (order.get(b.finding.rule_id) ?? 0),
  );
}

/** What a step is called: the first entry is the way in, later ones the access. */
export type StepRole = "entry" | "access" | "hole" | "damage" | "step";

export function rolesOf(steps: PathStep[]): StepRole[] {
  let entries = 0;
  return steps.map((s) => {
    if (s.kind === "entry") return entries++ === 0 ? "entry" : "access";
    if (s.kind === "weakness") return "hole";
    if (s.kind === "impact") return "damage";
    return "step";
  });
}

/** The step to break: the hole, or the finding's own step when no step says. */
export function breakAt(p: Pick<AttackPath, "finding" | "steps">): number {
  const own = p.steps.findIndex((s) => s.finding === p.finding.fingerprint);
  const hole = p.steps.findIndex((s) => s.kind === "weakness");
  return hole >= 0 ? hole : own;
}

