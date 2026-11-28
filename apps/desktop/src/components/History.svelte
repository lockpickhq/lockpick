<script lang="ts">
  import { api } from "../lib/api";
  import { fmtDate } from "../lib/i18n";
  import { app, t, fail, showReport } from "../lib/state.svelte";
  import type { ScanSummary } from "../lib/types";

  let items = $state<ScanSummary[] | null>(null);
  const pid = $derived(app.folder?.project_id ?? "");

  $effect(() => {
    const id = pid;
    if (!id) return;
    api.history(id).then((h) => (items = h)).catch(fail);
  });

  async function open(s: ScanSummary) {
    try {
      const loaded = await api.load(pid, s.id);
      const latest = items?.[0]?.id === s.id;
      showReport(loaded.report, { historic: !latest });
      app.fixInfo = loaded.rule_id && loaded.report.kind === "fix"
        ? { rule_id: loaded.rule_id, verified: loaded.verified.length, backup_id: loaded.backup_id, undone: loaded.undone }
        : null;
      if (latest && !app.fixInfo) app.historic = false;
    } catch (e) {
      fail(e);
    }
  }

  function kind(s: ScanSummary) {
    if (s.kind === "fix") return t("hist.kind.fix", { rule: s.rule_id ?? "" });
    if (s.kind === "undo") return t("hist.kind.undo", { rule: s.rule_id ?? "" });
    return t("hist.kind.scan");
  }

  // Score trend, oldest to newest, as a small step line.
  const trend = $derived.by(() => {
    const pts = [...(items ?? [])].reverse();
    if (pts.length < 2) return null;
    const w = 320;
    const h = 56;
    const step = w / (pts.length - 1);
    const y = (s: number) => 4 + (h - 8) * (1 - s / 100);
    const d = pts.map((p, i) => `${i ? "L" : "M"}${(i * step).toFixed(1)} ${y(p.score).toFixed(1)}`).join(" ");
    return { d, w, h, last: { x: (pts.length - 1) * step, y: y(pts[pts.length - 1].score) } };
  });
</script>

<div class="page">
  <header>
    <p class="eyebrow">{t("hist.title")}</p>
    <h1>{app.folder?.name}</h1>
    <p class="lead">{t("hist.lead", { name: app.folder?.name ?? "" })}</p>
  </header>

  {#if trend}
    <figure class="trend">
      <figcaption class="eyebrow">{t("hist.trend")}</figcaption>
      <svg viewBox="-4 0 {trend.w + 8} {trend.h}" width={trend.w + 8} height={trend.h} role="img" aria-label={t("hist.trend")}>
        <line x1="0" x2={trend.w} y1={trend.h - 4} y2={trend.h - 4} class="base" />
        <path d={trend.d} class="ln" />
        <rect x={trend.last.x - 3} y={trend.last.y - 3} width="6" height="6" class="pt" />
      </svg>
    </figure>
  {/if}

  {#if items === null}
    <p class="dim"><span class="spin"></span></p>
  {:else if items.length === 0}
    <p class="dim">{t("hist.empty")}</p>
  {:else}
    <ul class="list">
      {#each items as s (s.id)}
        <li>
          <button class="row" class:cur={app.report?.scan_id === s.id} onclick={() => open(s)}>
            <span class="g grade-{s.grade.replace('+', 'p')}">{s.grade}</span>
            <span class="score">{s.score}</span>
            <span class="k">
              <span class="kind" class:fix={s.kind === "fix"}>{kind(s)}</span>
              <span class="when">{fmtDate(app.lang, s.scanned_at)}</span>
            </span>
            <span class="facts">
              {#if s.kind === "fix" && s.verified}<span class="ok">✓ {t("hist.verified", { n: s.verified })}</span>{/if}
              <span>{t("hist.open", { n: s.open })}</span>
              {#if s.critical}<span class="sev sev-critical">{s.critical} {app.lang === "pt" ? "crít." : "crit."}</span>{/if}
              {#if s.high}<span class="sev sev-high">{s.high} {app.lang === "pt" ? "altas" : "high"}</span>{/if}
            </span>
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .page { padding: 48px 56px; overflow: auto; height: 100%; max-width: 1000px; }
  h1 { font: 400 28px/1.15 var(--mono); letter-spacing: -0.03em; margin-top: 12px; }
  .lead { margin-top: 10px; color: var(--fg-2); }
  .trend { margin-top: 28px; }
  .trend svg { display: block; margin-top: 12px; }
  .base { stroke: var(--line-2); stroke-width: 1; }
  .ln { fill: none; stroke: var(--fg); stroke-width: 1.5; }
  .pt { fill: var(--fg); }
  .list { margin-top: 28px; border-top: 1px solid var(--line); }
  .row { width: 100%; display: flex; align-items: center; gap: 16px; padding: 12px 10px; border-bottom: 1px solid var(--line); }
  .row:hover { background: var(--bg-1); }
  .row.cur { background: var(--bg-2); }
  .g { width: 32px; height: 32px; display: grid; place-items: center; border: 1px solid currentColor; font: 500 13px/1 var(--mono); flex: none; }
  .score { width: 30px; font: 400 13px/1 var(--mono); color: var(--fg-2); }
  .k { display: flex; flex-direction: column; gap: 4px; flex: 1; min-width: 0; }
  .kind { font: 500 13px/1.2 var(--mono); }
  .kind.fix { color: var(--ok); }
  .when { font: 400 11.5px/1.2 var(--mono); color: var(--fg-3); }
  .facts { display: flex; gap: 14px; font: 400 12px/1 var(--mono); color: var(--fg-2); }
  .ok { color: var(--ok); }
</style>
