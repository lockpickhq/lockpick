<script lang="ts">
  // Score per category with its change since the last scan (D3, ADR 0001 1.5).
  // A card is also a filter: clicking "Data" shows only data problems.
  import { catLabel } from "../lib/labels";
  import { deltas, scorecardOf } from "../lib/score";
  import { app, t } from "../lib/state.svelte";
  import type { CategoryId, Report } from "../lib/types";
  import { Icon } from "./icons";
  import Rolling from "./Rolling.svelte";

  let { report, baseline }: { report: Report; baseline: Report | null } = $props();

  const card = $derived(scorecardOf(report));
  const before = $derived(baseline ? scorecardOf(baseline) : null);
  const rows = $derived(deltas(card, before));

  function toggle(id: CategoryId) {
    const c = app.filters.categories;
    app.filters.categories = c.includes(id) ? c.filter((x) => x !== id) : [...c, id];
  }
  const fmtDelta = (d: number) => (Number.isInteger(d) ? String(Math.abs(d)) : Math.abs(d).toFixed(1));
</script>

<ul class="cats" aria-label={t("score.title")}>
  {#each rows as c, i (c.id)}
    {@const on = app.filters.categories.includes(c.id)}
    <li class="enter" style:--i={i}>
      <button
        class="cat cat-{c.id}"
        class:on
        class:clean={c.findings === 0}
        aria-pressed={on}
        title={t("score.filterBy", { cat: catLabel(app.lang, c.id) })}
        onclick={() => toggle(c.id)}
      >
        <span class="top">
          <span class="name">{catLabel(app.lang, c.id)}</span>
          {#if c.delta !== 0}
            <span class="delta" class:up={c.delta > 0} class:down={c.delta < 0}>
              <span class="sr">{t(c.delta > 0 ? "score.up" : "score.down", { n: fmtDelta(c.delta), before: c.before ?? 0 })}</span>
              <span aria-hidden="true">{c.delta > 0 ? "+" : "−"}{fmtDelta(c.delta)}</span>
            </span>
          {/if}
        </span>
        <span class="num">
          <b><Rolling value={c.score} /></b>
          <span class="g grade-{c.grade.replace('+', 'p')}">{c.grade}</span>
        </span>
        <span class="bar" aria-hidden="true"><span style:width="{c.score}%"></span></span>
        <span class="foot">
          {#if c.findings === 0}
            <Icon name="check" size={16} /> {t("score.none")}
          {:else}
            {t("score.findings", { n: c.findings })}
          {/if}
        </span>
      </button>
    </li>
  {/each}
</ul>

<style>
  /* One row, one column per category in play (6 with today's rules, up to 9). */
  .cats { display: grid; grid-auto-flow: column; grid-auto-columns: minmax(0, 1fr); gap: 1px; background: var(--line); border: 1px solid var(--line); }
  .cat {
    --c: var(--lp-cat-other);
    width: 100%; height: 100%; display: flex; flex-direction: column; gap: var(--space-2);
    padding: var(--pad-card) var(--space-3); background: var(--bg); position: relative;
    transition: background-color var(--duration-fast) var(--ease);
  }
  .cat::before { content: ""; position: absolute; left: 0; top: 0; bottom: 0; width: 2px; background: var(--c); opacity: 0.85; }
  .cat:hover { background: var(--bg-1); }
  .cat.on { background: var(--bg-2); box-shadow: inset 0 0 0 1px var(--fg-3); }
  .cat-data { --c: var(--lp-cat-data); }
  .cat-secrets { --c: var(--lp-cat-secrets); }
  .cat-auth { --c: var(--lp-cat-auth); }
  .cat-payments { --c: var(--lp-cat-payments); }
  .cat-dependencies { --c: var(--lp-cat-dependencies); }
  .cat-config { --c: var(--lp-cat-config); }
  .cat-ai-cost { --c: var(--lp-cat-ai-cost); }
  .cat-privacy { --c: var(--lp-cat-privacy); }
  .top { display: flex; align-items: center; justify-content: space-between; gap: var(--space-2); min-width: 0; }
  .name { font: 400 var(--text-xs) / 1.2 var(--mono); color: var(--fg-2); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .delta { font: 500 var(--text-2xs) / 1 var(--mono); padding: 3px 5px; border: 1px solid currentColor; white-space: nowrap; }
  .delta.up { color: var(--ok); }
  .delta.down { color: var(--sev-critical); }
  .num { display: flex; align-items: baseline; gap: var(--space-2); }
  .num b { font: 400 var(--text-3xl) / 1 var(--mono); letter-spacing: -0.03em; }
  .g { font: 500 var(--text-xs) / 1 var(--mono); }
  .bar { height: 2px; background: var(--line); display: block; }
  .bar span { display: block; height: 100%; background: var(--c); transition: width var(--duration-slow) var(--ease); }
  .foot { display: flex; align-items: center; gap: 4px; font: 400 var(--text-2xs) / 1.2 var(--mono); color: var(--fg-3); }
  .clean .foot { color: var(--ok); }
  /* Short windows: the strip keeps name, score and change; the bar and count go. */
  @media (max-height: 700px), (max-width: 1099px) {
    .cat { gap: 6px; }
    .num b { font-size: var(--text-2xl); }
    .foot { display: none; }
  }
  :global([data-density="compact"]) .foot { display: none; }
  @media (forced-colors: active) {
    .cat::before, .bar span { forced-color-adjust: none; background: CanvasText; }
    .cat.on { outline: 2px solid Highlight; }
  }
</style>
