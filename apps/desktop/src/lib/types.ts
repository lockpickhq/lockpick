// SPDX-License-Identifier: AGPL-3.0-only
// Shapes returned by the Rust commands (src-tauri/src/view.rs, ops.rs, store.rs).

export type Sev = "critical" | "high" | "medium" | "low" | "info";
export const SEVERITIES: Sev[] = ["critical", "high", "medium", "low", "info"];

export interface L {
  en: string;
  pt: string;
}

export interface SnippetLine {
  line: number;
  text: string;
  highlight: boolean;
}

export interface Finding {
  fingerprint: string;
  rule_id: string;
  severity: Sev;
  confidence: "low" | "medium" | "high";
  category: string;
  title: L;
  message: L | null;
  file: string;
  line: number;
  column: number;
  snippet: SnippetLine[];
  evidence: L | null;
  explain: L;
  attack: L;
  fix: L;
  client_exposed: boolean;
  autofix: boolean;
  references: string[];
}

export type ScanKind = "scan" | "fix" | "undo";

export interface Report {
  scan_id: string;
  project_id: string;
  project_name: string;
  root: string;
  scanned_at: number;
  kind: ScanKind;
  score: number;
  grade: string;
  counts: Record<Sev, number>;
  files_scanned: number;
  rules_run: number;
  duration_ms: number;
  stats: { sql_files: number; tables: number; packages: number; secret_rules: number; code_rules: number };
  findings: Finding[];
  engine_version: string;
}

export interface FolderInfo {
  path: string;
  name: string;
  project_id: string;
}

export interface ProjectEntry {
  id: string;
  path: string;
  name: string;
  last_scan_id: string;
  last_scan_at: number;
  last_grade: string;
  last_score: number;
  last_open: number;
}

export interface ScanSummary {
  id: string;
  scanned_at: number;
  kind: ScanKind;
  rule_id: string | null;
  verified: number;
  score: number;
  grade: string;
  open: number;
  critical: number;
  high: number;
}

/** Real steps of an engine scan (lockpick_engine::Progress). */
export type Progress =
  | { stage: "reading" }
  | { stage: "read"; files: number }
  | { stage: "files"; done: number; total: number }
  | { stage: "analyzer"; rule_id: string; name: string; done: number; total: number }
  | { stage: "finishing" };

export interface PatchView {
  file: string;
  created: boolean;
  diff: string;
  added: number;
  removed: number;
}

export interface RuleCheck {
  rule_id: string;
  before: number;
  after: number;
}

export interface FixPreview {
  rule_id: string;
  token: string;
  patches: PatchView[];
  notes: L[];
  checks: RuleCheck[];
  targeted: number;
  closes: number;
}

export interface FixResult {
  report: Report;
  rule_id: string;
  backup_id: string;
  verified: string[];
  still_open: string[];
  checks: RuleCheck[];
  files: string[];
}

export interface Loaded {
  report: Report;
  verified: string[];
  backup_id: string | null;
  undone: boolean;
  rule_id: string | null;
}

export interface AppInfo {
  version: string;
  engine: string;
  rules: number;
  advisories: number;
}

export interface AppError {
  en: string;
  pt: string;
}
