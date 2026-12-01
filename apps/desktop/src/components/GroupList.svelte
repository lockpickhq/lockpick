<script lang="ts">
  // The report's list (D2): one row per rule, "×4 places" instead of four equal
  // cards. Arrows or J/K move, Enter opens the detail, like an editor's problems panel.
  import type { Group } from "../lib/groups";
  import { pick, sevLabel } from "../lib/i18n";
  import { app, t, type Resolved } from "../lib/state.svelte";
  import { Icon } from "./icons";

  let {
    groups,
    resolved,
    previous,
    onopen,
  }: { groups: Group[]; resolved: Resolved[]; previous: Set<string> | null; onopen: () => void } = $props();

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
              {t("report.inFiles", { n: files(g) })} · {g.rule_id}
            {/if}
          </span>
        </span>
        <span class="tags">
          {#if g.findings.length > 1}<span class="tag count" title={t("report.places", { n: g.findings.length })}>×{g.findings.length}</span>{/if}
          {#if previous && g.fresh}<span class="tag new">{t("report.new")}</span>{/if}
          {#if g.autofix}<span class="tag fx" title={t("report.fixable")}><Icon name="fix" /><span class="sr">{t("report.fixable")}</span></span>{/if}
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
  .groups { padding: 4px 0; }
  .row {
    width: 100%; display: flex; align-items: flex-start; gap: 10px; padding: var(--row-y) var(--pad-x) var(--row-y) calc(var(--pad-x) - 2px);
    border-left: 2px solid transparent; transition: background-color var(--duration-fast) var(--ease);
  }
  .row:hover { background: var(--bg-1); }
  .row.on { background: var(--bg-2); border-left-color: var(--fg); }
  .row:focus-visible { outline-offset: -2px; }
  .sevcol { width: 12px; padding-top: 5px; flex: none; display: flex; justify-content: center; }
  .it { min-width: 0; flex: 1; display: flex; flex-direction: column; gap: 3px; }
  .ititle { font-size: var(--text-md); line-height: 1.35; }
  .iloc { font: 400 var(--text-xs) / 1.3 var(--mono); color: var(--fg-3); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .tags { display: flex; gap: 4px; flex: none; margin-top: 1px; }
  .tag { padding: 3px 5px; }
  .count { color: var(--fg); border-color: var(--fg-3); }
  .new { color: var(--sev-info); border-color: color-mix(in srgb, var(--sev-info) 50%, transparent); }
  .fx { padding: 2px 4px; }
  .done .ititle { color: var(--fg-3); text-decoration: line-through; text-decoration-color: var(--line-2); }
  .ok-mark { color: var(--ok); padding-top: 2px; }
  .sep { display: flex; align-items: center; gap: 6px; padding: 18px var(--pad-x) 8px; color: var(--ok); }
  .none { padding: 16px; color: var(--fg-3); font-size: var(--text-md); }
</style>
