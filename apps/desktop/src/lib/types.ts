// SPDX-License-Identifier: AGPL-3.0-only
// Shapes returned by the Rust commands (src-tauri/src/view.rs, ops.rs, store.rs).

export type Sev = "critical" | "high" | "medium" | "low" | "info";
export const SEVERITIES: Sev[] = ["critical", "high", "medium", "low", "info"];

/** Score categories (ADR 0001, 1.5), in report order. */
export type CategoryId = "data" | "secrets" | "auth" | "payments" | "dependencies" | "config" | "ai-cost" | "privacy" | "other";

export interface CategoryScore {
  id: CategoryId;
  score: number;
  /** The same score in tenths (0-1000): moves even when `score` does not. */
  tenths: number;
  grade: string;
  /** S8: the technical text (engine, system), untranslated, shown as copyable details. */
  detail?: string;
  findings: number;
  worst: Sev | null;
}

/** Report::scorecard. `overall` is null for a folder that is not a project. */
export interface Scorecard {
  overall: number | null;
  grade: string | null;
  categories: CategoryScore[];
}

export type SkipReason = "too-large" | "not-utf8-name" | "unreadable" | "path-too-long" | "walk-error" | "other";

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
  /** Score category id (older reports: the rule's stack name; see score.ts). */
  category: string;
  /** Stacks the rule targets (`supabase`, `nextjs`, ...), when the Rust side sends them. */
  stack?: string[];
  title: L;
  message: L | null;
  file: string;
  line: number;
  column: number;
  snippet: SnippetLine[];
  evidence: L | null;
  explain: L;
  /** The rule's explanation at each level (rules v2): plain words, for developers, for an audit. */
  levels?: { plain: L; dev: L; audit: L };
  cwe?: string[];
  owasp?: string[];
  attack: L;
  fix: L;
  client_exposed: boolean;
  autofix: boolean;
  references: string[];
  /** The attacker's path to it (DK2, report v1 `path`): the way in, the hole, the damage. Absent before 0.3. */
  path?: PathStep[];
  /** A leaked secret (DK10): the leaked key assistant applies. `provider` when the rule or the variable says it. */
  leak?: { provider: string | null };
  /** N1: the text to paste into an AI tool, for a problem with no automatic fix (absent in scans saved before). */
  ai_prompt?: L;
}

/** DK10: whether a leaked value is still in the project. The value itself never leaves Rust. */
export interface LeakCheck {
  provider: string | null;
  /** False when the value could not be read (the finding is gone and was not checked before in this session). */
  known: boolean;
  /** Files of the project that still hold the value. */
  files: string[];
  /** Null when the folder has no `.git` of its own. */
  history: { commits: number; blobs: number; truncated: boolean } | null;
}

/** One step of an attacker's path, in order. `finding` is the fingerprint of the finding it is, if any. */
export interface PathStep {
  kind: "entry" | "weakness" | "impact" | "other";
  text: L;
  file: string | null;
  line: number | null;
  finding: string | null;
}

/** "watch": a re-scan by the folder watch (D19, docs/adr/0002 3.7). */
export type ScanKind = "scan" | "fix" | "undo" | "watch";

/** One finding of a watched project's alert (D19): never its code. */
export interface AlertItem {
  fingerprint: string;
  rule_id: string;
  severity: Sev;
  title: L;
  file: string;
  line: number;
  /** A fix had closed it and the re-check confirmed it: it came back. */
  regressed: boolean;
}

export type WatchStatus = "watching" | "scanning" | "error";

/** A watched project (D19, docs/adr/0002 3.7). */
export interface WatchState {
  project_id: string;
  path: string;
  since: number;
  last_scan_id: string | null;
  status: WatchStatus;
  checked_at: number | null;
  /** New findings since the user's last scan (or fix, or undo), worst first, at most 50. */
  alert: AlertItem[];
  alert_total: number;
  error: AppError | null;
}

/** watch-update: a re-scan changed the findings (fingerprints). */
export interface WatchUpdate {
  project_id: string;
  scan_id: string;
  new: string[];
  gone: string[];
  report: Report;
}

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
  /** Additive in v0.2 (docs/adr/0002-ipc-desktop-v02.md 3.1): absent in reports saved by v0.1. */
  status?: "ok" | "empty";
  scorecard?: Scorecard;
  skipped?: { path: string; reason: SkipReason | string }[];
  /** N5: "Can I publish?", read from this scan. */
  publish?: PublishCheck;
  /** N1: what this scan says about the problems of the one before (only a scan the user ran). */
  retest?: Retest[];
}

/** N5: one item of "Can I publish?". */
export interface PublishItem {
  id: "no-critical" | "no-browser-secret" | "env-not-public" | "database-locked";
  status: "pass" | "fail" | "not-applicable";
  title: L;
  missing?: L;
  findings?: string[];
}

export interface PublishCheck {
  ready: boolean;
  items: PublishItem[];
  notes?: L[];
}

/** N1: a problem of the scan before, after the new one: fixed, hidden (silenced, not fixed) or still open under a new fingerprint. */
export interface Retest {
  fingerprint: string;
  rule_id: string;
  file: string;
  outcome: "fixed" | "hidden" | "open";
  now?: string;
}

export interface FolderInfo {
  path: string;
  name: string;
  project_id: string;
  /** The bundled example project (D1), copied to a temporary folder. */
  example?: boolean;
  /** Fix transactions interrupted in this project (crash); tx_recover undoes them once the user confirms (S1). */
  pending_tx?: string[];
  /** A fix journal of Lockpick 0.3 or earlier inside the project: never read; the user is told (S1). */
  legacy_tx?: boolean;
  /** A repository downloaded from GitHub to scan (DK5): which one, and the exact commit. */
  remote?: RemoteInfo;
}

/** DK6: the pull request opened with the reviewed fixes. */
export interface PullResult {
  url: string;
  number: number;
  branch: string;
}

export interface RemoteInfo {
  full_name: string;
  branch: string;
  sha: string;
  private: boolean;
}

/** S4, S6: Settings > Backups. */
export interface BackupStatus {
  encrypted: boolean;
  /** "file" when the keychain could not keep the key: Settings says so. */
  key_store: "system" | "file";
  /** Why the keychain is not used, in the system's words. */
  keychain_error: string | null;
  retention_days: number;
  /** Scans kept per project. */
  history_limit: number;
  count: number;
  bytes: number;
}

export interface Recovered {
  tx_id: string;
  restored: string[];
  /** Files edited since: left alone, for the user to check. */
  conflicts: string[];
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
  /** Worst severity of the last scan and how many findings have it (0.3; absent in older entries). */
  last_worst?: Sev | null;
  last_worst_count?: number;
  /** `owner/name` of a GitHub repository (DK5): its folder is temporary, so a re-scan downloads it again. */
  remote?: string;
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
  /** Score per category at this scan (D6), when the Rust side records it. */
  categories?: { id: CategoryId; score: number; tenths: number }[];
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

/** "Fix all" (DK3): every automatic fix of the project, or the rules kept, checked by a re-scan in memory. */
export interface FixAllPreview {
  /** Empty when there is nothing to write. */
  token: string;
  rules: string[];
  patches: (PatchView & { rules: string[] })[];
  notes: { rule_id: string; text: L }[];
  before: Scorecard;
  /** The score of the re-scan with the plan written: not an estimate. */
  predicted: Scorecard;
  closes: number;
  manual: number;
  still_open: string[];
  introduced: string[];
  conflicts: { file: string; rules: string[] }[];
  /** Something to write, no conflict, and the re-scan closes every targeted finding. */
  ready: boolean;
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
  /** Two rules on the same lines (docs/adr/0002 3.2): fix_apply refuses until resolved. */
  conflicts?: { file: string; rules: string[] }[];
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

/** docs/adr/0002 3.5: something the app can connect for, and where. */
export type NetFeatureId = "updates" | "advisory-db" | "github";
export interface NetFeature {
  id: NetFeatureId;
  enabled: boolean;
  /** False until the user answered (first run). */
  asked: boolean;
  hosts: string[];
  purpose: { en: string; pt: string };
  sends: { en: string; pt: string };
  /** Updates only: the channel followed. */
  channel?: UpdateChannel;
}

export type UpdateProgress = { stage: "downloading"; done: number; total: number | null } | { stage: "verifying" | "installing" };
export type UpdateChannel = "stable" | "beta";
export interface UpdateInfo {
  version: string;
  date: string | null;
  notes: string | null;
  channel: UpdateChannel;
}

/** docs/adr/0002 3.6.1: the advisory base the scans use (F7). */
export interface DbStatus {
  source: "bundled" | "downloaded";
  generated: number;
  /** YYYY-MM-DD (UTC). */
  date: string;
  advisories: number;
  age_days: number;
  /** Older than 7 days. */
  stale: boolean;
  /** An installed base that does not verify: not used. */
  broken: boolean;
}
export interface DbUpdate {
  /** False: the published base is the one installed. */
  installed: boolean;
  status: DbStatus;
}

export interface AppInfo {
  version: string;
  engine: string;
  rules: number;
  advisories: number;
  startup_ms?: number;
  /** The build's date, YYYY-MM-DD (X9). */
  built?: string;
  /** 60 days or more since the build, by this computer's clock. */
  stale?: boolean;
}

/** docs/adr/0002 section 2. Unknown or missing: treat as "other". */
export type ErrorCode =
  | "cancelled"
  | "not-found"
  | "not-a-folder"
  | "permission"
  | "not-authorized"
  | "not-project"
  | "not-utf8"
  | "too-many-files"
  | "stale-plan"
  | "conflict"
  | "edited-since"
  | "pending-tx"
  | "no-autofix"
  | "network-off"
  | "offline"
  | "keychain"
  | "github-auth"
  | "connect-cancelled"
  | "other";

export interface AppError {
  en: string;
  pt: string;
  /** Lets a screen pick its own text and action (D7). */
  code?: ErrorCode | string;
  /** S8: the technical text (engine, system), untranslated, shown as copyable details. */
  detail?: string;
}

/** GitHub (DK4): connected or not, and as whom. The token never reaches the page. */
export interface GithubStatus {
  /** False in a build without the App's client id. */
  configured: boolean;
  login: string | null;
  /** The `github` switch of Privacy and network. */
  enabled: boolean;
  hosts: string[];
}

/** The device flow's code, typed by the user at `verification_uri` (always github.com/login/device). */
export interface DeviceCode {
  user_code: string;
  verification_uri: string;
  expires_in: number;
}

export interface GithubRepo {
  full_name: string;
  private: boolean;
  archived: boolean;
  default_branch: string;
  pushed_at: string | null;
}

export interface RepoList {
  repos: GithubRepo[];
  truncated: boolean;
  install_url: string;
}

/** A built-in rule as `chat_rules` sends it (0.3.1); the page adds the labels. */
export interface ChatRuleRaw {
  id: string;
  sev: string;
  cat: string;
  title: string;
  plain: string;
  dev: string;
  attack: string;
  fix: string;
  autofix: boolean;
  bad: { file: string; code: string } | null;
  good: { file: string; code: string } | null;
  words: string;
}
