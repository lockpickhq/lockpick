<script lang="ts">
  import { api } from "../lib/api";
  import { fmtDate } from "../lib/i18n";
  import { app, t, fail, startScan, openProject, refreshProjects, openExample } from "../lib/state.svelte";
  import { forgetWatch, watch } from "../lib/watch.svelte";
  import type { ProjectEntry } from "../lib/types";
  import { keyLabel } from "../lib/commands";
  import { Icon } from "./icons";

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

  async function rescan(p: ProjectEntry) {
    try {
      await startScan(await api.inspectFolder(p.path));
    } catch (e) {
      fail(e);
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
</script>

<div class="page">
  <section class="hero">
    <p class="eyebrow">{t("home.eyebrow")}</p>
    <h1>{t("home.title")}</h1>
    <p class="lead">{t("home.lead")}</p>
  </section>

  <section class="drop" class:active={dragging} aria-live="polite">
    <div class="drop-in">
      <span class="folder"><Icon name="folder" size={20} /></span>
      <p class="drop-t">{dragging ? t("home.dropActive") : t("home.drop")}</p>
      <div class="drop-or"><span>{t("home.or")}</span></div>
      <button class="btn lg" onclick={choose} disabled={picking}><Icon name="folder" />{t("home.choose")}<span class="keys"><kbd class="onbtn">{keyLabel("Mod")}</kbd><kbd class="onbtn">O</kbd></span></button>
      <p class="hint">{t("home.dropHint")}</p>
    </div>
    <p class="private"><Icon name="lock" />{t("home.private")}</p>
  </section>

  <section class="example">
    <div>
      <p class="ex-t">{t("home.exampleTitle")}</p>
      <p class="ex-d">{t("home.exampleBody")}</p>
    </div>
    <button class="btn ghost" onclick={openExample}><Icon name="proof" />{t("home.exampleCta")}</button>
  </section>

  <ol class="steps">
    <li><span class="num">01</span><div><p class="st">{t("home.step1")}</p><p>{t("home.step1d")}</p></div></li>
    <li><span class="num">02</span><div><p class="st">{t("home.step2")}</p><p>{t("home.step2d")}</p></div></li>
    <li><span class="num">03</span><div><p class="st">{t("home.step3")}</p><p>{t("home.step3d")}</p></div></li>
  </ol>

  {#if app.projects.length}
    <section class="block">
      <h2 class="eyebrow">{t("home.recent")}</h2>
      <ul class="recent">
        {#each app.projects.slice(0, 6) as p (p.id)}
          {@const w = watch.states[p.id]}
          <li>
            <button class="r-main" onclick={() => openProject(p)} title={t("home.open")}>
              <span class="r-grade grade-{p.last_grade.replace('+', 'p')}">{p.last_grade}</span>
              <span class="r-txt">
                <span class="r-name">
                  {p.name}
                  {#if w}<span class="r-watch" title={t("watch.on")}><Icon name="eye" label={t("watch.on")} /></span>{/if}
                  {#if w?.alert_total}<span class="r-alert">{t("watch.badge", { n: w.alert_total })}</span>{/if}
                </span>
                <span class="r-path">{p.path}</span>
              </span>
              <span class="r-meta">
                <span>{t("home.findings", { n: p.last_open })}</span>
                <span>{fmtDate(app.lang, p.last_scan_at)}</span>
              </span>
            </button>
            <div class="r-act">
              <button class="btn ghost sm" onclick={() => rescan(p)}><Icon name="rescan" />{t("home.rescan")}</button>
              <button class="btn ghost sm icon-only" onclick={() => forget(p)} aria-label="{t('home.forget')}: {p.name}" title={t("home.forget")}><Icon name="close" /></button>
            </div>
          </li>
        {/each}
      </ul>
    </section>
  {/if}

</div>

<style>
  .page { overflow: auto; height: 100%; padding: 56px 64px 64px; max-width: 1040px; }
  .hero h1 { font: 400 34px/1.1 var(--mono); letter-spacing: -0.035em; margin-top: 14px; text-wrap: balance; }
  .lead { margin-top: 14px; font-size: 15.5px; color: var(--fg-2); max-width: 64ch; }

  .drop { margin-top: 32px; }
  .drop-in {
    display: flex; flex-direction: column; align-items: center; text-align: center;
    padding: 40px 24px 32px; border: 1px dashed var(--line-2); background: var(--bg-1);
    transition: border-color 0.12s, background 0.12s;
  }
  .drop.active .drop-in { border-color: var(--fg); border-style: solid; background: var(--bg-2); }
  .folder { display: inline-flex; color: var(--fg-3); }
  .drop.active .folder { color: var(--fg); }
  .drop-t { margin-top: 12px; font: 400 16px/1.3 var(--mono); letter-spacing: -0.01em; }
  .drop-or { margin: 14px 0; font: 400 11.5px/1 var(--mono); color: var(--fg-3); }
  .hint { margin-top: 14px; font-size: 12.5px; color: var(--fg-3); }
  .private { display: flex; align-items: center; gap: 8px; margin-top: 12px; font: 400 12px/1.4 var(--mono); color: var(--fg-2); }
  .private :global(.icon) { color: var(--ok); }
  .keys { display: inline-flex; gap: 2px; margin-left: 4px; }
  .onbtn { background: transparent; color: inherit; border-color: color-mix(in srgb, currentColor 40%, transparent); }
  .example { margin-top: 12px; display: flex; align-items: center; justify-content: space-between; gap: 20px; padding: 16px 18px; border: 1px solid var(--line); }
  .ex-t { font: 500 var(--text-lg) / 1.4 var(--sans); }
  .ex-d { margin-top: 2px; color: var(--fg-2); font-size: var(--text-md); max-width: 62ch; }

  .steps { list-style: none; padding: 0; margin: 40px 0 0; display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); border-top: 1px solid var(--line); }
  .steps li { display: flex; gap: 14px; padding: 20px 20px 0 0; }
  .steps li + li { padding-left: 20px; border-left: 1px solid var(--line); }
  .num { font: 400 12px/1 var(--mono); color: var(--fg-3); padding-top: 4px; }
  .st { font: 500 14.5px/1.4 var(--sans); }
  .steps p:not(.st) { color: var(--fg-2); font-size: 13px; margin-top: 2px; }

  .block { margin-top: 48px; }
  .block > .eyebrow { margin-bottom: 12px; }
  .recent { border-top: 1px solid var(--line); }
  .recent li { display: flex; align-items: center; border-bottom: 1px solid var(--line); }
  .r-main { flex: 1; min-width: 0; display: flex; align-items: center; gap: 16px; padding: 12px 8px; }
  .r-main:hover { background: var(--bg-1); }
  .r-grade { width: 34px; height: 34px; display: grid; place-items: center; border: 1px solid currentColor; font: 500 14px/1 var(--mono); flex: none; }
  .r-txt { display: flex; flex-direction: column; min-width: 0; gap: 3px; flex: 1; }
  .r-name { font: 500 13.5px/1.2 var(--mono); display: inline-flex; align-items: center; gap: 8px; }
  .r-watch { display: inline-flex; color: var(--ok); }
  .r-alert { font: 400 var(--text-2xs) / 1 var(--mono); color: var(--sev-high); border: 1px solid color-mix(in srgb, var(--sev-high) 45%, transparent); padding: 3px 5px; }
  .r-path { font: 400 11.5px/1.2 var(--mono); color: var(--fg-3); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .r-meta { display: flex; flex-direction: column; align-items: flex-end; gap: 3px; font: 400 11.5px/1.2 var(--mono); color: var(--fg-3); flex: none; }
  .r-act { display: flex; gap: 6px; padding: 0 8px; }

</style>
