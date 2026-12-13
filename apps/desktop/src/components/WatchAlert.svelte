<script lang="ts">
  // What the folder watch found (D19): the findings the user's last scan did not have,
  // worst first, each one a button to its detail. It goes away by itself when the
  // change is undone or fixed, or when the user scans again.
  import { noFilters } from "../lib/groups";
  import { app, t } from "../lib/state.svelte";
  import { watchOf } from "../lib/watch.svelte";
  import type { AlertItem } from "../lib/types";
  import { Icon } from "./icons";

  let { projectId, narrow }: { projectId: string; narrow: boolean } = $props();

  const SHOWN = 4;
  const s = $derived(watchOf(projectId));
  const back = $derived(s?.alert.filter((a) => a.regressed).length ?? 0);
  const title = $derived(
    !s ? "" : back ? t("watch.regressedTitle", { n: back }) : t("watch.alertTitle", { n: s.alert_total }),
  );

  function show(a: AlertItem) {
    app.filters = noFilters();
    app.selected = a.rule_id;
    app.place = a.fingerprint;
    if (narrow) app.detailOpen = true;
    queueMicrotask(() => document.querySelector<HTMLElement>(narrow ? ".close-detail" : ".detail")?.focus({ preventScroll: true }));
  }
</script>

{#if s && s.alert_total > 0}
  <div class="walert fade-in" class:back role="alert" aria-labelledby="walert-t">
    <div class="head">
      <Icon name="warning" />
      <div class="txt">
        <p class="t" id="walert-t">{title}</p>
        <p class="hint">{t("watch.alertHint")}</p>
      </div>
    </div>
    <ul class="items">
      {#each s.alert.slice(0, SHOWN) as a (a.fingerprint)}
        <li>
          <button class="item sev-{a.severity}" onclick={() => show(a)} aria-label={t("watch.open", { rule: a.rule_id, file: a.file, line: a.line })}>
            <span class="dot" aria-hidden="true"></span>
            <span class="rid">{a.rule_id}</span>
            <span class="ttl">{a.title[app.lang]}</span>
            <span class="loc" title="{a.file}:{a.line}">{a.file}:{a.line}</span>
            {#if a.regressed}<span class="tag back-tag">{t("watch.back")}</span>{/if}
            <Icon name="chevron-right" />
          </button>
        </li>
      {/each}
    </ul>
    {#if s.alert_total > SHOWN}<p class="more">{t("watch.more", { n: s.alert_total - SHOWN })}</p>{/if}
  </div>
{:else if s?.status === "error" && s.error}
  <div class="walert err fade-in" role="alert">
    <div class="head">
      <Icon name="error" />
      <p class="t">{t("watch.error", { msg: s.error[app.lang] })}</p>
    </div>
  </div>
{/if}

<style>
  .walert {
    --tone: var(--sev-high);
    flex: none; display: flex; flex-direction: column; gap: 10px; padding: 12px 20px;
    border-bottom: 1px solid var(--line); border-left: 3px solid var(--tone);
    background: color-mix(in srgb, var(--tone) 7%, var(--bg));
  }
  .walert.back { --tone: var(--sev-critical); }
  .walert.err { --tone: var(--fg-3); background: var(--bg-1); }
  .head { display: flex; gap: 10px; align-items: flex-start; }
  .head > :global(.icon) { color: var(--tone); margin-top: 1px; }
  .t { font: var(--weight-medium) var(--text-md) / 1.35 var(--sans); color: var(--fg); }
  .hint { margin-top: 2px; font-size: var(--text-sm); color: var(--fg-2); }
  .items { display: flex; flex-direction: column; border: 1px solid var(--line); border-radius: 10px; overflow: hidden; background: var(--bg); }
  .items li + li { border-top: 1px solid var(--line); }
  .item {
    width: 100%; display: grid; grid-template-columns: auto auto minmax(0, 1fr) minmax(0, auto) auto auto; align-items: center; gap: 10px;
    min-height: 32px; padding: 6px 10px; font-size: var(--text-md);
    transition: background-color var(--duration-fast) var(--ease);
  }
  .item:hover { background: var(--bg-1); }
  .item:active { background: var(--bg-2); }
  .item :global(.icon) { color: var(--fg-3); }
  .rid { font: 400 var(--text-xs) / 1 var(--mono); color: var(--c); }
  .ttl { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .loc { font: 400 var(--text-xs) / 1 var(--mono); color: var(--fg-3); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .back-tag { color: var(--sev-critical); border-color: color-mix(in srgb, var(--sev-critical) 45%, transparent); }
  .more { font: var(--text-xs) / 1 var(--sans); color: var(--fg-3); }
  @media (max-width: 1099px) {
    .item { grid-template-columns: auto auto minmax(0, 1fr) auto auto; }
    .loc { display: none; }
  }
  @media (forced-colors: active) {
    .walert { border-left-color: CanvasText; }
  }
</style>
