<script lang="ts">
  import { api } from "../lib/api";
  import { fmtDate } from "../lib/i18n";
  import { app, t, fail, startScan, openProject, refreshProjects } from "../lib/state.svelte";
  import type { ProjectEntry } from "../lib/types";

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
      <svg class="folder" viewBox="0 0 24 24" aria-hidden="true">
        <path d="M2 5h7l2 2h11v12H2z" fill="none" stroke="currentColor" stroke-width="1.5" />
      </svg>
      <p class="drop-t">{dragging ? t("home.dropActive") : t("home.drop")}</p>
      <div class="drop-or"><span>{t("home.or")}</span></div>
      <button class="btn lg" onclick={choose} disabled={picking}>{t("home.choose")}</button>
      <p class="hint">{t("home.dropHint")}</p>
    </div>
    <p class="private"><span class="lock" aria-hidden="true">■</span>{t("home.private")}</p>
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
          <li>
            <button class="r-main" onclick={() => openProject(p)} title={t("home.open")}>
              <span class="r-grade grade-{p.last_grade.replace('+', 'p')}">{p.last_grade}</span>
              <span class="r-txt">
                <span class="r-name">{p.name}</span>
                <span class="r-path">{p.path}</span>
              </span>
              <span class="r-meta">
                <span>{t("home.findings", { n: p.last_open })}</span>
                <span>{fmtDate(app.lang, p.last_scan_at)}</span>
              </span>
            </button>
            <div class="r-act">
              <button class="btn ghost sm" onclick={() => rescan(p)}>{t("home.rescan")}</button>
              <button class="btn ghost sm x" onclick={() => forget(p)} aria-label="{t('home.forget')}: {p.name}" title={t("home.forget")}>×</button>
            </div>
          </li>
        {/each}
      </ul>
    </section>
  {/if}

  <section class="block">
    <h2 class="eyebrow">{t("home.connect")}</h2>
    <div class="connect">
      <div class="soon" aria-disabled="true">
        <svg viewBox="0 0 24 24" aria-hidden="true"><path fill="currentColor" d="M12 1.5a10.5 10.5 0 0 0-3.3 20.5c.5.1.7-.2.7-.5v-1.8c-2.9.6-3.5-1.4-3.5-1.4-.5-1.2-1.2-1.5-1.2-1.5-1-.6.1-.6.1-.6 1 .1 1.6 1.1 1.6 1.1.9 1.6 2.5 1.1 3.1.9.1-.7.4-1.1.7-1.4-2.3-.3-4.8-1.2-4.8-5.2 0-1.1.4-2.1 1.1-2.8-.1-.3-.5-1.4.1-2.8 0 0 .9-.3 2.9 1.1a10 10 0 0 1 5.2 0c2-1.4 2.9-1.1 2.9-1.1.6 1.4.2 2.5.1 2.8.7.7 1.1 1.7 1.1 2.8 0 4-2.5 4.9-4.8 5.2.4.3.7 1 .7 1.9v2.9c0 .3.2.6.7.5A10.5 10.5 0 0 0 12 1.5Z" /></svg>
        <div><p class="c-t">{t("home.github")} <span class="tag">{t("home.soon")}</span></p><p>{t("home.githubd")}</p></div>
      </div>
      <div class="soon" aria-disabled="true">
        <svg viewBox="0 0 24 24" aria-hidden="true"><path fill="currentColor" d="M12 21s-8.5-5.2-8.5-11.2A4.8 4.8 0 0 1 12 6.6a4.8 4.8 0 0 1 8.5 3.2C20.5 15.8 12 21 12 21Z" /></svg>
        <div><p class="c-t">{t("home.lovable")} <span class="tag">{t("home.soon")}</span></p><p>{t("home.lovabled")}</p></div>
      </div>
    </div>
  </section>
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
  .folder { width: 28px; height: 28px; color: var(--fg-3); }
  .drop.active .folder { color: var(--fg); }
  .drop-t { margin-top: 12px; font: 400 16px/1.3 var(--mono); letter-spacing: -0.01em; }
  .drop-or { margin: 14px 0; font: 400 11.5px/1 var(--mono); color: var(--fg-3); }
  .hint { margin-top: 14px; font-size: 12.5px; color: var(--fg-3); }
  .private { display: flex; align-items: center; gap: 8px; margin-top: 12px; font: 400 12px/1.4 var(--mono); color: var(--fg-2); }
  .lock { color: var(--ok); font-size: 9px; }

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
  .r-name { font: 500 13.5px/1.2 var(--mono); }
  .r-path { font: 400 11.5px/1.2 var(--mono); color: var(--fg-3); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .r-meta { display: flex; flex-direction: column; align-items: flex-end; gap: 3px; font: 400 11.5px/1.2 var(--mono); color: var(--fg-3); flex: none; }
  .r-act { display: flex; gap: 6px; padding: 0 8px; }
  .x { width: 28px; padding: 0; font-size: 15px; }

  .connect { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
  .soon { display: flex; gap: 14px; padding: 16px; border: 1px solid var(--line); color: var(--fg-3); }
  .soon svg { width: 20px; height: 20px; flex: none; margin-top: 1px; }
  .c-t { font: 500 13.5px/1.4 var(--sans); color: var(--fg-2); display: flex; align-items: center; gap: 8px; }
  .soon p:not(.c-t) { font-size: 12.5px; margin-top: 2px; }
</style>
