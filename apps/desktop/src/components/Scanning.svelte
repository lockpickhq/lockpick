<script lang="ts">
  import { app, t, startScan } from "../lib/state.svelte";

  const run = $derived(app.run);
  const order = ["reading", "read", "files", "analyzer", "finishing"];
  const at = $derived(run ? order.indexOf(run.stage) : 0);
  const pct = $derived(run && run.total ? Math.round((run.done / run.total) * 100) : 0);

  function bar(p: number, width = 28) {
    const full = Math.round((p / 100) * width);
    return "█".repeat(full) + "░".repeat(width - full);
  }

  // Step state: done, now, or waiting.
  function state(step: number): "done" | "now" | "wait" {
    if (run?.error) return step < at ? "done" : step === at ? "now" : "wait";
    return step < at ? "done" : step === at ? "now" : "wait";
  }
  const sFiles = $derived(at > 2 ? "done" : at >= 1 ? "now" : "wait");
</script>

{#if run}
  <div class="page">
    <header>
      <p class="eyebrow">{t("scan.lead")}</p>
      <h1>{t("scan.title", { name: run.folder.name })}</h1>
    </header>

    <section class="term" aria-live="polite" aria-busy={!run.error}>
      <div class="bar"><span>lockpick</span><span class="path">{run.folder.path}</span></div>
      <div class="out sel">
        <p class="cmd"><span class="d">$</span> lockpick scan {run.folder.path}</p>

        <p class="row {state(0)}">
          <span class="mark">{#if state(0) === "done"}✓{:else}<span class="spin"></span>{/if}</span>
          <span class="lbl">{t("scan.reading")}</span>
          {#if run.files !== null}<span class="d">{t("scan.readingDone", { n: run.files })}</span>{/if}
        </p>

        <p class="row {sFiles}">
          <span class="mark">{#if sFiles === "done"}✓{:else if sFiles === "now"}<span class="spin"></span>{:else}·{/if}</span>
          <span class="lbl">{t("scan.files")}</span>
          {#if run.total}
            <span class="prog" role="progressbar" aria-valuemin={0} aria-valuemax={run.total} aria-valuenow={run.done} aria-label={t("scan.files")}>{bar(pct)}</span>
            <span class="d">{run.done}/{run.total}</span>
          {/if}
        </p>

        <p class="row {at > 3 ? 'done' : at === 3 ? 'now' : 'wait'}">
          <span class="mark">{#if at > 3}✓{:else if at === 3}<span class="spin"></span>{:else}·{/if}</span>
          <span class="lbl">{t("scan.analyzers")}</span>
          {#if run.analyzersTotal}<span class="d">{run.analyzers.length}/{run.analyzersTotal}</span>{/if}
        </p>
        {#each run.analyzers as a (a.rule_id + a.name)}
          <p class="row sub done"><span class="mark">✓</span><span class="lbl">{a.name}</span><span class="d">{a.rule_id}</span></p>
        {/each}

        <p class="row {state(4)}">
          <span class="mark">{#if at === 4 && !run.error}<span class="spin"></span>{:else}·{/if}</span>
          <span class="lbl">{t("scan.finishing")}</span>
        </p>

        {#if run.error}
          <p class="row err"><span class="mark">✗</span><span class="lbl">{t("scan.error")}: {run.error[app.lang]}</span></p>
        {/if}
      </div>
    </section>

    {#if run.error}
      <div class="actions">
        <button class="btn" onclick={() => run && startScan(run.folder)}>{t("home.rescan")}</button>
        <button class="btn ghost" onclick={() => { app.run = null; app.screen = "home"; }}>{t("scan.back")}</button>
      </div>
    {/if}
  </div>
{/if}

<style>
  .page { padding: 56px 64px; overflow: auto; height: 100%; max-width: 1040px; }
  h1 { font: 400 28px/1.15 var(--mono); letter-spacing: -0.03em; margin-top: 12px; }
  .term { margin-top: 28px; border: 1px solid var(--t-line); background: var(--t-bg); color: var(--t-fg); }
  .bar { display: flex; gap: 16px; padding: 10px 14px; border-bottom: 1px solid var(--t-line); background: #141414; font: 400 11.5px/1 var(--mono); color: #8c8c8c; }
  .path { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .out { padding: 18px 18px 22px; font: 400 13px/1.85 var(--mono); }
  .cmd { color: #fff; margin-bottom: 8px; }
  .d { color: var(--t-dim); }
  .row { display: flex; align-items: baseline; gap: 12px; }
  .row.wait { color: #5c5c5c; }
  .row.sub { padding-left: 26px; font-size: 12px; line-height: 1.7; }
  .row.sub .lbl { color: #b8b8b8; }
  .mark { width: 14px; flex: none; }
  .done .mark { color: #5fd75f; }
  .now .mark { color: #fff; }
  .lbl { min-width: 0; }
  .prog { color: #d4d4d4; letter-spacing: -0.5px; }
  .err { color: #ff5f5f; }
  .actions { display: flex; gap: 10px; margin-top: 20px; }
</style>
