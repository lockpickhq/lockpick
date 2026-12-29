<script lang="ts">
  import { api, asError } from "../lib/api";
  import { edgeFor, known, type Action } from "../lib/edge";
  import { fmtNum, type PlainKey } from "../lib/i18n";
  import { app, t, go, startScan, cancelScan, openExample, fail, HUGE_PROJECT } from "../lib/state.svelte";
  import EmptyState from "./EmptyState.svelte";
  import { Icon } from "./icons";

  const run = $derived(app.run);
  const order = ["reading", "read", "files", "analyzer", "finishing"];
  const at = $derived(run ? order.indexOf(run.stage) : 0);
  const pct = $derived(run && run.total ? Math.round((run.done / run.total) * 100) : 0);
  const huge = $derived(!!run && (run.files ?? run.total) > HUGE_PROJECT);
  const edge = $derived(run?.error ? edgeFor(app.lang, run.error) : null);
  const step = (i: number): "done" | "now" | "wait" => (i < at ? "done" : i === at ? "now" : "wait");
  const sFiles = $derived(at > 2 ? "done" : at >= 1 ? "now" : "wait");

  // What a screen reader hears: one sentence per stage, not every file (D9).
  const spoken = $derived.by(() => {
    if (!run) return "";
    if (run.error) return "";
    if (run.cancelling) return t("scan.cancelling");
    if (at >= 4) return t("scan.finishing");
    if (at === 3) return t("scan.analyzers");
    if (at >= 1) return run.files !== null ? t("scan.readingDone", { n: run.files }) : t("scan.files");
    return t("scan.reading");
  });

  /** The engine's check in plain words; a new one shows its own name until it gets a sentence. */
  function checkName(name: string): string {
    const key = `scan.an.${name}` as PlainKey;
    const text = t(key);
    return !text || text === key ? name : text;
  }

  async function act(a: Action) {
    if (!run) return;
    if (a === "retry") return startScan(run.folder);
    if (a === "back") {
      app.run = null;
      app.screen = app.report ? "report" : "home";
      return;
    }
    if (a === "example") return openExample();
    if (a === "settings") {
      app.run = null;
      return go("settings");
    }
    if (a === "copy") {
      try {
        await navigator.clipboard.writeText(`${run.folder.path}\n${run.error?.en ?? ""}${run.error?.detail ? `\n${run.error.detail}` : ""}`);
      } catch {
        /* clipboard unavailable */
      }
      return;
    }
    if (a === "recover") {
      try {
        await api.txRecover(run.folder.path, app.lang);
        return startScan(run.folder);
      } catch (e) {
        run.error = asError(e);
      }
      return;
    }
    if (a === "choose") {
      try {
        const f = await api.pickFolder();
        if (f) await startScan(f);
      } catch (e) {
        fail(e);
      }
    }
  }

  const label: Record<Action, () => string> = {
    retry: () => t("edge.retry"),
    choose: () => t("edge.chooseOther"),
    example: () => t("edge.example"),
    back: () => t("scan.back"),
    copy: () => t("edge.copy"),
    recover: () => t("edge.recover"),
    settings: () => t("edge.settings"),
  };
  const icon: Record<Action, "rescan" | "folder" | "chevron-right" | "copy" | "undo" | "report" | "settings"> = {
    retry: "rescan",
    choose: "folder",
    example: "report",
    back: "chevron-right",
    copy: "copy",
    recover: "undo",
    settings: "settings",
  };

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape" && run && !run.error && !app.palette && !app.shortcuts) {
      e.preventDefault();
      cancelScan();
    }
  }
</script>

<svelte:window onkeydown={onKey} />

{#if run}
  <div class="page" class:edge={!!run.error}>
    {#if run.error && edge}
      <EmptyState live icon={edge.icon} tone={edge.tone} code={known(run.error.code) === "other" ? run.error.code ?? "error" : undefined} title={edge.title} body={edge.body} detail={[run.folder.path, known(run.error.code) === "other" ? run.error[app.lang] : null, run.error.detail ?? null].filter(Boolean).join("\n")}>
        {#snippet actions()}
          {#each edge.actions as a, i (a)}
            <button class="btn" class:ghost={i > 0} class:back={a === "back"} onclick={() => act(a)}><Icon name={icon[a]} />{label[a]()}</button>
          {/each}
        {/snippet}
      </EmptyState>
    {:else}
      <header>
        <h1>{t("scan.title", { name: run.folder.name })}</h1>
        <p class="lead">{t("scan.lead")}</p>
      </header>

      <p class="sr" role="status" aria-live="polite">{spoken}</p>

      {#if huge}
        <div class="huge fade-in">
          <Icon name="warning" />
          <p>
            <b>{t("scan.huge", { n: run.files ?? run.total })}</b>
            {t("scan.hugeNote")}
          </p>
        </div>
      {/if}

      <section class="term" aria-busy="true" aria-label={t("scan.progress")}>
        <p class="where mono">{run.folder.path}</p>
        <div class="out sel">

          <p class="row {step(0)}">
            <span class="mark">{#if step(0) === "done"}<Icon name="check" />{:else}<span class="spin"></span>{/if}</span>
            <span class="lbl">{t("scan.reading")}</span>
            {#if run.files !== null}<span class="d">{t("scan.readingDone", { n: run.files })}</span>{/if}
          </p>

          <p class="row {sFiles}">
            <span class="mark">{#if sFiles === "done"}<Icon name="check" />{:else if sFiles === "now"}<span class="spin"></span>{:else}·{/if}</span>
            <span class="lbl">{t("scan.files")}</span>
            {#if run.total}
              <span class="prog" role="progressbar" aria-valuemin={0} aria-valuemax={run.total} aria-valuenow={run.done} aria-label={t("scan.files")}>
                <span class:shimmer={sFiles === "now"} style:width="{pct}%"></span>
              </span>
              <span class="d num">{fmtNum(app.lang, run.done)}/{fmtNum(app.lang, run.total)}</span>
            {/if}
          </p>

          <p class="row {at > 3 ? 'done' : at === 3 ? 'now' : 'wait'}">
            <span class="mark">{#if at > 3}<Icon name="check" />{:else if at === 3}<span class="spin"></span>{:else}·{/if}</span>
            <span class="lbl">{t("scan.analyzers")}</span>
            {#if run.analyzersTotal}<span class="d">{run.analyzers.length}/{run.analyzersTotal}</span>{/if}
          </p>
          {#each run.analyzers as a (a.rule_id + a.name)}
            <p class="row sub done" title="{a.name} · {a.rule_id}"><span class="mark"><Icon name="check" /></span><span class="lbl">{checkName(a.name)}</span></p>
          {/each}

          <p class="row {step(4)}">
            <span class="mark">{#if at === 4}<span class="spin"></span>{:else}·{/if}</span>
            <span class="lbl">{t("scan.finishing")}</span>
          </p>
        </div>
      </section>

      <div class="actions">
        <button class="btn ghost" onclick={cancelScan} disabled={run.cancelling}>
          {#if run.cancelling}<span class="spin"></span>{t("scan.cancelling")}{:else}<Icon name="close" />{t("scan.cancel")}{/if}
        </button>
        <span class="dim small"><kbd>Esc</kbd> {t("scan.cancelHint")}</span>
      </div>
    {/if}
  </div>
{/if}

<style>
  .page { padding: var(--space-7) var(--space-7); overflow: auto; height: 100%; max-width: 860px; margin: 0 auto; width: 100%; }
  .back :global(.icon) { transform: scaleX(-1); }
  .page.edge { display: flex; flex-direction: column; justify-content: center; align-items: center; }
  h1 { font: var(--weight-strong) var(--text-4xl) / 1.2 var(--sans); letter-spacing: -0.02em; overflow-wrap: anywhere; }
  .lead { margin-top: var(--space-1); color: var(--fg-2); }
  .huge { margin-top: 20px; display: flex; gap: 12px; align-items: flex-start; padding: 12px 14px; border-radius: 10px; background: var(--bg-2); color: var(--sev-medium); }
  .huge p { color: var(--fg-2); font-size: var(--text-md); }
  .huge b { color: var(--fg); font-weight: var(--weight-medium); }
  .term { margin-top: var(--space-5); border-block: 1px solid var(--line); padding: var(--space-4) 0; }
  .where { font-size: var(--text-xs); color: var(--fg-3); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; padding-bottom: var(--space-3); margin-bottom: var(--space-3); border-bottom: 1px solid var(--line); }
  .out { font: var(--type-body) / 1.9 var(--sans); }
  .d { color: var(--fg-3); font-size: var(--text-sm); }
  .row { display: flex; align-items: center; gap: 12px; }
  .row.wait { color: var(--fg-3); }
  .row.sub { padding-left: 26px; font-size: var(--text-md); line-height: 1.7; }
  .row.sub .lbl { color: var(--fg-2); }
  .mark { width: 16px; flex: none; display: inline-flex; justify-content: center; color: var(--fg-3); }
  .done .mark { color: var(--ok); }
  .now .mark { color: var(--fg); }
  .lbl { min-width: 0; }
  .prog { width: 180px; height: 6px; border-radius: 3px; overflow: hidden; background: var(--bg-3); display: inline-block; flex: none; }
  .prog > span { display: block; height: 100%; border-radius: 3px; background: var(--fg-2); transition: width var(--duration) var(--ease); }
  .actions { display: flex; align-items: center; gap: 14px; margin-top: 20px; }
  .small { font-size: var(--text-sm); display: inline-flex; align-items: center; gap: 6px; }
  @media (max-width: 1099px) {
    .page { padding: var(--space-5); }
  }
  @media (max-width: 640px) {
    .page { padding: var(--space-4); }
    .prog { width: 96px; }
  }
  @media (forced-colors: active) {
    .prog { forced-color-adjust: none; background: Canvas; border: 1px solid CanvasText; }
    .prog > span { forced-color-adjust: none; background: CanvasText; }
  }
</style>
