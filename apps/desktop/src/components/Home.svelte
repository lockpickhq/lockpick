<script lang="ts">
  // The start screen. Before any project: what the app does, one button, and the
  // attacker's path it found in the example app, so a first look already shows the
  // answer the app gives. With projects: all of them, the one that needs you first
  // and large. A folder dropped anywhere on the window starts a scan.
  import { api } from "../lib/api";
  import { fmtAgo, fmtDate } from "../lib/i18n";
  import { trend } from "../lib/overview";
  import { app, t, fail, go, startScan, openProject, refreshProjects, openExample } from "../lib/state.svelte";
  import { clock } from "../lib/clock";
  import { forgetWatch, watch } from "../lib/watch.svelte";
  import type { ProjectEntry } from "../lib/types";
  import { keyLabel } from "../lib/commands";
  import { EXAMPLE_PATH } from "../lib/example-path";
  import { Icon } from "./icons";
  import AttackRoute from "./v2/AttackRoute.svelte";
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

  // Worst grade first: the one to open is at the top, with the newest scan breaking ties.
  const sorted = $derived([...app.projects].sort((a, b) => a.last_score - b.last_score || b.last_scan_at - a.last_scan_at));
  const empty = $derived(app.projects.length === 0);

  let deltas = $state<Record<string, number | null>>({});
  const asked = new Set<string>();
  $effect(() => {
    for (const p of app.projects) {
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

  const example = { finding: { levels: undefined } as never, steps: EXAMPLE_PATH, more: 0 };
</script>

<div class="scroll">
  <div class="page2 home" class:drag={dragging}>
    <section class="hello" class:big={empty}>
      <div>
        <h1>{dragging ? t("home.dropActive") : empty ? t("home.title") : t("home.titleProjects")}</h1>
        {#if empty}<p class="lead">{t("home.lead")}</p>{/if}
      </div>
      <div class="ways">
        <button class="btn lg" onclick={choose} disabled={picking}>
          <Icon name="folder" />{t("home.choose")}<span class="k">{keyLabel("Mod")} O</span>
        </button>
        <button class="btn ghost lg" onclick={() => go("github")}><Icon name="repo" />{t("home.github")}</button>
      </div>
      <p class="hint">
        {t("home.dropHere")}
        <button class="ex" onclick={openExample}>{t("home.exampleCta")}</button>
      </p>
    </section>

    {#if empty}
      <section class="sample" aria-labelledby="sample-h">
        <h2 id="sample-h">{t("home.sampleTitle")}</h2>
        <p>{t("home.sampleLead")}</p>
        <AttackRoute path={example} compact still />
      </section>
      <p class="private"><Icon name="lock" />{t("home.private")}</p>
    {:else}
      <section class="recent" aria-label={t("home.recent")}>
        <ul class="list">
          {#each sorted as p, i (p.id)}
            {@const w = watch.states[p.id]}
            {@const d = deltas[`${p.id}:${p.last_scan_id}`]}
            <li class="tr" class:first={i === 0}>
              <GradeTile grade={p.last_grade} size={i === 0 ? "lg" : "md"} />
              <div class="who">
                <span class="nm">
                  <button class="open" onclick={() => openProject(p)} title={p.name}>{p.name}</button>
                  {#if w}<span class="r-watch" title={t("watch.on")}><Icon name="eye" label={t("watch.on")} /></span>{/if}
                  {#if w?.alert_total}<span class="r-alert">{t("watch.badge", { n: w.alert_total })}</span>{/if}
                </span>
                <span class="src" title={p.path}>{p.path}</span>
              </div>
              <div class="state">
                {#if p.last_worst}<Sev sev={p.last_worst} text={worstText(p)} />{:else}<span class="dim">{t("home.none")}</span>{/if}
                <span class="when" title={fmtDate(app.lang, p.last_scan_at)}>
                  {fmtAgo(app.lang, p.last_scan_at)}
                  {#if d !== null && d !== undefined && d !== 0}
                    · <span class={d > 0 ? "delta-up" : "delta-down"} title={t("home.col30")}>{d > 0 ? "▲" : "▼"} {Math.abs(d)} pts</span>
                  {/if}
                </span>
              </div>
              <span class="score num">{t("ov.of100", { n: p.last_score })}</span>
              <button class="x" onclick={() => forget(p)} aria-label="{t('home.forget')}: {p.name}" title={t("home.forget")}><Icon name="close" /></button>
            </li>
          {/each}
        </ul>
      </section>
    {/if}
  </div>
</div>

<style>
  .scroll { height: 100%; overflow: auto; }
  .home { max-width: 960px; min-height: 100%; display: flex; flex-direction: column; }

  .hello { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: var(--space-3) var(--space-5); }
  h1 { font: var(--weight-strong) var(--text-3xl) / 1.25 var(--font-sans); letter-spacing: -0.015em; }
  .ways { display: flex; flex-wrap: wrap; gap: var(--space-2); }
  .hint { flex-basis: 100%; display: flex; flex-wrap: wrap; gap: var(--space-1) var(--space-4); font-size: var(--text-md); color: var(--fg-3); }
  .ex { color: var(--link); font: inherit; }
  .ex:hover { text-decoration: underline; text-underline-offset: 3px; }

  .hello.big { flex-direction: column; align-items: flex-start; gap: var(--space-4); padding: var(--space-6) 0 var(--space-7); }
  .hello.big h1 { font-size: 40px; line-height: 1.12; letter-spacing: -0.03em; max-width: 20ch; text-wrap: balance; }
  .lead { margin-top: var(--space-3); max-width: 52ch; color: var(--fg-2); font-size: var(--text-xl); line-height: 1.5; text-wrap: pretty; }
  .big .hint { flex-basis: auto; }

  .drag .ways .btn:first-child { outline: 2px solid var(--focus); outline-offset: 3px; }

  .sample { padding-top: var(--space-5); border-top: 1px solid var(--line); }
  .sample h2 { font: var(--weight-strong) var(--text-xl) / 1.3 var(--font-sans); }
  .sample p { margin: var(--space-1) 0 var(--space-5); color: var(--fg-3); }
  @media (max-height: 700px) {
    .hello.big { padding: var(--space-2) 0 var(--space-5); gap: var(--space-3); }
    .hello.big h1 { font-size: 32px; }
    .sample { padding-top: var(--space-4); }
    .sample p { margin-bottom: var(--space-3); }
    .private { padding-top: var(--space-4); }
  }
  .private { display: flex; align-items: center; gap: var(--space-2); margin-top: auto; padding-top: var(--space-6); color: var(--fg-3); font-size: var(--text-sm); }

  .recent { margin-top: var(--space-5); }
  .list { list-style: none; margin: 0; padding: 0; }
  .tr { position: relative; display: grid; grid-template-columns: 30px minmax(0, 1fr) auto 84px 24px; align-items: center; gap: var(--space-4); padding: var(--space-3) var(--space-2); border-top: 1px solid var(--line); }
  .tr:hover { background: var(--hover); }
  .tr.first { grid-template-columns: 88px minmax(0, 1fr) auto 84px 24px; padding: var(--space-5) var(--space-2); gap: var(--space-5); }
  .who { min-width: 0; }
  .nm { display: flex; align-items: center; gap: var(--space-2); min-width: 0; }
  .open { font: var(--weight-medium) var(--type-body) / 1.4 var(--font-sans); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .open:focus-visible { white-space: normal; overflow-wrap: anywhere; text-align: left; }
  .first .open { font: var(--weight-strong) 28px / 1.3 var(--font-sans); letter-spacing: -0.02em; }
  /* The whole row opens the project; the name is the button a keyboard reaches. */
  .open::after { content: ""; position: absolute; inset: 0; }
  .x, .r-watch, .r-alert { position: relative; z-index: 1; }
  .src { display: block; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--fg-3); font: var(--text-sm) / 1.5 var(--font-mono); }
  .state { display: grid; justify-items: end; gap: 2px; }
  .when { color: var(--fg-3); font-size: var(--text-sm); white-space: nowrap; }
  .score { text-align: right; color: var(--fg-2); font-size: var(--text-md); white-space: nowrap; }
  .first .score { font-size: var(--text-lg); color: var(--fg); }
  .r-watch { display: inline-flex; color: var(--ok); }
  .r-alert { font: var(--weight-medium) var(--text-xs) / 1 var(--font-sans); color: var(--sev-high); background: var(--sev-high-bg); border-radius: var(--radius-pill); padding: 4px 8px; white-space: nowrap; }
  .x { display: grid; place-items: center; width: 24px; height: 24px; border-radius: 6px; color: var(--fg-3); }
  .x:hover { color: var(--fg); background: var(--bg-3); }

  @media (max-width: 1100px) {
    .hello.big { padding: var(--space-3) 0 var(--space-5); }
    .hello.big h1 { font-size: 32px; }
  }
  @media (max-width: 720px) {
    .tr, .tr.first { grid-template-columns: 30px minmax(0, 1fr) 24px; gap: var(--space-3); }
    .first :global(.gt-lg) { width: 30px; height: 30px; font-size: var(--type-body); }
    .state, .score { display: none; }
  }
</style>
