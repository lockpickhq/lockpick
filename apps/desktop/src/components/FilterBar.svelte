<script lang="ts">
  // Search and filters of the report (D2). The search field answers "/";
  // the menu lists only values that exist in this report, with counts. 0.5: tabs in
  // front for the filters people use most (all, critical, the rest, fixes itself),
  // each one a preset of the same filters the menu sets.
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

  type Tab = "all" | "critical" | "other" | "fixable";
  const critN = $derived(counts.severities.get("critical") ?? 0);
  const others = $derived(SEVERITIES.filter((s) => s !== "critical" && counts.severities.get(s)));
  const same = (a: readonly string[], b: readonly string[]) => a.length === b.length && a.every((x) => b.includes(x));
  const tabs = $derived<{ id: Tab; n: number; dot?: string }[]>([
    { id: "all", n: groups.length },
    ...(critN ? [{ id: "critical" as const, n: critN, dot: "critical" }] : []),
    ...(critN && others.length ? [{ id: "other" as const, n: groups.length - critN, dot: "low" }] : []),
    ...(counts.fixable ? [{ id: "fixable" as const, n: counts.fixable }] : []),
  ]);
  // The tab the filters match, only if that tab is on screen: with no critical problem
  // every severity checked is a menu filter, not the hidden "other" tab.
  const tab = $derived.by<Tab | null>(() => {
    if (f.categories.length || f.stacks.length || f.fresh) return null;
    let id: Tab | null = null;
    if (f.fixable) id = f.severities.length ? null : "fixable";
    else if (!f.severities.length) id = "all";
    else if (same(f.severities, ["critical"])) id = "critical";
    else if (same(f.severities, others)) id = "other";
    return id && tabs.some((x) => x.id === id) ? id : null;
  });
  function setTab(id: Tab) {
    app.filters = {
      ...app.filters,
      categories: [],
      stacks: [],
      fresh: false,
      fixable: id === "fixable",
      severities: id === "critical" ? ["critical"] : id === "other" ? [...others] : [],
    };
  }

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
  <div class="tabs" role="group" aria-label={t("tab.label")}>
    {#each tabs as x (x.id)}
      <button class="tab" class:on={tab === x.id} class:fx={x.id === "fixable"} aria-pressed={tab === x.id} onclick={() => setTab(x.id)}>
        {#if x.dot}<span class="d sev-{x.dot}" aria-hidden="true"></span>{/if}{t(`tab.${x.id}`)}<i>{x.n}</i>
      </button>
    {/each}
  </div>
  <div class="find">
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
              {catLabel(app.lang, c)}<span class="c">{counts.categories.get(c)}</span>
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

  </div>

  <p class="count" aria-live="polite">
    {#if (active || f.query) && !(tab && !f.query)}
      {t("filter.showing", { shown, total: groups.length })}
      <button class="clear" onclick={() => (app.filters = noFilters())}>{t("filter.clear")}</button>
    {:else}
      <span class="sr">{t("filter.showing", { shown, total: groups.length })} · {t("report.places", { n: places })}</span>
    {/if}
  </p>
</div>

<style>
  .bar { display: flex; align-items: center; flex-wrap: wrap; gap: var(--space-2); padding: 0 var(--space-6) var(--space-3); border-bottom: 1px solid var(--line); min-width: 0; }
  .tabs { display: flex; align-items: center; gap: 4px; margin-right: auto; flex-wrap: wrap; }
  /* Search and filter wrap together and stay at the right, so the menu (right: 0) has room. */
  .find { display: flex; align-items: center; gap: var(--space-2); margin-left: auto; flex: 0 1 340px; justify-content: flex-end; min-width: 0; }
  .tab { height: 28px; padding: 0 10px; border-radius: 7px; display: inline-flex; align-items: center; gap: 6px; color: var(--fg-2); font: var(--type-small) / 1 var(--font-sans); white-space: nowrap; }
  .tab:hover { background: var(--hover); color: var(--fg); }
  .tab.on { background: var(--bg-2); color: var(--fg); }
  .tab.fx { color: var(--ok); margin-left: var(--space-2); }
  .tab i { font: normal var(--text-xs) / 1 var(--font-sans); color: var(--fg-3); font-variant-numeric: tabular-nums; }
  .tab .d { width: 6px; height: 6px; border-radius: 50%; background: var(--c); }
  .sev-critical { --c: var(--sev-critical); }
  .sev-low { --c: var(--fg-3); }
  .search {
    flex: 1 1 240px; min-width: 120px; display: flex; align-items: center; gap: var(--space-2);
    height: 28px; padding: 0 var(--space-2); border: 1px solid var(--line-input); border-radius: var(--radius-control); background: var(--bg-1); color: var(--fg-3);
    transition: border-color var(--duration-fast) var(--ease);
  }
  .search:focus-within { border-color: var(--focus); color: var(--fg-2); }
  input { flex: 1; min-width: 0; height: 100%; border: 0; outline: 0; background: none; color: var(--fg); font: var(--type-small) / 1 var(--font-sans); }
  input::placeholder { color: var(--fg-3); }
  input::-webkit-search-cancel-button { display: none; }
  .filters { position: relative; }
  .btn.on { border-color: var(--fg-3); }
  .n { font: var(--weight-medium) var(--text-2xs) / 1 var(--font-sans); padding: 2px 5px; border-radius: 4px; background: var(--bg-3); color: var(--fg); font-variant-numeric: tabular-nums; }
  .menu {
    position: absolute; right: 0; top: calc(100% + 6px); z-index: var(--z-overlay); width: 260px; max-height: 60vh; overflow: auto;
    padding: 4px; background: var(--bg-overlay); border: 1px solid var(--line-2); border-radius: var(--radius-card); box-shadow: var(--shadow-lg);
  }
  .menu .eyebrow { padding: 10px 8px 6px; }
  .menu button { width: 100%; min-height: 28px; display: flex; align-items: center; gap: 8px; padding: 4px 8px; border-radius: 6px; }
  .menu button:hover:not(:disabled), .menu button:focus-visible { background: var(--bg-3); }
  .menu button:disabled { color: var(--fg-disabled); }
  .box { width: 14px; height: 14px; border: 1px solid var(--line-input); border-radius: 4px; display: inline-grid; place-items: center; flex: none; }
  .box :global(.icon) { width: 12px; height: 12px; }
  [aria-checked="true"] .box { border-color: var(--key); background: var(--key); color: var(--key-ink); }
  .c { margin-left: auto; font: 400 var(--text-xs) / 1 var(--font-sans); color: var(--fg-3); font-variant-numeric: tabular-nums; }
  .count { font: var(--text-xs) / 1 var(--font-sans); color: var(--fg-3); white-space: nowrap; display: flex; align-items: center; gap: var(--space-2); }
  .count:empty { display: none; }
  .clear { color: var(--fg-2); text-decoration: underline; text-underline-offset: 3px; min-height: 24px; }
  .clear:hover { color: var(--fg); }
  @media (max-width: 640px) {
    .find { flex: 1 1 100%; }
  }
  @media (max-width: 1099px) {
    .bar { padding: 0 var(--space-4) var(--space-3); }
  }
  @media (forced-colors: active) {
    .tab .d { forced-color-adjust: none; background: CanvasText; }
    .tab.on { outline: 1px solid Highlight; }
  }
</style>
