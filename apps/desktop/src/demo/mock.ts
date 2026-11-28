// SPDX-License-Identifier: AGPL-3.0-only
// Dev-only stand-in for the Rust commands, replaying real engine output
// recorded by `cargo test write_demo_fixture -- --ignored` (src-tauri/src/ops.rs).
// Never part of a production build: api.ts only imports it when import.meta.env.DEV.

import fixture from "./fixture.json";
import type { FixPreview, FixResult, Loaded, Progress, ProjectEntry, Report, ScanSummary } from "../lib/types";

const f = fixture as unknown as {
  root: string;
  progress: Progress[];
  report: Report;
  previews: Record<string, FixPreview>;
  fix: FixResult;
  history: ScanSummary[];
  projects: ProjectEntry[];
  info: { rules: number; advisories: number };
};

const params = new URLSearchParams(location.search);
let fixed = params.has("fixed");
let projects: ProjectEntry[] = params.has("fresh") ? [] : f.projects;
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

export async function call<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  const r = (v: unknown) => v as T;
  switch (cmd) {
    case "app_info":
      return r({ version: "0.1.0", engine: f.report.engine_version, ...f.info });
    case "list_projects":
      return r(projects);
    case "pick_folder":
    case "inspect_folder":
      return r({ path: f.root, name: "shop", project_id: f.report.project_id });
    case "scan_project": {
      const onProgress = args.onProgress as (p: Progress) => void;
      const hold = params.get("hold");
      for (const p of f.progress) {
        onProgress(p);
        await sleep(p.stage === "analyzer" ? 90 : 12);
        if (hold && p.stage === "analyzer" && p.done === Number(hold)) await new Promise(() => {});
      }
      projects = f.projects;
      return r(fixed ? f.fix.report : f.report);
    }
    case "list_history":
      return r(f.history);
    case "load_scan": {
      const isFix = args.scanId === f.fix.report.scan_id;
      const loaded: Loaded = isFix
        ? { report: f.fix.report, verified: f.fix.verified, backup_id: f.fix.backup_id, undone: false, rule_id: f.fix.rule_id }
        : { report: f.report, verified: [], backup_id: null, undone: false, rule_id: null };
      return r(loaded);
    }
    case "fix_preview": {
      await sleep(400);
      const p = f.previews[args.ruleId as string];
      if (!p) throw { en: "No recorded preview for this rule.", pt: "Sem prévia gravada para esta regra." };
      return r(p);
    }
    case "fix_apply":
      await sleep(600);
      fixed = true;
      return r(f.fix);
    case "fix_undo":
      fixed = false;
      return r(f.report);
    case "export_report":
      return r(`~/Documents/lockpick-shop-${args.scanId}.${args.format}`);
    case "print_report":
      window.print();
      return r(undefined);
    case "forget_project":
      projects = projects.filter((p) => p.id !== args.projectId);
      return r(undefined);
  }
  throw new Error(`unknown command ${cmd}`);
}
