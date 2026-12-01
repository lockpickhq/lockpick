<script lang="ts">
  // Files the engine could not read (ADR 0001 1.6, D7): the scan went on
  // without them, and they do not count toward the grade. Say which and why.
  import { t } from "../lib/state.svelte";
  import type { Report } from "../lib/types";
  import { Icon } from "./icons";

  let { skipped }: { skipped: NonNullable<Report["skipped"]> } = $props();
  let open = $state(false);
  const id = $props.id();

  const reason = (r: string) => {
    switch (r) {
      case "too-large":
      case "not-utf8-name":
      case "unreadable":
      case "path-too-long":
      case "walk-error":
        return t(`skip.${r}`);
    }
    return t("skip.other");
  };
</script>

<div class="skipped">
  <button class="head" aria-expanded={open} aria-controls="{id}-l" onclick={() => (open = !open)}>
    <Icon name="info" />
    <span>{t("skip.title", { n: skipped.length })}</span>
    <span class="dim">{t("skip.note")}</span>
    <span class="grow"></span>
    <Icon name={open ? "chevron-down" : "chevron-right"} />
  </button>
  {#if open}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <ul id="{id}-l" class="fade-in" tabindex="0" aria-label={t("skip.title", { n: skipped.length })}>
      {#each skipped as s (s.path)}
        <li><span class="p sel">{s.path}</span><span class="tag">{reason(s.reason)}</span></li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .skipped { flex: none; border-bottom: 1px solid var(--line); background: var(--bg-1); }
  .head { width: 100%; min-height: 32px; display: flex; align-items: center; gap: 8px; padding: 6px 20px; font: 400 var(--text-sm) / 1.3 var(--mono); color: var(--fg-2); }
  .head:hover { color: var(--fg); }
  .head .dim { font-family: var(--sans); }
  .grow { flex: 1; }
  ul { padding: 0 20px 10px 44px; display: flex; flex-direction: column; gap: 4px; max-height: 160px; overflow: auto; }
  li { display: flex; align-items: center; gap: 10px; font: 400 var(--text-xs) / 1.4 var(--mono); color: var(--fg-2); }
  .p { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; }
</style>
