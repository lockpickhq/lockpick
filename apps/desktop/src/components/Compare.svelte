<script lang="ts">
  // Two saved scans side by side (D5): what is new, what was fixed, what is
  // still there. "Same finding" means same fingerprint (ADR 0001 1.4), so a
  // finding that only moved lines stays in "still there", marked as moved.
  import { api } from "../lib/api";
  import { diffScans } from "../lib/compare";
  import { fmtDate, pick, sevLabel } from "../lib/i18n";
  import { catLabel } from "../lib/labels";
  import { deltas, scorecardOf } from "../lib/score";
  import { app, t, fail, go } from "../lib/state.svelte";
  import type { Finding, Report } from "../lib/types";
  import { Icon } from "./icons";

  let pair = $state<[Report, Report] | null>(null);

  $effect(() => {
    const c = app.compare;
    const pid = app.folder?.project_id;
    if (!c || !pid) return;
    pair = null;
    Promise.all([api.load(pid, c.a), api.load(pid, c.b)])
      .then(([a, b]) => {
        pair = [a.report, b.report];
      })
      .catch(fail);
  });

  const diff = $derived(pair ? diffScans(pair[0], pair[1]) : null);
  const moves = $derived(pair ? deltas(scorecardOf(pair[1]), scorecardOf(pair[0])).filter((c) => c.delta !== 0) : []);
</script>

{#snippet item(f: Finding, from: { file: string; line: number } | null = null)}
  <li class="it">
    <span class="sevcol sev-{f.severity}"><span class="dot" aria-hidden="true"></span><span class="sr">{sevLabel(app.lang, f.severity)}</span></span>
    <span class="tx">
      <span class="ti">{pick(app.lang, f.title)}</span>
      <span class="lo">{f.file}:{f.line}</span>
      {#if from}<span class="moved" title={t("cmp.movedFrom", { where: `${from.file}:${from.line}` })}>{t("cmp.moved", { line: from.line })}</span>{/if}
    </span>
  </li>
{/snippet}

<div class="page">
  <header>
    <button class="back" onclick={() => go("history")}><Icon name="chevron-right" />{t("hist.title")}</button>
    <h1>{t("cmp.title")}</h1>
    {#if pair}
      <p class="lead">
        <span>{fmtDate(app.lang, pair[0].scanned_at)}</span>
        <span class="dim">·</span>
        <b class="grade-{pair[0].grade.replace('+', 'p')}">{pair[0].grade} {pair[0].score}</b>
        <span class="arrow" aria-hidden="true">→</span>
        <span class="sr">{t("cmp.to")}</span>
        <span>{fmtDate(app.lang, pair[1].scanned_at)}</span>
        <span class="dim">·</span>
        <b class="grade-{pair[1].grade.replace('+', 'p')}">{pair[1].grade} {pair[1].score}</b>
      </p>
      {#if moves.length}
        <ul class="moves" aria-label={t("cmp.categories")}>
          {#each moves as c (c.id)}
            <li class:up={c.delta > 0} class:down={c.delta < 0}>{catLabel(app.lang, c.id)} <b>{c.before} → {c.score}</b></li>
          {/each}
        </ul>
      {/if}
    {/if}
  </header>

  {#if !diff}
    <div class="ph" role="status" aria-busy="true" aria-label={t("cmp.loading")}><i class="shimmer"></i><i class="shimmer"></i><i class="shimmer"></i></div>
  {:else}
    <!-- Scrollable columns take focus so the keyboard can scroll them (axe scrollable-region-focusable). -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div class="cols">
      <section class="col new" aria-labelledby="c-new">
        <h2 id="c-new"><Icon name="warning" />{t("cmp.new")}<span class="n">{diff.added.length}</span></h2>
        {#if diff.added.length}<ul tabindex="0" aria-labelledby="c-new">{#each diff.added as f (f.fingerprint)}{@render item(f)}{/each}</ul>{:else}<p class="none">{t("cmp.noneNew")}</p>{/if}
      </section>
      <section class="col fixed" aria-labelledby="c-fixed">
        <h2 id="c-fixed"><Icon name="verified" />{t("cmp.fixed")}<span class="n">{diff.fixed.length}</span></h2>
        {#if diff.fixed.length}<ul tabindex="0" aria-labelledby="c-fixed">{#each diff.fixed as f (f.fingerprint)}{@render item(f)}{/each}</ul>{:else}<p class="none">{t("cmp.noneFixed")}</p>{/if}
      </section>
      <section class="col still" aria-labelledby="c-still">
        <h2 id="c-still"><Icon name="history" />{t("cmp.still")}<span class="n">{diff.persistent.length}</span></h2>
        {#if diff.persistent.length}<ul tabindex="0" aria-labelledby="c-still">{#each diff.persistent as p (p.finding.fingerprint)}{@render item(p.finding, p.from)}{/each}</ul>{:else}<p class="none">{t("cmp.noneStill")}</p>{/if}
      </section>
    </div>
  {/if}
</div>

<style>
  .page { padding: var(--space-6) var(--space-7) var(--space-7); overflow: auto; height: 100%; display: flex; flex-direction: column; }
  .back { display: inline-flex; align-items: center; gap: 6px; min-height: 24px; font: var(--text-sm) / 1 var(--sans); color: var(--fg-3); }
  .back :global(.icon) { transform: scaleX(-1); }
  .back:hover { color: var(--fg); }
  h1 { font: var(--weight-strong) var(--text-3xl) / 1.2 var(--sans); letter-spacing: -0.015em; margin-top: 12px; }
  .lead { margin-top: 10px; display: flex; flex-wrap: wrap; gap: 8px; align-items: baseline; font-size: var(--text-md); color: var(--fg-2); }
  .lead b { font-weight: var(--weight-medium); }
  .arrow { color: var(--fg-3); }
  .moves { margin-top: 12px; display: flex; flex-wrap: wrap; gap: 6px; font: var(--text-xs) / 1 var(--sans); }
  .moves li { padding: 5px 8px; border-radius: var(--radius-pill); background: var(--bg-2); color: var(--fg-2); }
  .moves li b { font-family: var(--font-sans); font-variant-numeric: tabular-nums; }
  .moves li b { font-weight: var(--weight-medium); }
  .moves .up b { color: var(--ok); }
  .moves .down b { color: var(--sev-high); }
  .ph { margin-top: 28px; display: grid; grid-template-columns: repeat(3, 1fr); gap: 12px; }
  .ph i { display: block; height: 160px; }
  .cols { margin-top: 24px; flex: 1; min-height: 0; display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: var(--space-3); }
  .col { min-width: 0; display: flex; flex-direction: column; min-height: 240px; background: var(--bg-1); border: 1px solid var(--line); border-radius: var(--radius-card); overflow: hidden; }
  h2 { display: flex; align-items: center; gap: 8px; padding: 12px 14px; border-bottom: 1px solid var(--line); font: var(--weight-medium) var(--text-md) / 1 var(--sans); }
  .new h2 :global(.icon) { color: var(--sev-high); }
  .fixed h2 :global(.icon) { color: var(--ok); }
  .still h2 :global(.icon) { color: var(--fg-3); }
  .n { margin-left: auto; font: var(--text-sm) / 1 var(--font-sans); color: var(--fg-3); font-variant-numeric: tabular-nums; }
  /* position: relative keeps the hidden severity words (.sr, absolute) inside
     the scrolling list; without it they hang below the window and make the
     whole page taller than it (scrollable by focus or a screen reader). */
  .col ul { overflow: auto; padding: 4px 0; position: relative; }
  .it { display: flex; gap: 10px; padding: var(--row-y) 14px; }
  .it + .it { border-top: 1px solid var(--line); }
  .sevcol { width: 12px; padding-top: 5px; flex: none; display: flex; justify-content: center; }
  .tx { min-width: 0; display: flex; flex-direction: column; gap: 3px; }
  .ti { font-size: var(--text-md); line-height: 1.35; }
  .fixed .ti { color: var(--fg-2); }
  .lo { font: 400 var(--text-xs) / 1.3 var(--mono); color: var(--fg-3); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .moved { font: var(--text-xs) / 1.3 var(--sans); color: var(--sev-info); }
  .none { padding: 16px 14px; color: var(--fg-3); font-size: var(--text-md); }
  @media (max-width: 1099px) {
    .page { padding: 24px; }
    .cols { grid-template-columns: minmax(0, 1fr); }
  }
</style>
