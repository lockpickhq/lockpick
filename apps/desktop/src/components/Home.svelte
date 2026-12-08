<script lang="ts">
  // The start screen (DK1): two ways in (a folder on this computer, or GitHub), the
  // recent projects, and the example app for a first look. A folder dropped anywhere
  // on the window lights the folder card.
  import { api } from "../lib/api";
  import { fmtAgo, fmtDate } from "../lib/i18n";
  import { trend } from "../lib/overview";
  import { app, t, fail, startScan, openProject, refreshProjects, openExample } from "../lib/state.svelte";
  import { clock } from "../lib/clock";
  import { forgetWatch, watch } from "../lib/watch.svelte";
  import type { ProjectEntry } from "../lib/types";
  import { keyLabel } from "../lib/commands";
  import { Icon } from "./icons";
  import GradeTile from "./v2/GradeTile.svelte";
  import Sev from "./v2/Sev.svelte";

  let { dragging = false }: { dragging?: boolean } = $props();
  let picking = $state(false);

  async function choose() {
    if (picking) return;
    picking = true;
    try {
      const f = await api.pickFolder();
      if (f) await startScan(f);
    } catch (e) {
      fail(e);
    } finally {
      picking = false;
    }
  }

  async function forget(p: ProjectEntry) {
    try {
      await api.forget(p.id);
      forgetWatch(p.id);
      if (app.folder?.project_id === p.id) {
        app.folder = null;
        app.report = null;
      }
      await refreshProjects();
    } catch (e) {
      fail(e);
    }
  }

  // The 30-day change of each listed project, from its history.
  const recent = $derived(app.projects.slice(0, 6));
  let deltas = $state<Record<string, number | null>>({});
  const asked = new Set<string>();
  $effect(() => {
    for (const p of recent) {
      const key = `${p.id}:${p.last_scan_id}`;
      if (asked.has(key)) continue;
      asked.add(key);
      api.history(p.id).then(
        (h) => (deltas[key] = trend(h, clock.now())?.delta ?? null),
        () => {},
      );
    }
  });

  function worstText(p: ProjectEntry): string {
    return p.last_worst ? t(`home.worst.${p.last_worst}` as "home.worst.critical", { n: p.last_worst_count ?? 0 }) : "";
  }
</script>

<div class="scroll">
  <div class="page2">
    <section class="hello">
      <p class="label">{t("nav.home")}</p>
      <h1 class="title">{t("home.title")}</h1>
      <p class="lead">{t("home.lead")}</p>
    </section>

    <div class="ways">
      <button class="way" class:focus={dragging} onclick={choose} disabled={picking} aria-describedby="way-folder-d">
        <span class="ic"><Icon name="folder" size={20} /></span>
        <span class="body">
          <span class="title">{dragging ? t("home.dropActive") : t("home.choose")}</span>
          <span class="p" id="way-folder-d">{t("home.chooseBody")}</span>
        </span>
        <span class="go"><span>{t("home.dropHere")}</span><span class="kbd">{keyLabel("Mod")} O</span></span>
      </button>
      <div class="way off" aria-describedby="way-gh-d">
        <span class="ic"><Icon name="repo" size={20} /></span>
        <span class="corner tag">{t("home.soon")}</span>
        <span class="body">
          <span class="title">{t("home.github")}</span>
          <span class="p" id="way-gh-d">{t("home.githubBody")}</span>
        </span>
        <span class="go"><span>{t("home.githubKey")}</span></span>
      </div>
    </div>

    <p class="example">
      <Icon name="proof" /><span>{t("home.exampleTitle")}</span>
      <button class="linkish ex" onclick={openExample}>{t("home.exampleCta")}</button>
    </p>

    {#if recent.length}
      <section class="recent" aria-labelledby="recent-h">
        <div class="section-head"><h2 class="label strong" id="recent-h">{t("home.recent")}</h2></div>
        <div class="table" role="table" aria-labelledby="recent-h">
          <div class="tr th label" role="row">
            <span role="columnheader"><span class="sr">{t("home.colGrade")}</span></span>
            <span role="columnheader">{t("home.colProject")}</span>
            <span role="columnheader">{t("home.colSource")}</span>
            <span role="columnheader">{t("home.colWorst")}</span>
            <span role="columnheader">{t("home.col30")}</span>
            <span role="columnheader">{t("home.colScanned")}</span>
            <span role="columnheader"><span class="sr">{t("home.forget")}</span></span>
          </div>
          {#each recent as p (p.id)}
            {@const w = watch.states[p.id]}
            {@const d = deltas[`${p.id}:${p.last_scan_id}`]}
            <div class="tr" role="row">
              <span role="cell"><GradeTile grade={p.last_grade} size="sm" /></span>
              <span role="cell" class="nm">
                <button class="open" onclick={() => openProject(p)} title={t("home.open")}>{p.name}</button>
                {#if w}<span class="r-watch" title={t("watch.on")}><Icon name="eye" label={t("watch.on")} /></span>{/if}
                {#if w?.alert_total}<span class="r-alert">{t("watch.badge", { n: w.alert_total })}</span>{/if}
              </span>
              <span role="cell" class="src" title={p.path}><Icon name="folder" /><span>{p.path}</span></span>
              <span role="cell">{#if p.last_worst}<Sev sev={p.last_worst} text={worstText(p)} />{:else}<span class="dim mono">{t("home.none")}</span>{/if}</span>
              <span role="cell">
                {#if d === null || d === undefined}<span class="dim mono">—</span>
                {:else if d > 0}<span class="delta-up">▲ {d}</span>
                {:else if d < 0}<span class="delta-down">▼ {-d}</span>
                {:else}<span class="dim mono">= 0</span>{/if}
              </span>
              <span role="cell" class="when" title={fmtDate(app.lang, p.last_scan_at)}>{fmtAgo(app.lang, p.last_scan_at)}</span>
              <span role="cell" class="act">
                <button class="x" onclick={() => forget(p)} aria-label="{t('home.forget')}: {p.name}" title={t("home.forget")}><Icon name="close" /></button>
              </span>
            </div>
          {/each}
        </div>
      </section>
    {/if}

    <p class="cli">
      <span>{t("home.cli")}</span>
      <span><code>lockpick</code> {t("home.cliHome")}</span>
      <span><code>lockpick scan</code> {t("home.cliScan")}</span>
      <span><code>lockpick ui</code> {t("home.cliUi")}</span>
    </p>
  </div>
</div>

<style>
  .scroll { height: 100%; overflow: auto; }
  .hello { padding: var(--space-4) 0 var(--space-6); }
  .hello .title { margin-top: 6px; }
  .lead { color: var(--fg-2); margin-top: var(--space-2); max-width: 60ch; }
  .strong { color: var(--fg); }

  .ways { display: grid; grid-template-columns: 1fr 1fr; gap: var(--grid-gutter); }
  .way {
    position: relative; display: grid; grid-template-rows: auto 1fr auto; gap: var(--space-3); min-height: 212px;
    padding: var(--space-5); border: 1px solid var(--line-2); background: var(--bg-1); text-align: left; color: var(--fg);
  }
  button.way:hover:not(:disabled), .way.focus { border-color: var(--key); }
  .way.focus { box-shadow: inset 0 0 0 1px var(--key); }
  .way.off { color: var(--fg-2); }
  .way.off .title { color: var(--fg-2); }
  .ic { display: grid; place-items: center; width: 40px; height: 40px; border: 1px solid var(--line-2); background: var(--bg-2); color: var(--fg); }
  .body { display: block; }
  .body .title { display: block; margin-top: var(--space-3); }
  .body .p { display: block; margin-top: var(--space-2); color: var(--fg-2); max-width: 44ch; }
  .go { display: flex; align-items: center; justify-content: space-between; gap: var(--space-3); padding-top: var(--space-3); border-top: 1px dashed var(--line-2); font: var(--type-label) / 1.4 var(--font-mono); color: var(--fg-3); }
  .kbd { font: var(--weight-medium) var(--type-label) / 1 var(--font-mono); padding: 3px 5px; border: 1px solid var(--line-2); color: var(--fg-3); white-space: nowrap; }
  .corner { position: absolute; top: var(--space-5); right: var(--space-5); }

  .example { display: flex; align-items: center; gap: var(--space-2); margin-top: var(--space-4); color: var(--fg-2); }
  .example :global(.icon) { color: var(--fg-3); }
  .ex { color: var(--key); font: inherit; }
  .ex:hover { text-decoration: underline; }

  .recent { margin-top: var(--space-6); }
  .table { border: 1px solid var(--line); }
  .tr { display: grid; grid-template-columns: 32px minmax(0, 1.4fr) minmax(0, 1fr) 132px 64px 112px 24px; align-items: center; gap: var(--space-4); height: var(--grid-row); padding: 0 var(--space-4); border-top: 1px solid var(--line); }
  .tr:first-child { border-top: 0; }
  .tr.th { height: 32px; background: var(--bg-1); }
  .tr:not(.th):hover { background: var(--bg-1); }
  .nm { display: flex; align-items: center; gap: var(--space-2); min-width: 0; }
  .open { font: var(--weight-medium) var(--type-body) / 1 var(--font-mono); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .open:hover { color: var(--key); }
  /* The whole row opens the project; the name is the button a keyboard reaches. */
  .open::after { content: ""; position: absolute; inset: 0; }
  .tr { position: relative; }
  .x, .r-watch, .r-alert { position: relative; z-index: 1; }
  .src { display: flex; align-items: center; gap: var(--space-2); color: var(--fg-2); font: var(--type-body) / 1 var(--font-mono); min-width: 0; }
  .src span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .src :global(.icon) { color: var(--fg-3); flex: none; }
  .when { color: var(--fg-3); font: var(--type-body) / 1 var(--font-mono); white-space: nowrap; }
  .r-watch { display: inline-flex; color: var(--ok); }
  .r-alert { font: var(--type-label) / 1 var(--font-mono); color: var(--sev-high); border: 1px solid color-mix(in srgb, var(--sev-high) 45%, transparent); padding: 3px 5px; white-space: nowrap; }
  .act { display: flex; justify-content: flex-end; }
  .x { display: grid; place-items: center; width: 24px; height: 24px; color: var(--fg-3); }
  .x:hover { color: var(--fg); background: var(--bg-3); }

  .cli { margin-top: var(--space-5); display: flex; flex-wrap: wrap; gap: var(--space-2) var(--space-5); font: var(--type-label) / 1.5 var(--font-mono); color: var(--fg-3); }
  .cli code { color: var(--fg-2); }
</style>
