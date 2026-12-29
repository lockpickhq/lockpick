<script lang="ts">
  import { api } from "../lib/api";
  import { fmtAgo, fmtDate } from "../lib/i18n";
  import { app, t, fail, showReport } from "../lib/state.svelte";
  import type { ScanSummary } from "../lib/types";
  import { Icon } from "./icons";
  import TrendChart from "./TrendChart.svelte";

  let items = $state<ScanSummary[] | null>(null);
  /** Up to two scans picked for comparing (D5), in the order they were picked. */
  let picked = $state<string[]>([]);
  const pid = $derived(app.folder?.project_id ?? "");

  $effect(() => {
    const id = pid;
    if (!id) return;
    items = null;
    api
      .history(id)
      .then((h) => {
        items = h;
      })
      .catch(fail);
  });

  async function open(s: ScanSummary) {
    try {
      const loaded = await api.load(pid, s.id);
      const latest = items?.[0]?.id === s.id;
      showReport(loaded.report, { historic: !latest, screen: "report" });
      app.fixInfo = loaded.rule_id && loaded.report.kind === "fix"
        ? { rule_id: loaded.rule_id, verified: loaded.verified.length, backup_id: loaded.backup_id, undone: loaded.undone }
        : null;
      if (latest && !app.fixInfo) app.historic = false;
    } catch (e) {
      fail(e);
    }
  }

  // A rule's plain title, not its code; the code only until the titles arrive.
  let titles = $state<Record<string, string>>({});
  $effect(() => {
    api.chatRules(app.lang).then((l) => (titles = Object.fromEntries(l.map((r) => [r.id, r.title]))), () => {});
  });
  const ruleName = (id: string | null | undefined) => (id ? (titles[id] ?? id) : "");

  function kind(s: ScanSummary) {
    if (s.kind === "fix") return t("hist.kind.fix", { rule: ruleName(s.rule_id) });
    if (s.kind === "undo") return t("hist.kind.undo", { rule: ruleName(s.rule_id) });
    if (s.kind === "watch") return t("hist.kind.watch");
    return t("hist.kind.scan");
  }

  function pick(id: string) {
    picked = picked.includes(id) ? picked.filter((x) => x !== id) : [...picked.slice(-1), id];
  }

  function compare() {
    if (picked.length !== 2 || !items) return;
    // Older first, whatever order they were picked in.
    const [a, b] = [...picked].sort((x, y) => items!.findIndex((s) => s.id === y) - items!.findIndex((s) => s.id === x));
    app.compare = { a, b };
    app.screen = "compare";
  }

  const kindIcon = (s: ScanSummary) => (s.kind === "fix" ? "verified" : s.kind === "undo" ? "undo" : s.kind === "watch" ? "rescan" : "report");
</script>

<div class="page">
  <header>
    <p class="eyebrow">{t("hist.title")}</p>
    <h1>{app.folder?.name}</h1>
    <p class="lead">{t("hist.lead", { name: app.folder?.name ?? "" })}</p>
  </header>

  {#if items === null}
    <div class="ph" aria-busy="true" aria-label={t("hist.loading")} role="status">
      <i class="shimmer"></i><i class="shimmer"></i><i class="shimmer"></i>
    </div>
  {:else if items.length === 0}
    <p class="dim">{t("hist.empty")}</p>
  {:else}
    {#if items.length > 1}
      <TrendChart {items} current={app.report?.scan_id ?? null} onpick={open} />
    {/if}

    <div class="listhead">
      <p class="eyebrow">{t("hist.scans", { n: items.length })}</p>
      <div class="cmp">
        <span class="dim small">{picked.length === 2 ? t("hist.pickedTwo") : t("hist.pickTwo", { n: 2 - picked.length })}</span>
        <button class="btn sm" class:ghost={picked.length !== 2} disabled={picked.length !== 2} onclick={compare}>
          <Icon name="compare" />{t("hist.compare")}
        </button>
      </div>
    </div>

    <ul class="list">
      {#each items as s, i (s.id)}
        {@const on = picked.includes(s.id)}
        <li class="enter" style:--i={i} class:cur={app.report?.scan_id === s.id}>
          <label class="pick" title={t("hist.pickOne")}>
            <input type="checkbox" checked={on} onchange={() => pick(s.id)} aria-label={t("hist.pickLabel", { date: fmtDate(app.lang, s.scanned_at) })} />
            <span class="box" aria-hidden="true">{#if on}<Icon name="check" />{/if}</span>
          </label>
          <button class="row" onclick={() => open(s)}>
            <span class="g grade-{s.grade.replace('+', 'p')}">{s.grade}</span>
            <span class="score">{s.score}</span>
            <span class="k">
              <span class="kind" class:fix={s.kind === "fix"} class:undo={s.kind === "undo"}><Icon name={kindIcon(s)} />{kind(s)}</span>
              <span class="when" title={fmtDate(app.lang, s.scanned_at)}>{fmtAgo(app.lang, s.scanned_at)} · {fmtDate(app.lang, s.scanned_at)}</span>
            </span>
            <span class="facts">
              {#if s.kind === "fix" && s.verified}<span class="ok"><Icon name="check" />{t("hist.verified", { n: s.verified })}</span>{/if}
              <span>{t("hist.open", { n: s.open })}</span>
              {#if s.critical}<span class="sev sev-critical">{t("hist.critical", { n: s.critical })}</span>{/if}
              {#if s.high}<span class="sev sev-high">{t("hist.high", { n: s.high })}</span>{/if}
            </span>
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .page { padding: var(--space-6) var(--space-7); overflow: auto; height: 100%; width: 100%; max-width: 1040px; margin: 0 auto; }
  h1, .lead { overflow-wrap: anywhere; }
  h1 { font: var(--weight-strong) var(--text-3xl) / 1.2 var(--sans); letter-spacing: -0.015em; margin-top: 12px; }
  .lead { margin-top: 10px; color: var(--fg-2); }
  .ph { margin-top: 28px; display: flex; flex-direction: column; gap: 10px; }
  .ph i { display: block; height: 44px; }
  .listhead { margin-top: 32px; display: flex; align-items: center; justify-content: space-between; gap: 16px; }
  .cmp { display: flex; align-items: center; gap: 12px; }
  .small { font-size: var(--text-sm); }
  .list { margin-top: 12px; background: var(--bg-1); border: 1px solid var(--line); border-radius: var(--radius-card); overflow: hidden; }
  .list li { display: flex; align-items: stretch; }
  .list li + li { border-top: 1px solid var(--line); }
  .list li.cur { background: var(--bg-2); }
  .pick { display: flex; align-items: center; padding: 0 4px 0 10px; cursor: pointer; position: relative; }
  .pick input { position: absolute; opacity: 0; width: 24px; height: 24px; margin: 0; cursor: pointer; }
  .box { width: 16px; height: 16px; border: 1px solid var(--line-input); border-radius: 4px; display: inline-grid; place-items: center; }
  .box :global(.icon) { width: 12px; height: 12px; }
  .pick:has(input:checked) .box { border-color: var(--key); background: var(--key); color: var(--key-ink); }
  .pick:has(input:focus-visible) .box { outline: var(--focus-ring) solid var(--focus); outline-offset: 2px; }
  .row { flex: 1; min-width: 0; display: flex; align-items: center; gap: 16px; padding: var(--row-y) 10px; transition: background-color var(--duration-fast) var(--ease); }
  .row:hover { background: var(--bg-2); }
  .g { width: 30px; height: 30px; display: grid; place-items: center; border-radius: 8px; background: color-mix(in srgb, currentColor 13%, transparent); font: var(--weight-strong) var(--type-small)/1 var(--sans); flex: none; }
  .score { width: 30px; font: 400 var(--type-small)/1 var(--font-sans); color: var(--fg-2); font-variant-numeric: tabular-nums; }
  .k { display: flex; flex-direction: column; gap: 4px; flex: 1; min-width: 0; }
  .kind { display: inline-flex; align-items: center; gap: 6px; font: var(--weight-medium) var(--type-small)/1.2 var(--sans); }
  .kind :global(.icon) { color: var(--fg-3); }
  .kind.fix, .kind.fix :global(.icon) { color: var(--ok); }
  .kind.undo :global(.icon) { color: var(--sev-medium); }
  .when { font: var(--text-sm) / 1.2 var(--sans); color: var(--fg-3); }
  .facts { display: flex; gap: 14px; font: var(--text-sm) / 1 var(--sans); color: var(--fg-3); flex-wrap: wrap; justify-content: flex-end; }
  .ok { display: inline-flex; align-items: center; gap: 4px; color: var(--ok); }
  @media (max-width: 1099px) {
    .page { padding: var(--space-5); }
  }
  @media (max-width: 640px) {
    .page { padding: var(--space-4); }
    .facts { display: none; }
  }
  @media (min-width: 1600px) and (min-height: 860px) {
    .page { max-width: 1440px; }
    .g { width: 38px; height: 38px; font-size: 16px; }
    .score { width: 40px; }
    .ph i { height: 56px; }
  }
</style>
