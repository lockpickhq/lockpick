<script lang="ts">
  // Search and filters of the report (D2). The search field answers "/";
  // the menu lists only values that exist in this report, with counts.
  import { activeCount, facets, noFilters, type Group } from "../lib/groups";
  import { sevLabel } from "../lib/i18n";
  import { catLabel, stackLabel } from "../lib/labels";
  import { CATEGORIES } from "../lib/score";
  import { app, t } from "../lib/state.svelte";
  import { SEVERITIES } from "../lib/types";
  import { Icon } from "./icons";

  let { groups, shown, places, hasBaseline }: { groups: Group[]; shown: number; places: number; hasBaseline: boolean } = $props();

  let input = $state<HTMLInputElement | null>(null);
  let open = $state(false);
  let menu = $state<HTMLElement | null>(null);

  const f = $derived(app.filters);
  const counts = $derived(facets(groups));
  const active = $derived(activeCount(f));
  const stacks = $derived([...counts.stacks.keys()].sort());

  $effect(() => {
    if (app.searchRequest) {
      input?.focus();
      input?.select();
    }
  });

  function toggle<T>(list: T[], v: T): T[] {
    return list.includes(v) ? list.filter((x) => x !== v) : [...list, v];
  }

  function onSearchKey(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.stopPropagation();
      if (f.query) app.filters.query = "";
      else input?.blur();
    } else if (e.key === "ArrowDown" || e.key === "Enter") {
      e.preventDefault();
      document.querySelector<HTMLElement>(".groups [data-group].on, .groups [data-group]")?.focus();
    }
  }

  function onMenuKey(e: KeyboardEvent) {
    if (e.key === "Escape" || e.key === "Tab") {
      if (e.key === "Escape") e.stopPropagation();
      open = false;
      if (e.key === "Escape") document.getElementById("filter-btn")?.focus();
      return;
    }
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    e.preventDefault();
    const items = [...(menu?.querySelectorAll<HTMLElement>("[role=menuitemcheckbox]:not(:disabled)") ?? [])];
    const i = items.indexOf(document.activeElement as HTMLElement);
    items[(i + (e.key === "ArrowDown" ? 1 : -1) + items.length) % items.length]?.focus();
  }

  function openMenu() {
    open = !open;
    if (open) queueMicrotask(() => menu?.querySelector<HTMLElement>("[role=menuitemcheckbox]:not(:disabled)")?.focus());
  }

  function outside(e: MouseEvent) {
    if (open && !(e.target as HTMLElement).closest(".filters")) open = false;
  }
</script>

<svelte:window onclick={outside} />

<div class="bar">
  <label class="search">
    <Icon name="search" />
    <span class="sr">{t("filter.search")}</span>
    <input
      bind:this={input}
      type="search"
      placeholder={t("filter.placeholder")}
      value={f.query}
      oninput={(e) => (app.filters.query = e.currentTarget.value)}
      onkeydown={onSearchKey}
      spellcheck="false"
      autocomplete="off"
    />
    {#if !f.query}<kbd aria-hidden="true">/</kbd>{/if}
  </label>

  <div class="filters">
    <button id="filter-btn" class="btn ghost sm" class:on={active > 0} aria-haspopup="menu" aria-expanded={open} onclick={openMenu}>
      <Icon name="filter" />{t("filter.button")}{#if active}<span class="n">{active}</span>{/if}
      <Icon name="chevron-down" />
    </button>
    {#if open}
      <div class="menu fade-in" role="menu" tabindex="-1" aria-label={t("filter.button")} bind:this={menu} onkeydown={onMenuKey}>
        <p class="eyebrow" role="presentation">{t("filter.severity")}</p>
        {#each SEVERITIES as s (s)}
          {#if counts.severities.get(s)}
            <button role="menuitemcheckbox" aria-checked={f.severities.includes(s)} class="sev-{s}" onclick={() => (app.filters.severities = toggle(f.severities, s))}>
              <span class="box" aria-hidden="true">{#if f.severities.includes(s)}<Icon name="check" />{/if}</span>
              <span class="dot" aria-hidden="true"></span>{sevLabel(app.lang, s)}<span class="c">{counts.severities.get(s)}</span>
            </button>
          {/if}
        {/each}
        <p class="eyebrow" role="presentation">{t("filter.category")}</p>
        {#each CATEGORIES as c (c)}
          {#if counts.categories.get(c)}
            <button role="menuitemcheckbox" aria-checked={f.categories.includes(c)} onclick={() => (app.filters.categories = toggle(f.categories, c))}>
              <span class="box" aria-hidden="true">{#if f.categories.includes(c)}<Icon name="check" />{/if}</span>
              <span class="swatch cat-{c}" aria-hidden="true"></span>{catLabel(app.lang, c)}<span class="c">{counts.categories.get(c)}</span>
            </button>
          {/if}
        {/each}
        {#if stacks.length}
          <p class="eyebrow" role="presentation">{t("filter.stack")}</p>
          {#each stacks as s (s)}
            <button role="menuitemcheckbox" aria-checked={f.stacks.includes(s)} onclick={() => (app.filters.stacks = toggle(f.stacks, s))}>
              <span class="box" aria-hidden="true">{#if f.stacks.includes(s)}<Icon name="check" />{/if}</span>
              {stackLabel(s)}<span class="c">{counts.stacks.get(s)}</span>
            </button>
          {/each}
        {/if}
        <p class="eyebrow" role="presentation">{t("filter.more")}</p>
        <button role="menuitemcheckbox" aria-checked={f.fixable} disabled={!counts.fixable} onclick={() => (app.filters.fixable = !f.fixable)}>
          <span class="box" aria-hidden="true">{#if f.fixable}<Icon name="check" />{/if}</span>
          {t("filter.fixable")}<span class="c">{counts.fixable}</span>
        </button>
        <button role="menuitemcheckbox" aria-checked={f.fresh} disabled={!hasBaseline} title={hasBaseline ? undefined : t("filter.freshNone")} onclick={() => (app.filters.fresh = !f.fresh)}>
          <span class="box" aria-hidden="true">{#if f.fresh}<Icon name="check" />{/if}</span>
          {t("filter.fresh")}<span class="c">{hasBaseline ? counts.fresh : "—"}</span>
        </button>
      </div>
    {/if}
  </div>

  <p class="count" aria-live="polite">
    {#if active || f.query}
      {t("filter.showing", { shown, total: groups.length })}
      <button class="clear" onclick={() => (app.filters = noFilters())}>{t("filter.clear")}</button>
    {:else}
      {t("report.problems", { n: groups.length })} · {t("report.places", { n: places })}
    {/if}
  </p>
</div>

<style>
  .bar { display: flex; align-items: center; gap: var(--space-2); padding: var(--space-2) var(--pad-x); border-bottom: 1px solid var(--line); min-width: 0; }
  .search {
    flex: 1; min-width: 0; max-width: 360px; display: flex; align-items: center; gap: var(--space-2);
    height: var(--control-sm); padding: 0 var(--space-2); border: 1px solid var(--line-2); background: var(--bg-1); color: var(--fg-3);
    transition: border-color var(--duration-fast) var(--ease);
  }
  .search:focus-within { border-color: var(--fg-2); color: var(--fg-2); }
  input { flex: 1; min-width: 0; height: 100%; border: 0; outline: 0; background: none; color: var(--fg); font: 400 var(--text-md) / 1 var(--sans); }
  input::placeholder { color: var(--fg-3); }
  input::-webkit-search-cancel-button { display: none; }
  .filters { position: relative; }
  .btn.on { border-color: var(--fg-3); }
  .n { font: 500 var(--text-2xs) / 1 var(--mono); padding: 2px 5px; background: var(--btn-bg); color: var(--btn-fg); }
  .menu {
    position: absolute; left: 0; top: calc(100% + 6px); z-index: var(--z-overlay); width: 260px; max-height: 60vh; overflow: auto;
    padding: 4px; background: var(--bg-2); border: 1px solid var(--line-2); box-shadow: var(--shadow);
  }
  .menu .eyebrow { padding: 10px 8px 6px; }
  .menu button { width: 100%; min-height: 28px; display: flex; align-items: center; gap: 8px; padding: 4px 8px; font-size: var(--text-md); }
  .menu button:hover:not(:disabled), .menu button:focus-visible { background: var(--bg-3); }
  .menu button:disabled { opacity: 0.45; }
  .box { width: 14px; height: 14px; border: 1px solid var(--line-2); display: inline-grid; place-items: center; flex: none; }
  .box :global(.icon) { width: 12px; height: 12px; }
  [aria-checked="true"] .box { border-color: var(--fg); color: var(--fg); }
  .c { margin-left: auto; font: 400 var(--text-xs) / 1 var(--mono); color: var(--fg-3); }
  .swatch { width: 8px; height: 8px; flex: none; background: var(--sc, var(--fg-3)); }
  .cat-data { --sc: var(--lp-cat-data); }
  .cat-secrets { --sc: var(--lp-cat-secrets); }
  .cat-auth { --sc: var(--lp-cat-auth); }
  .cat-payments { --sc: var(--lp-cat-payments); }
  .cat-dependencies { --sc: var(--lp-cat-dependencies); }
  .cat-config { --sc: var(--lp-cat-config); }
  .cat-ai-cost { --sc: var(--lp-cat-ai-cost); }
  .cat-privacy { --sc: var(--lp-cat-privacy); }
  .count { margin-left: auto; font: 400 var(--text-xs) / 1 var(--mono); color: var(--fg-3); white-space: nowrap; display: flex; align-items: center; gap: var(--space-2); }
  .clear { color: var(--fg-2); text-decoration: underline; text-underline-offset: 3px; min-height: 24px; }
  .clear:hover { color: var(--fg); }
  @media (forced-colors: active) {
    .swatch { forced-color-adjust: none; background: CanvasText; }
  }
</style>
