<script lang="ts">
  import { api } from "../lib/api";
  import { applyFilters, group } from "../lib/groups";
  import { fmtDate, fmtMs } from "../lib/i18n";
  import { scorecardOf } from "../lib/score";
  import { keyLabel } from "../lib/commands";
  import { app, t, fail, toast, rescan, afterUndo, go } from "../lib/state.svelte";
  import type { Finding, Report } from "../lib/types";
  import EmptyState from "./EmptyState.svelte";
  import FilterBar from "./FilterBar.svelte";
  import FindingDetail from "./FindingDetail.svelte";
  import FixDialog from "./FixDialog.svelte";
  import Grade from "./Grade.svelte";
  import GroupList from "./GroupList.svelte";
  import { Icon } from "./icons";
  import ScorePanel from "./ScorePanel.svelte";
  import Skipped from "./Skipped.svelte";
  import WatchAlert from "./WatchAlert.svelte";
  import WatchToggle from "./WatchToggle.svelte";

  let { report, narrow }: { report: Report; narrow: boolean } = $props();

  let exportOpen = $state(false);
  let fixing = $state<Finding | null>(null);
  let detailEl = $state<HTMLElement | null>(null);
  let list = $state<ReturnType<typeof GroupList> | null>(null);

  const previous = $derived(app.baseline && app.baseline.project_id === report.project_id ? new Set(app.baseline.findings.map((f) => f.fingerprint)) : null);
  const all = $derived(group(report.findings, previous));
  const visible = $derived(applyFilters(all, app.filters, app.lang, previous));
  const resolved = $derived(app.resolved);
  const card = $derived(scorecardOf(report));
  const empty = $derived(report.status === "empty");

  const selectedGroup = $derived(all.find((g) => g.rule_id === app.selected) ?? null);
  const selectedResolved = $derived(app.resolved.find((r) => r.finding.fingerprint === app.place) ?? null);
  const selected = $derived(
    selectedResolved?.finding ??
      report.findings.find((f) => f.fingerprint === app.place) ??
      selectedGroup?.findings[0] ??
      null,
  );

  // A new finding starts at its top, not where the last one was scrolled.
  $effect(() => {
    void app.place;
    void report.scan_id;
    detailEl?.scrollTo({ top: 0 });
  });

  // Keep the selection on something the filters show.
  $effect(() => {
    if (!visible.length || selectedResolved) return;
    if (!visible.some((g) => g.rule_id === app.selected)) {
      app.selected = visible[0].rule_id;
      app.place = visible[0].findings[0].fingerprint;
    }
  });

  // F key and the palette ask for a fix through app.fixRequest.
  let seenFix = app.fixRequest;
  $effect(() => {
    if (app.fixRequest === seenFix) return;
    seenFix = app.fixRequest;
    if (selected?.autofix && !selectedResolved && app.folder) fixing = selected;
  });

  function openDetail() {
    if (narrow) {
      app.detailOpen = true;
      queueMicrotask(() => detailEl?.querySelector<HTMLElement>(".close-detail")?.focus());
    } else {
      detailEl?.focus({ preventScroll: true });
    }
  }

  function closeDetail() {
    app.detailOpen = false;
    queueMicrotask(() => document.querySelector<HTMLElement>(".groups .row.on")?.focus());
  }

  async function doExport(kind: "html" | "pdf" | "sarif" | "json" | "print") {
    exportOpen = false;
    try {
      if (kind === "print") {
        await api.print();
        return;
      }
      const path = await api.exportReport(report.project_id, report.scan_id, kind, app.lang);
      if (path) toast(t("report.saved", { path }));
    } catch (e) {
      fail(e);
    }
  }

  async function undoLoaded() {
    if (!app.fixInfo?.backup_id) return;
    try {
      const r = await api.fixUndo(app.fixInfo.backup_id);
      afterUndo(r, app.fixInfo.backup_id);
      toast(t("fix.undone"));
    } catch (e) {
      fail(e);
    }
  }

  function closeMenus(e: MouseEvent) {
    if (exportOpen && !(e.target as HTMLElement).closest(".export")) exportOpen = false;
  }
  function onWinKey(e: KeyboardEvent) {
    if (e.key !== "Escape") return;
    if (exportOpen) exportOpen = false;
    else if (narrow && app.detailOpen && !fixing && !app.palette && !app.shortcuts) closeDetail();
  }

  export function move(d: number) {
    list?.move(d);
  }
</script>

<svelte:window onclick={closeMenus} onkeydown={onWinKey} />

<div class="wrap">
  <header class="top">
    <div class="crumb">
      <span class="pname">{report.project_name}</span>
      {#if app.folder?.example}<span class="tag">{t("report.example")}</span>{/if}
      <span class="ppath" title={report.root}>{report.root}</span>
    </div>
    <div class="acts">
      {#if app.folder && app.folder.project_id === report.project_id && !app.folder.remote}<WatchToggle folder={app.folder} />{/if}
      <button class="btn ghost sm" onclick={rescan} disabled={!app.folder} title="{keyLabel('Mod')} R">
        <Icon name="rescan" /><span class="lbl">{t("report.rescan")}</span>
      </button>
      <div class="export">
        <button class="btn sm" aria-haspopup="menu" aria-expanded={exportOpen} onclick={() => (exportOpen = !exportOpen)}>
          <Icon name="export" /><span class="lbl">{t("report.export")}</span><Icon name="chevron-down" />
        </button>
        {#if exportOpen}
          <div class="menu fade-in" role="menu">
            <button role="menuitem" onclick={() => doExport("html")}>{t("report.exportHtml")}<span>.html</span></button>
            <button role="menuitem" onclick={() => doExport("pdf")}>{t("report.exportPdf")}<span>.pdf</span></button>
            <button role="menuitem" onclick={() => doExport("sarif")}>{t("report.exportSarif")}<span>.sarif</span></button>
            <button role="menuitem" onclick={() => doExport("json")}>{t("report.exportJson")}<span>.json</span></button>
            <button role="menuitem" onclick={() => doExport("print")}>{t("report.print")}</button>
          </div>
        {/if}
      </div>
    </div>
  </header>

  {#if empty}
    <div class="center">
      <EmptyState icon="info" code={'status: "empty"'} title={t("edge.notProject.title")} body={t("edge.notProject.body")} detail={report.root}>
        {#snippet actions()}
          <button class="btn" onclick={() => go("home")}><Icon name="folder" />{t("edge.chooseOther")}</button>
        {/snippet}
      </EmptyState>
    </div>
  {:else}
    <section class="summary">
      <div class="overall">
        <Grade grade={card.grade} score={card.overall} />
        <div class="sum-txt">
          <p class="eyebrow">{t("report.title")} · {t("report.when", { date: fmtDate(app.lang, report.scanned_at) })}</p>
          <p class="headline">
            {#if report.findings.length}
              {t("report.problems", { n: all.length })} <span class="dim">·</span> {t("report.places", { n: report.findings.length })}
            {:else}
              {t("report.clean", { rules: report.rules_run })}
            {/if}
          </p>
          <p class="sub">
            {t("report.ranIn", { rules: report.rules_run, files: report.files_scanned, ms: fmtMs(app.lang, report.duration_ms) })}
            {#if app.baseline}· {t("report.vsLast", { date: fmtDate(app.lang, app.baseline.scanned_at) })}{/if}
            {#if app.resolved.length}<span class="okc"><Icon name="verified" />{t("report.fixedCount", { n: app.resolved.length })}</span>{/if}
          </p>
        </div>
      </div>
      <ScorePanel {report} baseline={app.baseline} />
    </section>

    {#if app.historic || app.fixInfo}
      <div class="banner" class:ok={app.fixInfo && !app.fixInfo.undone}>
        {#if app.fixInfo}
          <span class="bt">
            <Icon name={app.fixInfo.undone ? "undo" : "verified"} />
            {app.fixInfo.undone
              ? t("report.undoneBanner", { rule: app.fixInfo.rule_id })
              : t("report.fixBanner", { rule: app.fixInfo.rule_id, n: app.fixInfo.verified })}
          </span>
          {#if !app.fixInfo.undone && app.fixInfo.backup_id}
            <button class="btn ghost sm" onclick={undoLoaded}><Icon name="undo" />{t("fix.undo")}</button>
          {/if}
        {:else}
          <span class="bt"><Icon name="history" />{t("report.historic", { date: fmtDate(app.lang, report.scanned_at) })}</span>
        {/if}
      </div>
    {/if}

    <WatchAlert projectId={report.project_id} {narrow} />

    {#if report.skipped?.length}<Skipped skipped={report.skipped} />{/if}

    {#if report.findings.length === 0 && app.resolved.length === 0}
      <div class="center">
        <EmptyState icon="verified" tone="ok" code={t("edge.clean.code", { rules: report.rules_run })} title={t("edge.clean.title")} body={t("edge.clean.body", { rules: report.rules_run })} />
      </div>
    {:else}
      <FilterBar groups={all} shown={visible.length} places={report.findings.length} hasBaseline={!!previous} />
      <div class="split" class:narrow class:open={narrow && app.detailOpen}>
        <div class="list" id="report-list">
          <GroupList bind:this={list} groups={visible} {resolved} {previous} onopen={openDetail} />
        </div>

        <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
        <div
          class="detail"
          bind:this={detailEl}
          tabindex="-1"
          role="region"
          aria-label={t("report.detail")}
          inert={narrow && !app.detailOpen ? true : undefined}
        >
          {#if narrow}
            <div class="dhead">
              <button class="btn ghost sm close-detail" onclick={closeDetail}><Icon name="chevron-right" />{t("report.backToList")}</button>
              <kbd>Esc</kbd>
            </div>
          {/if}
          {#if selected}
            {#key selected.fingerprint}
              <FindingDetail finding={selected} group={selectedGroup} resolved={selectedResolved} onfix={(f) => (fixing = f)} />
            {/key}
          {:else}
            <p class="pick">{t("f.select")}</p>
          {/if}
        </div>
        {#if narrow && app.detailOpen}
          <button class="scrim fade-in" aria-label={t("report.backToList")} tabindex="-1" onclick={closeDetail}></button>
        {/if}
      </div>
    {/if}
  {/if}
</div>

{#if fixing && app.folder}
  <FixDialog finding={fixing} folder={app.folder} findings={report.findings} onclose={() => (fixing = null)} />
{/if}

<style>
  .wrap { display: flex; flex-direction: column; height: 100%; min-height: 0; position: relative; }
  .top { height: 52px; flex: none; display: flex; align-items: center; justify-content: space-between; gap: 16px; padding: 0 var(--pad-x) 0 20px; border-bottom: 1px solid var(--line); }
  .crumb { display: flex; align-items: center; gap: 10px; min-width: 0; }
  .pname { font: 600 var(--text-lg) / 1 var(--sans); white-space: nowrap; }
  .ppath { font: 400 var(--text-sm) / 1 var(--mono); color: var(--fg-3); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .acts { display: flex; align-items: center; gap: 8px; flex: none; }
  .export { position: relative; }
  .menu { position: absolute; right: 0; top: calc(100% + 6px); z-index: var(--z-overlay); min-width: 260px; background: var(--bg-1); border: 1px solid var(--line-2); padding: 4px; box-shadow: var(--shadow-lg); border-radius: var(--radius-card); }
  .menu button { width: 100%; display: flex; justify-content: space-between; gap: 16px; padding: 9px 10px; font-size: var(--text-md); }
  .menu button:hover, .menu button:focus-visible { background: var(--bg-3); }
  .menu span { font: 400 var(--text-xs) / 1.6 var(--mono); color: var(--fg-3); }

  .summary { flex: none; display: flex; flex-direction: column; gap: var(--space-4); padding: var(--pad-summary) 20px; border-bottom: 1px solid var(--line); }
  .overall { display: flex; gap: 20px; align-items: center; min-width: 0; }
  .sum-txt { min-width: 0; }
  .headline { font: 600 var(--text-2xl) / 1.25 var(--sans); letter-spacing: -0.02em; margin-top: 8px; text-wrap: balance; }
  .sub { margin-top: 8px; font: 400 var(--text-xs) / 1.5 var(--mono); color: var(--fg-3); display: flex; flex-wrap: wrap; gap: 0 6px; align-items: center; }
  .okc { display: inline-flex; align-items: center; gap: 4px; color: var(--ok); margin-left: 6px; }

  .banner { flex: none; display: flex; align-items: center; justify-content: space-between; gap: 16px; padding: 8px 20px; border-bottom: 1px solid var(--line); background: var(--bg-1); font: 400 var(--text-sm) / 1.4 var(--mono); color: var(--fg-2); }
  .banner.ok { color: var(--ok); background: var(--ok-bg); }
  .bt { display: inline-flex; align-items: center; gap: 8px; }

  /* Panes 2 and 3 of the v3 layout: findings at the token width, the detail fills the rest. */
  .split { flex: 1; min-height: 0; display: grid; grid-template-columns: var(--grid-pane-findings) minmax(0, 1fr); position: relative; }
  .list { overflow: auto; border-right: 1px solid var(--line); min-height: 0; }
  .detail { overflow: auto; min-width: 0; min-height: 0; outline: none; }
  .pick { padding: 32px; color: var(--fg-3); }
  .center { flex: 1; min-height: 0; overflow: auto; padding: var(--space-8) var(--space-7); }

  /* D10: below 1100 px the list takes the width and the detail slides in over it. */
  .split.narrow { grid-template-columns: minmax(0, 1fr); position: static; }
  .split.narrow .list { border-right: 0; }
  .split.narrow .detail {
    position: absolute; top: 52px; right: 0; bottom: 0; width: min(680px, 100%); z-index: var(--z-overlay);
    background: var(--bg); border-left: 1px solid var(--line-2); box-shadow: var(--shadow);
    transform: translateX(100%); visibility: hidden;
    transition: transform var(--duration-slow) var(--ease), visibility 0s linear var(--duration-slow);
  }
  .split.narrow.open .detail { transform: none; visibility: visible; transition: transform var(--duration-slow) var(--ease), visibility 0s; }
  .dhead { position: sticky; top: 0; z-index: 1; display: flex; align-items: center; justify-content: space-between; padding: 8px var(--pad-x); background: var(--bg); border-bottom: 1px solid var(--line); }
  .dhead :global(.icon) { transform: scaleX(-1); }
  .scrim { position: absolute; inset: 52px 0 0; z-index: calc(var(--z-overlay) - 1); background: var(--scrim); cursor: default; }

  @media (max-width: 1099px) {
    .lbl { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0); white-space: nowrap; }
  }
</style>
