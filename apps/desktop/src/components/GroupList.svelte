<script lang="ts">
  // The report's list (D2): one row per rule, "×4 places" instead of four equal
  // cards. Arrows or J/K move, Enter opens the detail, like an editor's problems panel.
  // 0.5: the groups come ordered by area, and each area opens with its name and score.
  import type { Group } from "../lib/groups";
  import { pick, sevLabel } from "../lib/i18n";
  import { app, t, type Resolved } from "../lib/state.svelte";
  import { catLabel } from "../lib/labels";
  import type { CategoryId } from "../lib/types";
  import { Icon } from "./icons";

  let {
    groups,
    resolved,
    previous,
    scores,
    onopen,
  }: { groups: Group[]; resolved: Resolved[]; previous: Set<string> | null; scores?: Map<CategoryId, number>; onopen: () => void } = $props();

  let listEl = $state<HTMLElement | null>(null);

  /** Moves the selection by `d` rows among groups and fixed items. */
  export function move(d: number) {
    const ids = [...groups.map((g) => g.rule_id), ...resolved.map((r) => "fixed:" + r.finding.fingerprint)];
    if (!ids.length) return;
    const cur = app.place && resolved.some((r) => r.finding.fingerprint === app.place) ? "fixed:" + app.place : app.selected;
    const i = ids.indexOf(cur ?? "");
    const next = ids[Math.max(0, Math.min(ids.length - 1, i < 0 ? 0 : i + d))];
    select(next);
    listEl?.querySelector<HTMLElement>(`[data-group="${CSS.escape(next)}"]`)?.focus();
  }

  function select(id: string) {
    if (id.startsWith("fixed:")) {
      const fp = id.slice(6);
      app.selected = resolved.find((r) => r.finding.fingerprint === fp)?.rule_id ?? null;
      app.place = fp;
    } else {
      app.selected = id;
      app.place = groups.find((g) => g.rule_id === id)?.findings[0]?.fingerprint ?? null;
    }
  }

  function onKey(e: KeyboardEvent) {
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    const k = e.key;
    if (k === "ArrowDown" || k === "j") {
      e.preventDefault();
      move(1);
    } else if (k === "ArrowUp" || k === "k") {
      e.preventDefault();
      move(-1);
    } else if (k === "Home" || k === "End") {
      e.preventDefault();
      move(k === "Home" ? -Infinity : Infinity);
    } else if (k === "Enter") {
      e.preventDefault();
      onopen();
    }
  }

  const files = (g: Group) => new Set(g.findings.map((f) => f.file)).size;
  const isOn = (g: Group) => app.selected === g.rule_id && !resolved.some((r) => r.finding.fingerprint === app.place);
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<ul class="groups" bind:this={listEl} onkeydown={onKey} aria-label={t("report.listLabel")}>
  {#each groups as g, i (g.rule_id)}
    {#if i === 0 || groups[i - 1].category !== g.category}
      <li class="area" class:first={i === 0}>
        <span>{catLabel(app.lang, g.category)}</span>
        {#if scores?.has(g.category)}<span class="ascore" title={t("report.areaScore", { n: scores.get(g.category)! })}>{scores.get(g.category)}/100</span>{/if}
      </li>
    {/if}
    <li class="enter" style:--i={i}>
      <button
        class="row"
        class:on={isOn(g)}
        data-group={g.rule_id}
        aria-current={isOn(g) ? "true" : undefined}
        tabindex={isOn(g) || (!app.selected && i === 0) ? 0 : -1}
        onclick={() => {
          select(g.rule_id);
          onopen();
        }}
      >
        <span class="sevcol sev-{g.severity}"><span class="dot" aria-hidden="true"></span><span class="sr">{sevLabel(app.lang, g.severity)}</span></span>
        <span class="it">
          <span class="ititle">{pick(app.lang, g.title)}</span>
          <span class="iloc">
            {#if g.findings.length === 1}
              {g.findings[0].file}:{g.findings[0].line}
            {:else}
              <span class="sans">{t("report.inFiles", { n: files(g) })}</span>
            {/if}
          </span>
        </span>
        <span class="tags">
          {#if g.findings.length > 1}<span class="tag count" title={t("report.places", { n: g.findings.length })}>×{g.findings.length}</span>{/if}
          {#if previous && g.fresh}<span class="tag new">{t("report.new")}</span>{/if}
          {#if g.autofix}<span class="tag fx" title={t("report.fixable")}>{t("report.fixTag")}</span>{/if}
        </span>
      </button>
    </li>
  {:else}
    <li class="none">{t("report.none")}</li>
  {/each}
  {#if resolved.length}
    <li class="sep eyebrow"><Icon name="verified" />{t("report.fixed")}</li>
    {#each resolved as r (r.finding.fingerprint)}
      {@const on = app.place === r.finding.fingerprint}
      <li>
        <button
          class="row done"
          class:on
          data-group={"fixed:" + r.finding.fingerprint}
          aria-current={on ? "true" : undefined}
          tabindex={on ? 0 : -1}
          onclick={() => {
            select("fixed:" + r.finding.fingerprint);
            onopen();
          }}
        >
          <span class="sevcol ok-mark draw"><Icon name="check" /></span>
          <span class="it">
            <span class="ititle">{pick(app.lang, r.finding.title)}</span>
            <span class="iloc">{r.finding.file}:{r.finding.line}</span>
          </span>
        </button>
      </li>
    {/each}
  {/if}
</ul>

<style>
  .groups { display: grid; grid-template-columns: minmax(0, 1fr); gap: 1px; }
  .area { display: flex; align-items: baseline; gap: var(--space-2); padding: var(--space-4) 10px 6px; font: var(--weight-medium) var(--text-xs) / 1 var(--font-sans); color: var(--fg-3); }
  .area.first { padding-top: var(--space-2); }
  .ascore { margin-left: auto; font-family: var(--font-sans); font-variant-numeric: tabular-nums; }
  .row {
    width: 100%; display: flex; align-items: flex-start; gap: 10px; padding: 9px 10px; border-radius: var(--radius-control);
    transition: background-color var(--duration-fast) var(--ease);
  }
  .row:hover { background: var(--hover); }
  .row.on { background: var(--bg-2); }
  .row:focus-visible { outline-offset: -2px; }
  .sevcol { width: 8px; padding-top: 6px; flex: none; display: flex; justify-content: center; }
  .sevcol .dot { width: 8px; height: 8px; }
  .it { min-width: 0; flex: 1; display: flex; flex-direction: column; gap: 2px; }
  .ititle { font-weight: var(--weight-medium); line-height: 1.35; }
  .iloc { font: 400 var(--text-xs) / 1.4 var(--font-mono); color: var(--fg-3); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  /* The count is words, so sans; the path and the rule id stay in mono. */
  .iloc .sans { font-family: var(--font-sans); }
  .tags { display: flex; gap: 4px; flex: none; margin-top: 1px; }
  .tag { height: 18px; padding: 0 6px; border-radius: 5px; font-size: var(--text-2xs); }
  .count { font-family: var(--font-sans); color: var(--fg-3); background: var(--bg-3); font-variant-numeric: tabular-nums; }
  .new { color: var(--sev-info); background: var(--sev-info-bg); }
  .fx { color: var(--ok); background: var(--ok-bg); }
  .done .ititle { color: var(--fg-3); text-decoration: line-through; text-decoration-color: var(--line-2); font-weight: var(--weight-regular); }
  .ok-mark { color: var(--ok); padding-top: 2px; width: 16px; }
  .sep { display: flex; align-items: center; gap: 6px; padding: 18px 10px 8px; color: var(--ok); }
  .none { padding: 16px; color: var(--fg-3); }
</style>
