<script lang="ts">
  // The leaked key assistant (DK10): which provider the key is, how to rotate
  // it there step by step, and whether the value is still in the project's
  // files and in its git history. The value stays in Rust: the page sees file
  // names and counts.
  import { api } from "../lib/api";
  import { pick } from "../lib/i18n";
  import { hostOf, provider } from "../lib/leak";
  import { app, fail, t } from "../lib/state.svelte";
  import type { Finding, LeakCheck } from "../lib/types";
  import { Icon } from "./icons";

  let { finding: f, path }: { finding: Finding; path: string } = $props();

  let check = $state<LeakCheck | null>(null);
  let checking = $state(false);
  let checkedFor = $state("");

  // A new finding forgets the previous check.
  $effect(() => {
    if (checkedFor && checkedFor !== f.fingerprint) {
      check = null;
      checkedFor = "";
    }
  });

  const p = $derived(provider(check?.provider ?? f.leak?.provider));

  async function run() {
    checking = true;
    try {
      check = await api.leakCheck(path, f.fingerprint);
      checkedFor = f.fingerprint;
    } catch (e) {
      fail(e);
    } finally {
      checking = false;
    }
  }

  async function open() {
    if (!p) return;
    try {
      await api.openProvider(p.id);
    } catch (e) {
      fail(e);
    }
  }
</script>

<section class="leak" aria-labelledby="leak-h">
  <h3 id="leak-h"><Icon name="key" />{t("leak.title")}</h3>
  <p class="lead">{t("leak.lead")}</p>

  {#if p}
    <ol class="steps sel" aria-label={t("leak.stepsOf", { provider: p.name })}>
      {#each p.steps as s, i (i)}<li>{pick(app.lang, s)}</li>{/each}
    </ol>
    <div class="row">
      <button class="btn ghost" onclick={open}><Icon name="external" />{t("leak.open", { provider: p.name })}</button>
      <span class="dim mono small">{hostOf(p)}</span>
    </div>
  {:else}
    <ol class="steps sel" aria-label={t("leak.stepsGeneric")}>
      <li>{t("leak.generic1")}</li>
      <li>{t("leak.generic2")}</li>
      <li>{t("leak.generic3")}</li>
    </ol>
  {/if}

  <div class="check">
    <div class="row">
      <button class="btn ghost" onclick={run} disabled={checking} aria-describedby="leak-check-d">
        <Icon name="rescan" />{checking ? t("leak.checking") : check ? t("leak.again") : t("leak.check")}
      </button>
      <span class="dim small" id="leak-check-d">{t("leak.checkBody")}</span>
    </div>
    <div class="result" role="status" aria-live="polite">
      {#if check && !check.known}
        <p class="dim">{t("leak.unknown")}</p>
      {:else if check}
        <ul class="facts">
          {#if check.files.length}
            <li class="bad"><Icon name="warning" />{t("leak.inFiles", { n: check.files.length })}</li>
          {:else}
            <li class="good"><Icon name="check" />{t("leak.noFiles")}</li>
          {/if}
          {#if check.history === null}
            <li class="dim"><Icon name="info" />{t("leak.noGit")}</li>
          {:else if check.history.commits > 0 || check.history.blobs > 0}
            <li class="bad"><Icon name="warning" />{check.history.commits > 0 ? t("leak.inHistory", { n: check.history.commits }) : t("leak.inObjects")}{check.history.truncated ? ` ${t("leak.truncated")}` : ""}</li>
          {:else}
            <li class="good"><Icon name="check" />{t("leak.noHistory")}</li>
          {/if}
        </ul>
        {#if check.files.length}
          <ul class="files mono sel">{#each check.files as file (file)}<li>{file}</li>{/each}</ul>
        {/if}
        {#if check.history && (check.history.commits > 0 || check.history.blobs > 0)}
          <p class="note">{t("leak.historyNote")}</p>
        {/if}
      {/if}
    </div>
  </div>
</section>

<style>
  .leak { margin-top: var(--space-5); border: 1px solid color-mix(in srgb, var(--sev-critical) 30%, var(--line)); border-radius: var(--radius-card); padding: var(--space-4) var(--space-5); background: var(--bg-1); }
  h3 { display: flex; align-items: center; gap: 8px; font: var(--weight-medium) var(--text-md) / 1 var(--sans); color: var(--fg); margin-bottom: 10px; }
  h3 :global(.icon) { color: var(--sev-critical); }
  .lead { font-size: 14px; line-height: 1.6; max-width: 70ch; color: var(--fg); }
  .steps { margin-top: 12px; padding-left: 20px; display: flex; flex-direction: column; gap: 6px; font-size: 14px; line-height: 1.6; max-width: 70ch; }
  .steps li::marker { font-family: var(--font-sans); color: var(--fg-3); font-size: 12px; font-variant-numeric: tabular-nums; }
  .row { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; margin-top: 14px; }
  .check { margin-top: 16px; padding-top: 14px; border-top: 1px solid var(--line); }
  .check .row { margin-top: 0; }
  .small { font-size: var(--text-sm); }
  .result:empty { display: none; }
  .result { margin-top: 12px; }
  .facts { display: flex; flex-direction: column; gap: 6px; font-size: var(--text-md); }
  .facts li { display: flex; align-items: center; gap: 8px; }
  .bad { color: var(--sev-critical); }
  .good { color: var(--ok); }
  .files { margin-top: 8px; font-size: var(--text-sm); color: var(--fg-2); display: flex; flex-direction: column; gap: 2px; word-break: break-all; }
  .note { margin-top: 10px; font-size: var(--text-sm); line-height: 1.55; color: var(--fg-2); max-width: 70ch; }
</style>
