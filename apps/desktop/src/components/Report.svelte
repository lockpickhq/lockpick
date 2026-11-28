<script lang="ts">
  import { api } from "../lib/api";
  import { fmtDate, fmtMs, pick, sevLabel } from "../lib/i18n";
  import { app, t, fail, toast, startScan, afterUndo } from "../lib/state.svelte";
  import { buildHtml } from "../lib/export";
  import { SEVERITIES, type Finding, type Report, type Sev } from "../lib/types";
  import FindingDetail from "./FindingDetail.svelte";
  import FixDialog from "./FixDialog.svelte";
  import Grade from "./Grade.svelte";

  let { report }: { report: Report } = $props();

  let filter = $state<Set<Sev>>(new Set());
  let exportOpen = $state(false);
  let fixing = $state<Finding | null>(null);
  let listEl = $state<HTMLElement | null>(null);
  let detailEl = $state<HTMLElement | null>(null);

  // A new finding starts at its top, not where the last one was scrolled.
  $effect(() => {
    void app.selected;
    void report.scan_id;
    detailEl?.scrollTo({ top: 0 });
  });

  const visible = $derived(report.findings.filter((f) => filter.size === 0 || filter.has(f.severity)));
  const resolved = $derived(app.resolved.filter((r) => filter.size === 0 || filter.has(r.finding.severity)));
  const selected = $derived(
    report.findings.find((f) => f.fingerprint === app.selected) ??
      app.resolved.find((r) => r.finding.fingerprint === app.selected)?.finding ??
      null,
  );
  const selectedResolved = $derived(app.resolved.find((r) => r.finding.fingerprint === app.selected) ?? null);

  function toggle(s: Sev) {
    const next = new Set(filter);
    if (next.has(s)) next.delete(s);
    else next.add(s);
    filter = next;
  }

  function select(fp: string) {
    app.selected = fp;
  }

  // Arrow keys move through the list, like an editor's problem panel.
  function onListKey(e: KeyboardEvent) {
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    e.preventDefault();
    const all = [...visible.map((f) => f.fingerprint), ...resolved.map((r) => r.finding.fingerprint)];
    const i = all.indexOf(app.selected ?? "");
    const n = all[Math.max(0, Math.min(all.length - 1, i + (e.key === "ArrowDown" ? 1 : -1)))];
    if (n) {
      app.selected = n;
      listEl?.querySelector<HTMLElement>(`[data-fp="${n}"]`)?.focus();
    }
  }

  async function rescan() {
    if (!app.folder) return;
    await startScan(app.folder);
  }

  async function doExport(kind: "html" | "pdf" | "sarif" | "json") {
    exportOpen = false;
    try {
      if (kind === "pdf") {
        await api.print();
        return;
      }
      const html = kind === "html" ? buildHtml(report, app.lang) : undefined;
      const path = await api.exportReport(report.project_id, report.scan_id, kind, app.lang, html);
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
</script>

<svelte:window onclick={closeMenus} onkeydown={(e) => e.key === "Escape" && (exportOpen = false)} />

<div class="wrap">
  <header class="top">
    <div class="crumb">
      <span class="pname">{report.project_name}</span>
      <span class="ppath" title={report.root}>{report.root}</span>
    </div>
    <div class="acts">
      <button class="btn ghost sm" onclick={rescan} disabled={!app.folder}>↻ {t("report.rescan")}</button>
      <div class="export">
        <button class="btn sm" aria-haspopup="menu" aria-expanded={exportOpen} onclick={() => (exportOpen = !exportOpen)}>
          {t("report.export")} ▾
        </button>
        {#if exportOpen}
          <div class="menu" role="menu">
            <button role="menuitem" onclick={() => doExport("html")}>{t("report.exportHtml")}<span>.html</span></button>
            <button role="menuitem" onclick={() => doExport("pdf")}>{t("report.exportPdf")}<span>.pdf</span></button>
            <button role="menuitem" onclick={() => doExport("sarif")}>{t("report.exportSarif")}<span>.sarif</span></button>
            <button role="menuitem" onclick={() => doExport("json")}>{t("report.exportJson")}<span>.json</span></button>
          </div>
        {/if}
      </div>
    </div>
  </header>

  <section class="summary">
    <Grade grade={report.grade} score={report.score} />
    <div class="sum-txt">
      <p class="eyebrow">{t("report.title")} · {t("report.when", { date: fmtDate(app.lang, report.scanned_at) })}</p>
      <p class="headline">
        {#if report.findings.length}
          {t("report.summary", { n: report.findings.length, files: report.files_scanned, ms: fmtMs(app.lang, report.duration_ms) })}
        {:else}
          {t("report.clean", { rules: report.rules_run })}
        {/if}
      </p>
      <div class="chips" role="group" aria-label={t("report.filter")}>
        <button class="chip" aria-pressed={filter.size === 0} onclick={() => (filter = new Set())}>{t("report.all")} <b>{report.findings.length}</b></button>
        {#each SEVERITIES as s (s)}
          {#if report.counts[s] > 0 || s !== "info"}
            <button class="chip sev-{s}" aria-pressed={filter.has(s)} disabled={report.counts[s] === 0} onclick={() => toggle(s)}>
              <span class="dot" aria-hidden="true"></span>{sevLabel(app.lang, s)} <b>{report.counts[s]}</b>
            </button>
          {/if}
        {/each}
        {#if app.resolved.length}
          <span class="tag ok">✓ {t("report.fixedCount", { n: app.resolved.length })}</span>
        {/if}
      </div>
    </div>
  </section>

  {#if app.historic || app.fixInfo}
    <div class="banner" class:ok={app.fixInfo && !app.fixInfo.undone}>
      {#if app.fixInfo}
        <span>
          {app.fixInfo.undone
            ? t("report.undoneBanner", { rule: app.fixInfo.rule_id })
            : t("report.fixBanner", { rule: app.fixInfo.rule_id, n: app.fixInfo.verified })}
        </span>
        {#if !app.fixInfo.undone && app.fixInfo.backup_id}
          <button class="btn ghost sm" onclick={undoLoaded}>{t("fix.undo")}</button>
        {/if}
      {:else}
        <span>{t("report.historic", { date: fmtDate(app.lang, report.scanned_at) })}</span>
      {/if}
    </div>
  {/if}

  {#if report.findings.length === 0 && app.resolved.length === 0}
    <div class="clean">
      <p class="big">✓ {t("report.clean", { rules: report.rules_run })}</p>
      <p>{t("report.cleanNote")}</p>
    </div>
  {:else}
    <div class="split">
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
      <ul class="list" bind:this={listEl} onkeydown={onListKey} aria-label={t("report.title")}>
        {#each visible as f (f.fingerprint)}
          <li>
            <button class="item" class:on={app.selected === f.fingerprint} data-fp={f.fingerprint} aria-current={app.selected === f.fingerprint} onclick={() => select(f.fingerprint)}>
              <span class="sevcol sev-{f.severity}"><span class="dot" aria-hidden="true"></span><span class="sr">{sevLabel(app.lang, f.severity)}</span></span>
              <span class="it">
                <span class="ititle">{pick(app.lang, f.title)}</span>
                <span class="iloc">{f.file}:{f.line}</span>
              </span>
              {#if f.autofix}<span class="tag fx" title={t("report.fixable")}>fix</span>{/if}
            </button>
          </li>
        {:else}
          <li class="none">{t("report.none")}</li>
        {/each}
        {#if resolved.length}
          <li class="sep eyebrow">✓ {t("report.fixed")}</li>
          {#each resolved as r (r.finding.fingerprint)}
            <li>
              <button class="item done" class:on={app.selected === r.finding.fingerprint} data-fp={r.finding.fingerprint} onclick={() => select(r.finding.fingerprint)}>
                <span class="sevcol ok-mark" aria-hidden="true">✓</span>
                <span class="it">
                  <span class="ititle">{pick(app.lang, r.finding.title)}</span>
                  <span class="iloc">{r.finding.file}:{r.finding.line}</span>
                </span>
              </button>
            </li>
          {/each}
        {/if}
      </ul>

      <div class="detail" bind:this={detailEl}>
        {#if selected}
          {#key selected.fingerprint}
            <FindingDetail finding={selected} resolved={selectedResolved} onfix={(f) => (fixing = f)} />
          {/key}
        {:else}
          <p class="pick">{t("f.select")}</p>
        {/if}
      </div>
    </div>
  {/if}
</div>

{#if fixing && app.folder}
  <FixDialog finding={fixing} folder={app.folder} findings={report.findings} onclose={() => (fixing = null)} />
{/if}

<style>
  .wrap { display: flex; flex-direction: column; height: 100%; min-height: 0; }
  .top { height: 52px; flex: none; display: flex; align-items: center; justify-content: space-between; gap: 16px; padding: 0 20px; border-bottom: 1px solid var(--line); }
  .crumb { display: flex; align-items: baseline; gap: 12px; min-width: 0; }
  .pname { font: 500 14px/1 var(--mono); }
  .ppath { font: 400 12px/1 var(--mono); color: var(--fg-3); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .acts { display: flex; gap: 8px; flex: none; }
  .export { position: relative; }
  .menu { position: absolute; right: 0; top: calc(100% + 6px); z-index: 20; min-width: 260px; background: var(--bg-2); border: 1px solid var(--line-2); padding: 4px; box-shadow: 0 12px 40px rgba(0, 0, 0, 0.3); }
  .menu button { width: 100%; display: flex; justify-content: space-between; gap: 16px; padding: 9px 10px; font-size: 13px; }
  .menu button:hover, .menu button:focus-visible { background: var(--bg-3); }
  .menu span { font: 400 11.5px/1.6 var(--mono); color: var(--fg-3); }

  .summary { flex: none; display: flex; gap: 24px; align-items: center; padding: 20px; border-bottom: 1px solid var(--line); }
  .sum-txt { min-width: 0; }
  .headline { font: 400 19px/1.3 var(--mono); letter-spacing: -0.02em; margin-top: 8px; }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 14px; align-items: center; }
  .chip { display: inline-flex; align-items: center; gap: 7px; height: 26px; padding: 0 9px; border: 1px solid var(--line-2); font: 400 12px/1 var(--mono); color: var(--fg-2); }
  .chip b { font-weight: 500; color: var(--fg); }
  .chip:hover:not(:disabled) { border-color: var(--fg-3); }
  .chip:disabled { opacity: 0.4; }
  .chip[aria-pressed="true"] { border-color: var(--fg); color: var(--fg); background: var(--bg-2); }

  .banner { flex: none; display: flex; align-items: center; justify-content: space-between; gap: 16px; padding: 10px 20px; border-bottom: 1px solid var(--line); background: var(--bg-1); font: 400 12.5px/1.4 var(--mono); color: var(--fg-2); }
  .banner.ok { color: var(--ok); background: var(--ok-bg); }

  .split { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(300px, 400px) minmax(0, 1fr); }
  .list { overflow: auto; border-right: 1px solid var(--line); padding: 6px 0; }
  .item { width: 100%; display: flex; align-items: flex-start; gap: 10px; padding: 10px 14px 10px 12px; border-left: 2px solid transparent; }
  .item:hover { background: var(--bg-1); }
  .item.on { background: var(--bg-2); border-left-color: var(--fg); }
  .sevcol { width: 12px; padding-top: 5px; flex: none; display: flex; justify-content: center; }
  .it { min-width: 0; flex: 1; display: flex; flex-direction: column; gap: 3px; }
  .ititle { font-size: 13px; line-height: 1.35; }
  .iloc { font: 400 11.5px/1.3 var(--mono); color: var(--fg-3); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .fx { padding: 3px 5px; font-size: 10.5px; margin-top: 1px; }
  .done .ititle { color: var(--fg-3); text-decoration: line-through; text-decoration-color: var(--line-2); }
  .ok-mark { color: var(--ok); font: 500 12px/1 var(--mono); padding-top: 3px; }
  .sep { padding: 18px 14px 8px; color: var(--ok); }
  .none { padding: 16px; color: var(--fg-3); font-size: 13px; }

  .detail { overflow: auto; min-width: 0; }
  .pick { padding: 32px; color: var(--fg-3); }
  .clean { padding: 48px 32px; }
  .big { font: 400 20px/1.3 var(--mono); color: var(--ok); }
  .clean p:last-child { margin-top: 10px; color: var(--fg-2); max-width: 60ch; }
</style>
