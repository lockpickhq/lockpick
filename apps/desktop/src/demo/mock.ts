// SPDX-License-Identifier: AGPL-3.0-only
// Dev-only stand-in for the Rust commands, replaying real engine output
// recorded by `cargo test write_demo_fixture -- --ignored` (src-tauri/src/ops.rs).
// Never part of a production build: api.ts only imports it when import.meta.env.DEV.
//
// It speaks the v0.2 IPC (docs/adr/0002-ipc-desktop-v02.md): a fixture recorded
// before that gets `status`, `scorecard`, `stack` and per-scan categories filled
// in here with the engine's own formula (lib/score.ts).
//
// URL knobs, for screenshots and the state catalog:
//   ?fresh          no projects yet (first run)
//   ?fixed          the scan returns the report after the Stripe fix
//   ?hold=N         the scan stops after the Nth analyzer
//   ?scanerror=C    the scan fails with error code C (permission, not-found, ...)
//   ?empty          the scan finds no project (status "empty")
//   ?huge           the folder has 48,213 files
//   ?history=N      N saved scans in the history (default 9)
//   ?watchalert     turning the folder watch on raises an alert after 1.5 s
//   ?github         GitHub is already connected (as @ana)

import fixture from "./fixture.json";
import chatRules from "./chat-rules.json";
import { computeScorecard } from "../lib/score";
import { stacksOf } from "../lib/groups";
import { clock } from "../lib/clock";
import type { AlertItem, FixAllPreview, FixPreview, FixResult, Finding, Loaded, Progress, ProjectEntry, Report, ScanSummary, Scorecard, WatchState, WatchUpdate } from "../lib/types";

const f = fixture as unknown as {
  root: string;
  progress: Progress[];
  report: Report;
  previews: Record<string, FixPreview>;
  fix_all: FixAllPreview;
  fix: FixResult;
  history: ScanSummary[];
  projects: ProjectEntry[];
  info: { rules: number; advisories: number };
};

/** DK10: the leak hint the 0.3 backend adds (src-tauri/src/leak.rs, is_leak and provider_for by rule). */
const LEAK_RULES: Record<string, string | null> = {
  "LP-SEC-001": "supabase", "LP-SEC-002": "stripe", "LP-SEC-003": "stripe", "LP-SEC-004": "openai", "LP-SEC-005": null,
  "LP-SEC-006": "google", "LP-SEC-007": "aws", "LP-SEC-009": null, "LP-SEC-010": null, "LP-AI-002": null,
};
function leakOf(x: Finding): Finding["leak"] {
  return x.rule_id in LEAK_RULES ? { provider: LEAK_RULES[x.rule_id] } : undefined;
}

/** The categories the recorded engine listed, ai-cost included. */
const RAN = (f.report.scorecard?.categories ?? []).map((c) => c.id as Scorecard["categories"][number]["id"]);

/** What the v0.2 backend adds to a report (docs/adr/0002 3.1). */
function v2(r: Report): Report {
  const findings = r.findings.map((x) => ({ ...x, stack: x.stack ?? stacksOf(x), leak: x.leak ?? leakOf(x) }));
  const empty = r.status === "empty";
  const scorecard = r.scorecard ?? computeScorecard(findings, empty, RAN);
  return {
    ...r,
    findings,
    status: r.status ?? "ok",
    scorecard,
    score: scorecard.overall ?? 0,
    grade: scorecard.grade ?? "—",
    skipped: r.skipped ?? [{ path: "public/hero.mp4", reason: "too-large" }],
  };
}

const url = new URLSearchParams(location.search);

/** The knobs above; the state catalog sets them in code for its screen states. */
export const knobs = {
  fresh: url.has("fresh"),
  fixed: url.has("fixed"),
  hold: url.get("hold"),
  scanerror: url.get("scanerror"),
  empty: url.has("empty"),
  huge: url.has("huge"),
  history: Number(url.get("history") ?? 9),
  watchalert: url.has("watchalert"),
  github: url.has("github"),
  nokeychain: url.has("nokeychain"),
  /** Every project with a name far wider than any list. */
  longname: url.has("longname"),
  /** Updates on and a newer release waiting. */
  update: url.has("update"),
};

export function configure(k: Partial<typeof knobs>) {
  Object.assign(knobs, k);
  fixed = knobs.fixed;
  projects = knobs.fresh ? [] : allProjects;
  ghLogin = knobs.github ? "ana" : null;
}

const DAY = 86_400_000;
const base = v2(f.report);
const afterFix = v2(f.fix.report);
const worstOf = (r: Report) => {
  const order = ["critical", "high", "medium", "low", "info"] as const;
  const w = order.find((s) => r.findings.some((x) => x.severity === s)) ?? null;
  return { last_worst: w, last_worst_count: w ? r.findings.filter((x) => x.severity === w).length : 0 };
};
// The recorded project, and two more for the start screen's list (they open the same report).
const allProjects: ProjectEntry[] = [
  ...f.projects.map((p) => ({ ...p, last_grade: base.grade, last_score: base.score, ...worstOf(base) })),
  { id: "a1d2c3b4e5f60718", path: "~/code/landing", name: "landing", last_scan_id: base.scan_id, last_scan_at: base.scanned_at - 1 * DAY, last_grade: "A", last_score: 94, last_open: 2, last_worst: "low", last_worst_count: 2 },
  { id: "b7c6d5e4f3a2b1c0", path: "~/agencia/cliente-x", name: "cliente-x", last_scan_id: base.scan_id, last_scan_at: base.scanned_at - 3 * DAY, last_grade: "B", last_score: 81, last_open: 1, last_worst: "high", last_worst_count: 1 },
];
// "Now" is two minutes after the recorded scan, so "scanned 2 min ago" never changes.
clock.now = () => afterFix.scanned_at + 2 * 60_000;
let fixed = knobs.fixed;
let projects: ProjectEntry[] = knobs.fresh ? [] : allProjects;
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
let cancel: (() => void) | null = null;


/**
 * A believable history: the project started worse two weeks ago, got better
 * with each fix, had one regression, and ends with the two recorded scans.
 * Every saved scan is a real subset/superset of the fixture's findings.
 */
const history: { summary: ScanSummary; report: Report; rule_id: string | null; verified: string[] }[] = (() => {
  const n = Math.max(2, knobs.history);
  const all = base.findings;
  const extra: Finding[] = all.slice(0, 4).map((x, i) => ({ ...x, fingerprint: `old${i}${x.fingerprint.slice(4)}`, line: x.line + 7 }));
  const out: typeof history = [];
  const kinds: ScanSummary["kind"][] = ["scan", "scan", "fix", "scan", "undo", "scan", "fix", "scan", "fix"];
  for (let i = 0; i < n - 2; i++) {
    // Older scans had the extra findings, removed one by one.
    const findings = [...all, ...extra.slice(0, Math.max(0, extra.length - i))];
    const at = base.scanned_at - (n - 2 - i) * 1.6 * DAY;
    const kind = i === 0 ? "scan" : kinds[i % kinds.length];
    out.push(make(findings, at, `1795${String(i).padStart(4, "0")}-h`, kind, kind === "scan" ? null : "LP-SEC-009"));
  }
  out.push(make(base.findings, base.scanned_at, base.scan_id, "scan", null));
  out.push(make(afterFix.findings, afterFix.scanned_at, afterFix.scan_id, "fix", f.fix.rule_id, f.fix.verified));
  return out.reverse();

  function make(findings: Finding[], at: number, id: string, kind: ScanSummary["kind"], rule: string | null, verified: string[] = []) {
    const report = v2({ ...base, findings, scan_id: id, scanned_at: at, kind, scorecard: undefined });
    report.counts = { critical: 0, high: 0, medium: 0, low: 0, info: 0 };
    for (const x of findings) report.counts[x.severity]++;
    const summary: ScanSummary = {
      id,
      scanned_at: at,
      kind,
      rule_id: rule,
      verified: verified.length || (kind === "fix" ? 1 : 0),
      score: report.score,
      grade: report.grade,
      open: findings.length,
      critical: report.counts.critical,
      high: report.counts.high,
      categories: report.scorecard!.categories.map((c) => ({ id: c.id, score: c.score, tenths: c.tenths })),
    };
    return { summary, report, rule_id: rule, verified };
  }
})();

function err(code: string) {
  const text: Record<string, { en: string; pt: string }> = {
    permission: { en: "Access is denied (os error 5).", pt: "Acesso negado (erro do sistema 5)." },
    "not-found": { en: "The folder no longer exists.", pt: "A pasta não existe mais." },
    "not-a-folder": { en: "This is a file, not a folder.", pt: "Isto é um arquivo, não uma pasta." },
    "not-authorized": { en: "Choose the folder again to scan it.", pt: "Escolha a pasta de novo para varrê-la." },
    cancelled: { en: "Scan cancelled.", pt: "Varredura cancelada." },
  };
  return { code, ...(text[code] ?? { en: "Unexpected failure in the engine.", pt: "Falha inesperada no motor." }) };
}

let updates = knobs.update;
let advisoryDb = false;

// GitHub (DK4). The device flow waits until the user (or the catalog) cancels it.
let ghLogin: string | null = knobs.github ? "ana" : null;
/** The repository the last `github_fetch` downloaded (DK5): its scans carry its name. */
let fetched: string | null = null;
let ghCancel: (() => void) | null = null;
const ghHosts = ["github.com", "api.github.com", "codeload.github.com"];
const ghStatus = () => ({ configured: true, login: ghLogin, enabled: ghLogin !== null, hosts: ghHosts });
const ghRepos = [
  { full_name: "ana/meu-saas", private: true, archived: false, default_branch: "main", pushed_at: "2026-12-07T18:00:00Z" },
  { full_name: "ana/landing", private: false, archived: false, default_branch: "main", pushed_at: "2026-12-02T12:00:00Z" },
  { full_name: "agencia/cliente-x", private: true, archived: false, default_branch: "master", pushed_at: "2026-11-20T09:30:00Z" },
  { full_name: "ana/old-prototype", private: true, archived: true, default_branch: "main", pushed_at: "2025-03-14T16:00:00Z" },
];
const dbStatus = { source: "bundled", generated: 1_764_979_200, date: "2025-12-06", advisories: 1_284, age_days: 365, stale: true, broken: false };

// Folder watch (D19). ?watchalert=1 raises an alert 1.5 s after the switch is turned on.
let watched: WatchState | null = null;
let watchNotify = true;
let watchEmit: { state: (s: WatchState) => void; update: (u: WatchUpdate) => void } | null = null;

function demoAlert(): AlertItem[] {
  return base.findings.slice(0, 2).map((x, i) => ({
    fingerprint: x.fingerprint,
    rule_id: x.rule_id,
    severity: x.severity,
    title: x.title,
    file: x.file,
    line: x.line,
    regressed: i === 1,
  }));
}

export function onWatch(handlers: { state: (s: WatchState) => void; update: (u: WatchUpdate) => void }): () => void {
  watchEmit = handlers;
  return () => (watchEmit = null);
}

/** Every command called, for the keyboard tests (dev catalog only). */
const calls: string[] = [];
(globalThis as { __lockpickCalls?: string[] }).__lockpickCalls = calls;

export async function call<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  const LONG = "loja-de-cosmeticos-artesanais-da-dona-mariazinha-versao-final-2026-agora-vai";
  const r = (v: unknown) =>
    (knobs.longname && v !== undefined ? JSON.parse(JSON.stringify(v).replace(/"(name|project_name)":"[^"]*"/g, `"$1":"${LONG}"`)) : v) as T;
  calls.push(cmd);
  switch (cmd) {
    case "app_info":
      return r({ version: "0.5.0", engine: base.engine_version, ...f.info, startup_ms: 212 });
    case "window_ready":
    case "window_control":
    case "tray_show":
      return r(undefined);
    case "chat_rules":
      return r(args.lang === "en" ? chatRules.en : chatRules.pt);
    case "privacy_list":
    case "privacy_set":
      if (cmd === "privacy_set" && args.id === "updates") updates = args.enabled === true;
      if (cmd === "privacy_set" && args.id === "advisory-db") advisoryDb = args.enabled === true;
      if (cmd === "privacy_set" && args.id === "github" && args.enabled !== true) ghLogin = null;
      return r([
        {
          id: "updates",
          enabled: updates,
          asked: true,
          hosts: ["github.com", "objects.githubusercontent.com", "release-assets.githubusercontent.com"],
          purpose: { en: "Check for a new version of Lockpick once a day and install it when you ask.", pt: "Procurar uma versão nova do Lockpick uma vez por dia e instalar quando você pedir." },
          channel: "stable",
          sends: { en: "A plain request for a fixed file (latest.json). Nothing about you or your projects.", pt: "Um pedido simples de um arquivo fixo (latest.json). Nada sobre você ou seus projetos." },
        },
        {
          id: "advisory-db",
          enabled: advisoryDb,
          asked: true,
          hosts: ["github.com", "objects.githubusercontent.com", "release-assets.githubusercontent.com"],
          purpose: { en: "Download the newest advisory base (known vulnerable packages) when you click Update base. Never on its own.", pt: "Baixar a base de alertas mais nova (pacotes com falha conhecida) quando você clicar em Atualizar base. Nunca sozinho." },
          sends: { en: "Plain requests for two fixed files (the base and its signature). Nothing about you or your projects.", pt: "Pedidos simples de dois arquivos fixos (a base e a assinatura). Nada sobre você ou seus projetos." },
        },
        {
          id: "github",
          enabled: ghLogin !== null,
          asked: ghLogin !== null,
          hosts: ghHosts,
          purpose: { en: "Connect your GitHub account, list the repositories you gave Lockpick, download one to scan, and open a pull request with a fix you reviewed.", pt: "Conectar a sua conta do GitHub, listar os repositórios que você deu ao Lockpick, baixar um para varrer e abrir um pull request com uma correção que você revisou." },
          sends: { en: "To GitHub only, with your token (kept in this computer's keychain). Nothing goes to a Lockpick server.", pt: "Só para o GitHub, com o seu token (guardado no chaveiro deste computador). Nada vai para um servidor do Lockpick." },
        },
      ]);
    case "db_status":
      return r(dbStatus);
    case "db_update":
      if (!advisoryDb) throw { code: "network-off", en: "This feature is off.", pt: "Este recurso está desligado." };
      Object.assign(dbStatus, { source: "downloaded", generated: 1_796_515_200, date: "2026-12-06", advisories: 48_310, age_days: 0, stale: false });
      return r({ installed: true, status: dbStatus });
    case "update_check":
      if (!updates) throw { code: "network-off", en: "This feature is off.", pt: "Este recurso está desligado." };
      return r(knobs.update ? { version: "0.5.1", date: null, notes: null, channel: "stable" } : null);
    case "update_install":
      return r(undefined);
    case "update_set_channel":
      return r(undefined);
    case "list_projects":
      return r(projects);
    case "pick_folder":
    case "inspect_folder":
      fetched = null;
      return r({ path: f.root, name: "shop", project_id: base.project_id, example: false, pending_tx: [] });
    case "open_example":
      fetched = null;
      return r({ path: "%TEMP%/lockpick-example-7f3a/next-supabase-vulnerable", name: "next-supabase-vulnerable", project_id: base.project_id, example: true, pending_tx: [] });
    case "scan_project": {
      const onProgress = args.onProgress as (p: Progress) => void;
      const hold = knobs.hold;
      const stopped = new Promise<"cancelled">((res) => (cancel = () => res("cancelled")));
      const huge = knobs.huge;
      for (const p of f.progress) {
        const shown: Progress =
          huge && p.stage === "read" ? { stage: "read", files: 48_213 } : huge && p.stage === "files" ? { ...p, total: 48_213, done: Math.round((p.done / p.total) * 48_213) } : p;
        onProgress(shown);
        const step = await Promise.race([sleep(p.stage === "analyzer" ? 90 : 12), stopped]);
        if (step === "cancelled") throw err("cancelled");
        if (hold && p.stage === "analyzer" && p.done === Number(hold)) {
          await stopped;
          throw err("cancelled");
        }
      }
      cancel = null;
      const code = knobs.scanerror;
      if (code) throw err(code);
      projects = allProjects;
      if (knobs.empty) {
        return r({ ...base, findings: [], status: "empty", scorecard: { overall: null, grade: null, categories: [] }, score: 0, grade: "—", files_scanned: 0, counts: { critical: 0, high: 0, medium: 0, low: 0, info: 0 } });
      }
      const shown = fixed ? afterFix : base;
      return r(fetched ? { ...shown, project_name: fetched } : shown);
    }
    case "cancel_scan":
      cancel?.();
      cancel = null;
      return r(undefined);
    case "list_history":
      return r(history.map((h) => h.summary));
    case "load_scan": {
      const h = history.find((x) => x.summary.id === args.scanId) ?? history[0];
      const loaded: Loaded = { report: h.report, verified: h.verified, backup_id: h.rule_id ? "1795826026410-0001" : null, undone: h.summary.kind === "undo", rule_id: h.rule_id };
      return r(loaded);
    }
    case "fix_preview": {
      await sleep(400);
      const p = f.previews[args.ruleId as string];
      if (!p) throw { en: "No recorded preview for this rule.", pt: "Sem prévia gravada para esta regra.", code: "other" };
      return r({ conflicts: [], ...p });
    }
    case "fix_apply":
      await sleep(600);
      fixed = true;
      return r({ ...f.fix, report: afterFix });
    case "fix_all_preview":
    case "fix_all_apply": {
      // The recorded plan, cut to the rules kept; the score is the formula on
      // the findings those rules leave, like the engine's re-scan.
      await sleep(cmd === "fix_all_apply" ? 600 : 300);
      const kept = (args.rules as string[] | null) ?? f.fix_all.rules;
      const from = fixed ? afterFix : base;
      const left = from.findings.filter((x) => !kept.includes(x.rule_id));
      const patches = f.fix_all.patches.filter((p) => p.rules.some((id) => kept.includes(id)));
      const preview: FixAllPreview = {
        ...f.fix_all,
        token: patches.length ? `${kept.length.toString(16).padStart(2, "0")}${f.fix_all.token.slice(2)}` : "",
        rules: f.fix_all.rules.filter((id) => kept.includes(id)),
        patches,
        notes: f.fix_all.notes.filter((n) => kept.includes(n.rule_id)),
        before: computeScorecard(from.findings, false, RAN),
        predicted: computeScorecard(left, false, RAN),
        closes: from.findings.length - left.length,
        manual: left.length,
        ready: patches.length > 0,
      };
      if (cmd === "fix_all_preview") return r(preview);
      if (args.token !== preview.token) throw { en: "The project changed since you reviewed this fix.", pt: "O projeto mudou desde que você revisou esta correção.", code: "stale-plan" };
      const report = v2({ ...from, findings: left, scorecard: undefined, scan_id: `${from.scan_id}-all`, scanned_at: from.scanned_at + 60_000, kind: "fix" });
      const verified = from.findings.filter((x) => kept.includes(x.rule_id)).map((x) => x.fingerprint);
      return r({ report, rule_id: preview.rules.join(","), backup_id: "1795826026410-0002", verified, still_open: [], checks: [], files: patches.map((p) => p.file) } satisfies FixResult);
    }
    case "github_status":
      return r(ghStatus());
    case "github_connect":
      await sleep(200);
      return r({ user_code: "WDJB-MJHT", verification_uri: "https://github.com/login/device", expires_in: 900 });
    case "github_wait":
      // ?ghauto: the user "types the code" after 1.5 s.
      await new Promise<void>((res, rej) => {
        ghCancel = () => rej({ en: "Connection cancelled.", pt: "Conexão cancelada.", code: "cancelled" });
        if (url.has("ghauto")) setTimeout(res, 1500);
      });
      ghLogin = "ana";
      return r(ghStatus());
    case "github_cancel":
      ghCancel?.();
      ghCancel = null;
      return r(undefined);
    case "github_disconnect":
      ghLogin = null;
      return r(ghStatus());
    case "github_repos":
      await sleep(250);
      return r({ repos: ghRepos, truncated: false, install_url: "https://github.com/apps/lockpick-desktop/installations/new" });
    case "github_open":
      return r(undefined);
    case "github_open_pr":
      await sleep(500);
      return r({ url: "https://github.com/ana/meu-saas/pull/12", number: 12, branch: "lockpick/fix-all" });
    case "github_fetch": {
      // DK5: the recorded project stands in for the downloaded repository.
      await sleep(400);
      const full_name = String(args.fullName).trim().replace(/^(https?:\/\/)?(www\.)?github\.com\//i, "").replace(/\.git$/, "").split("/").slice(0, 2).join("/");
      fetched = full_name;
      return r({ path: f.root, name: full_name, project_id: f.projects[0].id, pending_tx: [], example: false, remote: { full_name, branch: "main", sha: "4f2c1d0e9b8a7f6e5d4c3b2a1908f7e6d5c4b3a2", private: true } });
    }
    case "leak_check": {
      // The recorded project's key: still in .env and in three commits of the history.
      await sleep(300);
      const x = base.findings.find((y) => y.fingerprint === args.fingerprint);
      return r({ provider: x?.leak?.provider ?? null, known: !!x, files: x ? [x.file] : [], history: x ? { commits: 3, blobs: 2, truncated: false } : null });
    }
    case "open_provider":
      return r(undefined);
    case "fix_undo":
      fixed = false;
      return r(base);
    case "tx_recover":
      return r([]);
    case "fix_reveal":
      return r("sk_test_demo_value_only");
    case "backup_status":
    case "history_set_limit":
      return r({ encrypted: true, key_store: knobs.nokeychain ? "file" : "system", keychain_error: knobs.nokeychain ? "Secret Service is not running" : null, retention_days: 30, history_limit: Number(args.limit ?? 500), count: 1, bytes: 2048 });
    case "export_report":
      return r(`~/Documents/lockpick-shop-${args.scanId}.${args.format}`);
    case "print_report":
      window.print();
      return r(undefined);
    case "watch_start": {
      const s: WatchState = { project_id: base.project_id, path: String(args.path), since: Date.now(), last_scan_id: base.scan_id, status: "watching", checked_at: Date.now(), alert: [], alert_total: 0, error: null };
      watched = s;
      watchEmit?.state(s);
      if (knobs.watchalert) setTimeout(() => watched && watchEmit?.state({ ...watched, alert: demoAlert(), alert_total: demoAlert().length }), 1500);
      return r(s);
    }
    case "watch_stop":
      watched = null;
      return r(undefined);
    case "watch_list":
      return r(watched ? [watched] : []);
    case "watch_set_notify":
      watchNotify = args.enabled === true;
      return r(undefined);
    case "watch_get_notify":
      return r(watchNotify);
    case "forget_project":
      projects = projects.filter((p) => p.id !== args.projectId);
      return r({ scans: 2, backups: 1 });
  }
  throw new Error(`unknown command ${cmd}`);
}
