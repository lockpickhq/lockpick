// SPDX-License-Identifier: AGPL-3.0-only
// Comparing two scans (D5): only the fingerprint says "same finding" (ADR 0001
// 1.4), so a finding that moved down ten lines is persistent, not new + fixed.

import type { Finding, Report } from "./types";

export interface Moved {
  finding: Finding;
  /** Where it was in the older scan, when the line changed. */
  from: { file: string; line: number } | null;
}

export interface ScanDiff {
  /** In the newer scan only. */
  added: Finding[];
  /** In the older scan only: fixed, or the code that had it is gone. */
  fixed: Finding[];
  /** In both; `from` set when it moved. */
  persistent: Moved[];
}

/** `older` and `newer` in time order; the caller sorts them. */
export function diffScans(older: Pick<Report, "findings">, newer: Pick<Report, "findings">): ScanDiff {
  const before = new Map(older.findings.map((f) => [f.fingerprint, f]));
  const after = new Set(newer.findings.map((f) => f.fingerprint));
  const added: Finding[] = [];
  const persistent: Moved[] = [];
  for (const f of newer.findings) {
    const was = before.get(f.fingerprint);
    if (!was) added.push(f);
    else persistent.push({ finding: f, from: was.line !== f.line || was.file !== f.file ? { file: was.file, line: was.line } : null });
  }
  const fixed = older.findings.filter((f) => !after.has(f.fingerprint));
  return { added, fixed, persistent };
}
