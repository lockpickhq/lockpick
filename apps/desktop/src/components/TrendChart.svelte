<script lang="ts">
  // Score over time (D6): an axis, a point per scan, fix and undo marked, the
  // score per category on demand. Arrows walk the points and the value is read
  // out; hover does the same with the mouse. Plain SVG, sized to its container.
  import { fmtDate, fmtDay } from "../lib/i18n";
  import { catLabel } from "../lib/labels";
  import { CATEGORIES } from "../lib/score";
  import { app, t } from "../lib/state.svelte";
  import type { CategoryId, ScanSummary } from "../lib/types";

  /** Newest first, as list_history returns them. */
  let { items, current, onpick }: { items: ScanSummary[]; current: string | null; onpick: (s: ScanSummary) => void } = $props();

  let width = $state(640);
  let active = $state<number | null>(null);
  let focused = $state(false);
  let shown = $state<Set<CategoryId>>(new Set());

  const H = 188;
  const PAD = { l: 34, r: 14, t: 18, b: 26 };
  const pts = $derived([...items].reverse());
  const cats = $derived(CATEGORIES.filter((c) => pts.some((p) => p.categories?.some((x) => x.id === c))));
  const inner = $derived(Math.max(80, width - PAD.l - PAD.r));
  const x = (i: number) => PAD.l + (pts.length === 1 ? inner / 2 : (i * inner) / (pts.length - 1));
  const y = (s: number) => PAD.t + (H - PAD.t - PAD.b) * (1 - s / 100);
  const line = (vals: (number | null)[]) =>
    vals
      .map((v, i) => (v === null ? null : `${x(i).toFixed(1)} ${y(v).toFixed(1)}`))
      .reduce((d, p, i, a) => (p === null ? d : d + (a[i - 1] == null ? "M" : "L") + p), "");
  const overall = $derived(line(pts.map((p) => p.score)));
  const series = $derived(
    [...shown].map((c) => ({ id: c, d: line(pts.map((p) => p.categories?.find((x) => x.id === c)?.score ?? null)) })),
  );
  // Date ticks: the last one always, then walking back, one per distinct day
  // with at least 80 px between labels so they never overlap.
  const ticks = $derived.by(() => {
    const out: { i: number; p: ScanSummary }[] = [];
    let lastX = Infinity;
    let lastDay = "";
    for (let i = pts.length - 1; i >= 0; i--) {
      const day = fmtDay(app.lang, pts[i].scanned_at);
      if (day === lastDay || lastX - x(i) < 80) continue;
      out.push({ i, p: pts[i] });
      lastX = x(i);
      lastDay = day;
    }
    return out;
  });
  const labelled = $derived(pts.length <= 30);
  const sel = $derived(active === null ? null : pts[active]);

  function kindText(s: ScanSummary) {
    if (s.kind === "fix") return t("hist.kind.fix", { rule: s.rule_id ?? "" });
    if (s.kind === "undo") return t("hist.kind.undo", { rule: s.rule_id ?? "" });
    if (s.kind === "watch") return t("hist.kind.watch");
    return t("hist.kind.scan");
  }
  function describe(s: ScanSummary) {
    const cs = (s.categories ?? []).map((c) => `${catLabel(app.lang, c.id)} ${c.score}`).join(", ");
    return t("trend.point", { date: fmtDate(app.lang, s.scanned_at), kind: kindText(s), score: s.score, grade: s.grade }) + (cs ? `. ${cs}` : "");
  }

  function onKey(e: KeyboardEvent) {
    const n = pts.length;
    if (!n) return;
    let i = active ?? n - 1;
    if (e.key === "ArrowLeft") i = Math.max(0, i - 1);
    else if (e.key === "ArrowRight") i = Math.min(n - 1, i + 1);
    else if (e.key === "Home") i = 0;
    else if (e.key === "End") i = n - 1;
    else if (e.key === "Enter" && active !== null) {
      e.preventDefault();
      onpick(pts[active]);
      return;
    } else return;
    e.preventDefault();
    active = i;
  }

  function onMove(e: PointerEvent) {
    const r = (e.currentTarget as SVGElement).getBoundingClientRect();
    const px = ((e.clientX - r.left) / r.width) * width;
    let best = 0;
    for (let i = 1; i < pts.length; i++) if (Math.abs(x(i) - px) < Math.abs(x(best) - px)) best = i;
    active = best;
  }

  function toggle(c: CategoryId) {
    const n = new Set(shown);
    if (n.has(c)) n.delete(c);
    else n.add(c);
    shown = n;
  }
</script>

<figure class="trend">
  <figcaption>
    <span class="eyebrow">{t("hist.trend")}</span>
    {#if cats.length}
      <span class="legend" role="group" aria-label={t("trend.categories")}>
        <span class="key all"><i></i>{t("trend.overall")}</span>
        {#each cats as c (c)}
          <button class="key cat-{c}" aria-pressed={shown.has(c)} onclick={() => toggle(c)}><i></i>{catLabel(app.lang, c)}</button>
        {/each}
      </span>
    {/if}
  </figcaption>

  <div class="plot" bind:clientWidth={width}>
    <!-- A slider over the scans: arrows pick one, the value text reads it out (D6, D9). -->
    <svg
      viewBox="0 0 {width} {H}"
      width={width}
      height={H}
      tabindex="0"
      role="slider"
      aria-label={t("trend.label", { n: pts.length })}
      aria-describedby="trend-help"
      aria-valuemin={1}
      aria-valuemax={pts.length}
      aria-valuenow={(active ?? pts.length - 1) + 1}
      aria-valuetext={pts.length ? describe(pts[active ?? pts.length - 1]) : ""}
      aria-orientation="horizontal"
      onkeydown={onKey}
      onfocus={() => {
        focused = true;
        active ??= pts.length - 1;
      }}
      onblur={() => {
        focused = false;
        active = null;
      }}
      onpointermove={onMove}
      onpointerleave={() => !focused && (active = null)}
      onclick={() => active !== null && onpick(pts[active])}
    >
      {#each [0, 25, 50, 75, 100] as v (v)}
        <line class="grid" class:base={v === 0} x1={PAD.l} x2={width - PAD.r} y1={y(v)} y2={y(v)} />
        <text class="ylab" x={PAD.l - 8} y={y(v) + 3.5} text-anchor="end">{v}</text>
      {/each}
      {#each ticks as tk (tk.i)}
        <text class="xlab" x={x(tk.i)} y={H - 8} text-anchor={tk.i === 0 && pts.length > 1 ? "start" : tk.i === pts.length - 1 && pts.length > 1 ? "end" : "middle"}>{fmtDay(app.lang, tk.p.scanned_at)}</text>
      {/each}

      {#each series as s (s.id)}
        <path class="cline cat-{s.id}" d={s.d} />
      {/each}
      <path class="ln" d={overall} />

      {#each pts as p, i (p.id)}
        {#if p.kind === "fix" || p.kind === "undo"}
          <line class="mk {p.kind}" x1={x(i)} x2={x(i)} y1={PAD.t - 6} y2={H - PAD.b} />
          {#if labelled}<text class="mlab {p.kind}" x={x(i)} y={PAD.t - 8} text-anchor="middle">{t(p.kind === "fix" ? "trend.mark.fix" : "trend.mark.undo")}</text>{/if}
        {/if}
      {/each}
      {#each pts as p, i (p.id)}
        <circle
          class="pt {p.kind}"
          class:cur={p.id === current}
          class:on={i === active}
          cx={x(i)}
          cy={y(p.score)}
          r={i === active ? 5 : 3.5}
        />
      {/each}
      {#if sel && active !== null}
        <line class="cross" x1={x(active)} x2={x(active)} y1={PAD.t} y2={H - PAD.b} />
      {/if}
    </svg>

    {#if sel && active !== null}
      <div class="tip" class:left={x(active) > width * 0.6} style:left="{x(active)}px" aria-hidden="true">
        <p class="tk">{kindText(sel)}</p>
        <p class="tv"><b class="grade-{sel.grade.replace('+', 'p')}">{sel.grade}</b> {sel.score}/100 · {t("hist.open", { n: sel.open })}</p>
        {#if sel.categories?.length}
          <ul>
            {#each sel.categories as c (c.id)}<li><span>{catLabel(app.lang, c.id)}</span><span>{c.score}</span></li>{/each}
          </ul>
        {/if}
        <p class="tw">{fmtDate(app.lang, sel.scanned_at)}</p>
      </div>
    {/if}
  </div>
  <p id="trend-help" class="help dim">{t("trend.help")}</p>
</figure>

<style>
  .trend { margin-top: var(--space-6); padding: var(--space-5); background: var(--bg-1); border: 1px solid var(--line); border-radius: var(--radius-card); }
  figcaption { display: flex; align-items: center; justify-content: space-between; gap: 16px; flex-wrap: wrap; }
  .legend { display: flex; flex-wrap: wrap; gap: 4px 14px; font: 400 var(--text-sm) / 1 var(--sans); color: var(--fg-2); }
  .key { display: inline-flex; align-items: center; gap: 6px; min-height: 24px; color: var(--fg-3); }
  .key i { width: 10px; height: 2px; border-radius: 1px; background: var(--c, var(--fg)); display: inline-block; }
  .key.all { color: var(--fg); }
  .key.all i { height: 2px; background: var(--fg); }
  button.key:hover { color: var(--fg-2); }
  button.key[aria-pressed="true"] { color: var(--fg); }
  button.key[aria-pressed="false"] i { opacity: 0.35; }
  .plot { position: relative; margin-top: var(--space-4); }
  svg { display: block; overflow: visible; cursor: crosshair; }
  svg:focus-visible { outline-offset: 4px; }
  .grid { stroke: var(--line); stroke-width: 1; }
  .grid.base { stroke: var(--line-2); }
  .ylab, .xlab { fill: var(--fg-3); font: 400 11px var(--sans); }
  .ylab { font: 400 10.5px var(--font-sans); font-variant-numeric: tabular-nums; }
  .ln { fill: none; stroke: var(--fg); stroke-width: 1.75; stroke-linejoin: round; stroke-linecap: round; }
  .cline { fill: none; stroke: var(--c); stroke-width: 1.5; stroke-linejoin: round; stroke-dasharray: 4 3; opacity: 0.9; }
  .pt { fill: var(--bg-1); stroke: var(--fg); stroke-width: 1.5; }
  .pt.fix { fill: var(--ok); stroke: var(--ok); }
  .pt.undo { fill: var(--sev-medium); stroke: var(--sev-medium); }
  .pt.cur { stroke-width: 2.5; }
  .pt.on { stroke: var(--fg); }
  .mk { stroke-width: 1; stroke-dasharray: 2 4; }
  .mk.fix { stroke: color-mix(in srgb, var(--ok) 55%, transparent); }
  .mk.undo { stroke: color-mix(in srgb, var(--sev-medium) 55%, transparent); }
  .mlab { font: var(--weight-medium) 11px var(--sans); }
  .mlab.fix { fill: var(--ok); }
  .mlab.undo { fill: var(--sev-medium); }
  .cross { stroke: var(--fg-3); stroke-width: 1; }
  .cat-data { --c: var(--lp-cat-data); }
  .cat-secrets { --c: var(--lp-cat-secrets); }
  .cat-auth { --c: var(--lp-cat-auth); }
  .cat-payments { --c: var(--lp-cat-payments); }
  .cat-dependencies { --c: var(--lp-cat-dependencies); }
  .cat-config { --c: var(--lp-cat-config); }
  .cat-ai-cost { --c: var(--lp-cat-ai-cost); }
  .cat-privacy { --c: var(--lp-cat-privacy); }
  .cat-other { --c: var(--lp-cat-other); }
  .tip {
    position: absolute; top: 0; transform: translateX(12px); z-index: var(--z-overlay); min-width: 190px; pointer-events: none;
    padding: 10px 12px; background: var(--bg-overlay); border: 1px solid var(--line-2); border-radius: var(--radius-control); box-shadow: var(--shadow-lg);
    font: 400 var(--text-sm) / 1.45 var(--sans);
  }
  .tip.left { transform: translateX(calc(-100% - 12px)); }
  .tk { color: var(--fg); font-weight: var(--weight-medium); }
  .tv { margin-top: 4px; color: var(--fg-2); }
  .tip ul { margin-top: 6px; padding-top: 6px; border-top: 1px solid var(--line); display: flex; flex-direction: column; gap: 2px; color: var(--fg-2); }
  .tip li { display: flex; justify-content: space-between; gap: 12px; }
  .tv, .tip li span:last-child { font-variant-numeric: tabular-nums; }
  .tw { margin-top: 6px; color: var(--fg-3); }
  .help { margin-top: var(--space-2); font: 400 var(--text-xs) / 1.4 var(--sans); }
  @media (forced-colors: active) {
    .ln, .cline, .grid, .cross, .mk { stroke: CanvasText; }
    .pt { fill: Canvas; stroke: CanvasText; }
    .pt.fix, .pt.undo, .pt.on { fill: Highlight; stroke: Highlight; }
    .ylab, .xlab, .mlab { fill: CanvasText; }
  }
</style>
