<script lang="ts">
  // Attack paths (DK2): one per rule, worst first. The chosen one drawn as a route,
  // where fixing it breaks the path and what the fix gives, and what the path is
  // built from. Everything is read from the report: nothing here is a guess.
  import { fmtNum } from "../lib/i18n";
  import { catLabel } from "../lib/labels";
  import { pathsOf, breakAt } from "../lib/paths";
  import { fixableCount, todos } from "../lib/overview";
  import { app, t, go, showFinding } from "../lib/state.svelte";
  import type { Report } from "../lib/types";
  import { Icon } from "./icons";
  import AttackRoute from "./v2/AttackRoute.svelte";
  import Sev from "./v2/Sev.svelte";

  let { report }: { report: Report } = $props();

  const paths = $derived(pathsOf(report));
  const at = $derived(Math.max(0, Math.min(app.pathAt, paths.length - 1)));
  const path = $derived(paths[at] ?? null);
  const todo = $derived(path ? (todos(report, Infinity).find((x) => x.group.rule_id === path.finding.rule_id) ?? null) : null);
  const cut = $derived(path ? breakAt(path) : -1);
  const fixable = $derived(fixableCount(report));
  const known = $derived(path ? path.steps.filter((s) => s.file) : []);

  let tabs = $state<HTMLElement | null>(null);
  function onTabsKey(e: KeyboardEvent) {
    if (e.key !== "ArrowRight" && e.key !== "ArrowLeft") return;
    e.preventDefault();
    const n = paths.length;
    app.pathAt = (at + (e.key === "ArrowRight" ? 1 : -1) + n) % n;
    queueMicrotask(() => tabs?.querySelector<HTMLButtonElement>("[aria-current]")?.focus());
  }
  function fix() {
    if (!path) return;
    showFinding(path.finding.rule_id, path.finding.fingerprint);
    app.fixRequest++;
  }
</script>

<div class="scroll">
  <div class="page2 paths">
    {#if !path}
      <header class="page2-head"><h1 class="title">{t("nav.paths")}</h1></header>
      <p class="none">{t("ap.none")}</p>
    {:else}
      <header class="page2-head">
        <div class="hd">
          <h1 class="title">{path.steps.at(-1)?.text[app.lang] ?? path.finding.title[app.lang]}</h1>
          <div class="meta">
            <Sev sev={path.finding.severity} />
            <span>{t("ap.eyebrow")} · {t("ap.steps", { n: path.steps.length })}{#if path.more}{` · ${t("ap.more", { n: path.more })}`}{/if}</span>
          </div>
        </div>
      </header>

      {#if paths.length > 1}
        <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
        <nav class="tabs" aria-label={t("ap.list")} bind:this={tabs} onkeydown={onTabsKey}>
          {#each paths as p, i (p.finding.rule_id)}
            <button aria-current={i === at ? "true" : undefined} tabindex={i === at ? 0 : -1} onclick={() => (app.pathAt = i)} title={p.finding.title[app.lang]}>
              <Sev sev={p.finding.severity} dot /><span class="num">{fmtNum(app.lang, i + 1)}</span><span class="tl">{p.finding.title[app.lang]}</span>
            </button>
          {/each}
        </nav>
      {/if}

      <AttackRoute {path} />

      <div class="below">
        <section class="fixcard panel2" aria-labelledby="ap-fix-h">
          <header>
            <h2 id="ap-fix-h">{path.finding.autofix ? t("ap.fixTitle", { n: String(cut + 1).padStart(2, "0") }) : t("ap.fixManual", { n: String(cut + 1).padStart(2, "0") })}</h2>
            <span class="tag">{path.finding.rule_id}</span>
          </header>
          <p class="sel fixtext">{path.finding.fix[app.lang]}</p>
          <footer>
            {#if path.finding.autofix}
              <button class="btn" onclick={fix}><Icon name="fix" />{t("ap.fixThis")}</button>
            {/if}
            {#if fixable && !app.historic}
              <button class="btn ghost" onclick={() => go("fixall")}>{t("ap.fixAll", { n: fixable })}</button>
            {/if}
            <button class="btn ghost" onclick={() => showFinding(path.finding.rule_id, path.finding.fingerprint)}>{t("ap.seeFinding")}</button>
            {#if todo}
              <span class="gain">{catLabel(app.lang, todo.category)} {todo.before} → <b>{todo.after}</b> · {t("ov.score")} {report.score} → <b>{todo.overall}</b></span>
            {/if}
          </footer>
        </section>

        <section class="why" aria-labelledby="ap-how-h">
          <div class="panel2 how">
            <h2 class="label" id="ap-how-h">{t("ap.how")}</h2>
            <ul>
              {#if path.finding.evidence}
                <li><Icon name="check" /><span class="sel">{path.finding.evidence[app.lang]}</span></li>
              {/if}
              {#each known as s, i (i)}
                <li><Icon name="check" /><span><span class="sel">{s.text[app.lang]}</span><small class="sel">{s.file}{s.line ? `:${s.line}` : ""}</small></span></li>
              {/each}
            </ul>
          </div>
          <p class="static">{t("ap.static")}</p>
        </section>
      </div>
    {/if}
  </div>
</div>

<style>
  .scroll { height: 100%; overflow: auto; }
  .paths { display: grid; gap: var(--space-6); align-content: start; }
  .hd { min-width: 0; }
  .hd .title { font-size: var(--text-3xl); text-wrap: balance; }
  .hd .meta { display: flex; align-items: center; gap: var(--space-2); margin-top: var(--space-2); color: var(--fg-3); font-size: var(--type-small); }
  .none { color: var(--fg-2); }
  .tabs { display: flex; flex-wrap: wrap; gap: 4px; margin-top: calc(-1 * var(--space-3)); }
  .tabs button {
    display: inline-flex; align-items: center; gap: var(--space-2); height: 30px; padding: 0 10px; border-radius: var(--radius-control);
    max-width: 260px; color: var(--fg-2); font: var(--type-small) / 1 var(--font-sans);
  }
  .tabs button:hover { background: var(--key-bg); color: var(--fg); }
  .tabs button[aria-current] { color: var(--fg); background: var(--bg-2); }
  .num { font: var(--text-xs) / 1 var(--font-sans); color: var(--fg-3); font-variant-numeric: tabular-nums; }
  .tl { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .below { display: grid; grid-template-columns: minmax(0, 7fr) minmax(0, 5fr); gap: var(--grid-gutter); align-items: start; }
  .fixcard header { display: flex; justify-content: space-between; align-items: center; gap: var(--space-3); padding: var(--space-4); border-bottom: 1px solid var(--line); }
  .fixcard h2 { font: var(--weight-medium) var(--type-body) / 1.4 var(--font-sans); }
  .fixtext { padding: var(--space-4); color: var(--fg-2); }
  .fixcard footer { display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-3); padding: var(--space-4); border-top: 1px solid var(--line); }
  .gain { margin-left: auto; font: var(--text-sm) / 1.4 var(--font-sans); color: var(--fg-3); }
  .gain b { color: var(--ok); font: var(--weight-medium) var(--text-sm) / 1 var(--font-sans); font-variant-numeric: tabular-nums; }
  .how { padding: var(--space-4); }
  .how ul { margin-top: var(--space-3); display: grid; gap: var(--space-3); }
  .how li { display: grid; grid-template-columns: 16px minmax(0, 1fr); gap: var(--space-3); align-items: start; }
  .how li :global(.icon) { color: var(--ok); margin-top: 2px; }
  .how li > span { min-width: 0; overflow-wrap: anywhere; display: -webkit-box; -webkit-line-clamp: 6; line-clamp: 6; -webkit-box-orient: vertical; overflow: hidden; }
  .how small { display: block; font: var(--type-label) / 1.5 var(--font-mono); color: var(--fg-2); overflow-wrap: anywhere; }
  .static { margin-top: var(--space-3); font: var(--text-sm) / 1.6 var(--font-sans); color: var(--fg-3); }
  .fixcard, .how { border-radius: var(--radius-card); }
  @media (max-width: 1000px) {
    .below { grid-template-columns: minmax(0, 1fr); }
  }
</style>
