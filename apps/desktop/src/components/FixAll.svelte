<script lang="ts">
  // "Fix all" (DK3): every automatic fix of the project, reviewed file by file.
  // Rejecting a file leaves out the rules whose fixes it holds (a rule's patches
  // go together), and the plan is made again for what is kept: the prediction and
  // the token always belong to exactly what "Apply" writes, in one transaction.
  import { onMount } from "svelte";
  import { api } from "../lib/api";
  import { catLabel } from "../lib/labels";
  import { app, t, go, fail, applyFixResult, toast } from "../lib/state.svelte";
  import type { FixAllPreview, PullResult } from "../lib/types";
  import { keyLabel } from "../lib/commands";
  import { Icon } from "./icons";
  import Diff from "./Diff.svelte";
  import GradeTile from "./v2/GradeTile.svelte";
  import Sev from "./v2/Sev.svelte";

  let full = $state<FixAllPreview | null>(null);
  let current = $state<FixAllPreview | null>(null);
  let kept = $state<string[]>([]);
  let at = $state(0);
  let busy = $state<"loading" | "planning" | "applying" | null>("loading");
  /** DK6: on a repository downloaded from GitHub, "Fix all" opens a pull request instead. */
  let pull = $state<PullResult | null>(null);
  let seq = 0;

  const folder = app.folder;
  const remote = folder?.remote?.sha ? folder.remote : null;
  const files = $derived(full?.patches ?? []);
  const accepted = (rules: string[]) => rules.every((r) => kept.includes(r));
  const nAccepted = $derived(files.filter((p) => accepted(p.rules)).length);
  const file = $derived(files[at] ?? null);
  const shown = $derived(file ? (current?.patches.find((p) => p.file === file.file) ?? file) : null);
  const keptAll = $derived(!!full && full.rules.every((r) => kept.includes(r)));
  const sevOf = (rule: string) => app.report?.findings.find((f) => f.rule_id === rule)?.severity ?? "info";
  const titleOf = (rule: string) => app.report?.findings.find((f) => f.rule_id === rule)?.title[app.lang] ?? rule;
  const dir = (path: string) => (path.includes("/") ? path.slice(0, path.lastIndexOf("/") + 1) : "./");
  const base = (path: string) => path.slice(path.lastIndexOf("/") + 1);
  const changed = $derived(
    current ? current.predicted.categories.filter((c) => c.score !== current!.before.categories.find((b) => b.id === c.id)?.score) : [],
  );
  const canApply = $derived(!!current && current.ready && !!current.token && busy === null);

  onMount(async () => {
    if (!folder) return;
    try {
      const p = await api.fixAllPreview(folder.path);
      full = current = p;
      kept = [...p.rules];
    } catch (e) {
      fail(e);
    } finally {
      busy = null;
    }
  });

  async function replan() {
    if (!folder || !full) return;
    const mine = ++seq;
    if (keptAll) {
      current = full;
      busy = null;
      return;
    }
    busy = "planning";
    try {
      const p = await api.fixAllPreview(folder.path, kept);
      if (mine === seq) current = p;
    } catch (e) {
      if (mine === seq) fail(e);
    } finally {
      if (mine === seq) busy = null;
    }
  }

  function toggle(rules: string[], on: boolean) {
    kept = on ? [...new Set([...kept, ...rules])] : kept.filter((r) => !rules.includes(r));
    replan();
  }

  async function openPr() {
    if (!folder || !remote || !current || !canApply) return;
    busy = "applying";
    try {
      pull = await api.githubOpenPr(folder.path, keptAll ? undefined : kept, current.token, app.lang);
      busy = null;
    } catch (e) {
      fail(e);
      busy = null;
      replan();
    }
  }

  async function apply() {
    if (remote) return openPr();
    if (!folder || !current || !canApply) return;
    const before = app.report?.findings ?? [];
    const from = current.before.overall;
    busy = "applying";
    try {
      const res = await api.fixAllApply(folder.path, keptAll ? undefined : kept, current.token);
      applyFixResult(before, res);
      toast(t("fa.done", { n: res.verified.length, a: from ?? 0, b: res.report.score }));
      go("overview");
    } catch (e) {
      fail(e);
      busy = null;
      // The project may have changed: plan again from what is on disk.
      replan();
    }
  }

  // S3: Ctrl+Enter never writes on its own. A key handled elsewhere (the
  // palette's Enter) or pressed behind a dialog does nothing; otherwise it
  // first moves the focus to the button, and only a key on the focused
  // button writes.
  function onKey(e: KeyboardEvent) {
    if (e.key !== "Enter" || !(e.ctrlKey || e.metaKey)) return;
    if (e.defaultPrevented || document.querySelector("dialog[open]")) return;
    const btn = document.querySelector<HTMLButtonElement>(".fa button[data-apply]");
    if (!btn || btn.disabled) return;
    e.preventDefault();
    if (document.activeElement === btn) apply();
    else btn.focus();
  }
  function onListKey(e: KeyboardEvent) {
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    e.preventDefault();
    at = Math.max(0, Math.min(files.length - 1, at + (e.key === "ArrowDown" ? 1 : -1)));
    queueMicrotask(() => document.querySelector<HTMLElement>(`#fa-file-${at}`)?.focus());
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="fa">
  <header class="head">
    <div>
      <h1 class="title">
        {#if current}{t("fa.title", { n: current.closes, f: t("fa.files", { n: nAccepted }) })}{:else}{t("nav.fixAll")}{/if}
      </h1>
      <p class="lead">{t("fa.lead")}</p>
    </div>
    {#if current && full && files.length}
      <div class="pred" aria-live="polite" role="group" aria-label={t("fa.predicted")}>
        <span class="plab">{t("fa.predicted")}</span>
        <div class="grades">
          <GradeTile grade={current.before.grade} />
          <span class="n">{current.before.overall}</span>
          <Icon name="arrow" />
          <GradeTile grade={current.predicted.grade} />
          <span class="n to">{current.predicted.overall}</span>
          {#if busy === "planning"}<span class="spin" aria-hidden="true"></span>{/if}
        </div>
      </div>
    {/if}
  </header>

  {#if busy === "loading"}
    <p class="wait" role="status"><span class="spin"></span> {t("fa.loading")}</p>
  {:else if !full || !files.length}
    <p class="wait">{t("fa.none")}</p>
  {:else}
    <div class="cols3">
      <section class="files" aria-labelledby="fa-files-h">
        <h2 class="label" id="fa-files-h">{t("fa.filesLabel")}</h2>
        <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
        <ul onkeydown={onListKey}>
          {#each files as p, i (p.file)}
            {@const on = accepted(p.rules)}
            <li class:sel={i === at} class:off={!on}>
              <input type="checkbox" checked={on} aria-label="{t('fa.accept')}: {p.file}" onchange={(e) => toggle(p.rules, e.currentTarget.checked)} disabled={busy === "applying"} />
              <button id="fa-file-{i}" class="fbtn" aria-current={i === at ? "true" : undefined} onclick={() => (at = i)} title={p.file}>
                <span class="fname">{base(p.file)}</span>
                <span class="fcount"><span class="add">+{p.added}</span>{#if p.removed}<span class="del"> −{p.removed}</span>{/if}</span>
                <span class="fdir"><Sev sev={sevOf(p.rules[0])} dot />{dir(p.file)}{p.created ? ` · ${t("fa.new")}` : ""}{!on ? ` · ${t("fa.rejectedTag")}` : ""}</span>
              </button>
            </li>
          {/each}
        </ul>
      </section>

      <section class="center" aria-labelledby="fa-file-h">
        {#if file && shown}
          {@const on = accepted(file.rules)}
          {@const others = files.filter((p) => p !== file && p.rules.some((r) => file.rules.includes(r)))}
          <div class="fhead">
            <Icon name="file" />
            <h2 id="fa-file-h" class="sel">{file.file}</h2>
          </div>
          <p class="why">{file.rules.map(titleOf).join(" · ")}</p>
          {#if others.length}<p class="shared">{t("fa.sharedWith", { files: others.map((p) => base(p.file)).join(", ") })}</p>{/if}
          <div class="dbox">
            <div class="dbar">
              <span class="mono dim">{file.file}{file.created ? ` (${t("fa.new")})` : ""}</span>
              <div class="seg" role="group" aria-label={file.file}>
                <button aria-pressed={on} onclick={() => toggle(file.rules, true)} disabled={busy === "applying"}>{t("fa.accept")}</button>
                <button aria-pressed={!on} onclick={() => toggle(file.rules, false)} disabled={busy === "applying"}>{t("fa.reject")}</button>
              </div>
            </div>
            <Diff diff={shown.diff} reveal={(i) => api.fixReveal(folder!.path, current!.token, i, { rules: keptAll ? undefined : kept })} />
          </div>
          {#if on && current?.ready}
            <p class="checked">{t("fa.checked", { rules: file.rules.join(", ") })}</p>
          {/if}
        {/if}
      </section>

      <aside class="right" aria-label={t("fa.rightLabel")}>
        {#if current}
          {#if changed.length}
            <h2 class="label">{t("fa.byArea")}</h2>
            <ul class="cats">
              {#each changed as c (c.id)}
                <li><span>{catLabel(app.lang, c.id)}</span><span class="mono"><b>{current.before.categories.find((b) => b.id === c.id)?.score}</b> → <span class="to">{c.score}</span></span></li>
              {/each}
            </ul>
          {/if}
          {#if current.conflicts.length}
            {#each current.conflicts as c (c.file)}<p class="warn" role="alert">{t("fa.conflict", { file: c.file, rules: c.rules.join(", ") })}</p>{/each}
          {:else if current.token && !current.ready}
            <p class="warn" role="alert">{t("fa.notReady")}</p>
          {/if}
          {#if current.notes.length || current.manual}
            <h2 class="label yours">{t("fa.yours", { n: current.notes.length + (current.manual ? 1 : 0) })}</h2>
            {#each current.notes as n, i (i)}
              <div class="note panel2"><b>{titleOf(n.rule_id)}</b><p>{n.text[app.lang]}</p></div>
            {/each}
            {#if current.manual}
              <div class="note panel2"><p>{t("fa.manual", { n: current.manual })}</p><button class="linkish" onclick={() => go("report")}>{t("nav.findings")} →</button></div>
            {/if}
          {/if}
        {/if}
      </aside>
    </div>
  {/if}

  <footer class="bar">
    {#if current && (current.notes.length || current.manual)}
      <button class="linkish yourslink" onclick={() => document.querySelector(".fa .right .yours")?.scrollIntoView({ block: "start" })}>{t("fa.yours", { n: current.notes.length + (current.manual ? 1 : 0) })} ↓</button>
    {/if}
    {#if pull && remote}
      <p class="done" role="status"><Icon name="pr" />{t("fa.prOpened", { n: pull.number, branch: pull.branch })}</p>
      <button class="btn lg" onclick={() => api.githubOpenPull(remote.full_name, pull!.number).catch(fail)}><Icon name="external" />{t("fa.prView")}</button>
      <button class="btn ghost lg" onclick={() => go("overview")}>{t("fa.prBack")}</button>
    {:else if remote}
      <button class="btn lg" data-apply onclick={apply} disabled={!canApply}>
        {#if busy === "applying"}<span class="spin"></span>{:else}<Icon name="pr" />{/if}
        {t("fa.pr", { n: nAccepted, total: files.length })}<span class="k" aria-hidden="true">{keyLabel("Mod")} ↵</span>
      </button>
      <button class="btn ghost lg" onclick={() => go("overview")} disabled={busy === "applying"}>{t("fa.cancel")}</button>
      <p class="fine">{busy === "applying" ? t("fa.prOpening") : t("fa.prWhere", { repo: remote.full_name, branch: remote.branch })}<br />{t("fa.prExact")}</p>
    {:else}
      <button class="btn lg" data-apply onclick={apply} disabled={!canApply}>
        {#if busy === "applying"}<span class="spin"></span>{:else}<Icon name="check" />{/if}
        {t("fa.apply", { n: nAccepted, total: files.length })}<span class="k" aria-hidden="true">{keyLabel("Mod")} ↵</span>
      </button>
      <button class="btn ghost lg" onclick={() => go("overview")} disabled={busy === "applying"}>{t("fa.cancel")}</button>
      <p class="fine">{busy === "applying" ? t("fa.applying") : t("fa.allOrNothing")}<br />{t("fa.backup")}</p>
    {/if}
  </footer>
</div>

<style>
  .fa { display: grid; grid-template-rows: auto minmax(0, 1fr) auto; grid-template-columns: minmax(0, 1fr); height: 100%; min-height: 0; }
  .head { display: flex; justify-content: space-between; align-items: flex-end; gap: var(--space-5); padding: var(--space-5) var(--space-6) var(--space-4); border-bottom: 1px solid var(--line); }
  .head .title { font-size: var(--text-3xl); }
  .lead { color: var(--fg-2); margin-top: var(--space-2); }
  .yourslink { display: none; }
  @media (max-width: 1100px) { .yourslink { display: inline; order: 3; white-space: nowrap; } }
  .pred { display: grid; justify-items: end; gap: var(--space-1); flex: none; }
  .plab { font-size: var(--text-sm); color: var(--fg-3); }
  .wait { padding: var(--space-6) var(--grid-margin); color: var(--fg-2); }
  .cols3 { display: grid; grid-template-columns: 264px minmax(0, 1fr) 280px; min-height: 0; }
  .files, .center, .right { min-height: 0; overflow: auto; }
  .files { border-right: 1px solid var(--line); padding: var(--space-4) 0; }
  .files .label { padding: 0 var(--space-4) var(--space-3); }
  .files ul { padding: 0 var(--space-2); }
  .files li { display: grid; grid-template-columns: 32px minmax(0, 1fr); align-items: start; border-radius: var(--radius-control); }
  .files li.sel { background: var(--bg-2); }
  /* 16px box with a clear 24px circle around it (WCAG 2.5.8 spacing): the column keeps the file button out of it. */
  .files input { margin: 12px 0 0 8px; accent-color: var(--key); width: 16px; height: 16px; }
  .fbtn { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 2px var(--space-2); padding: 10px var(--space-4) 10px var(--space-2); text-align: left; min-width: 0; }
  .fname { font: var(--weight-medium) var(--type-small) / 1.4 var(--font-mono); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .off .fname { color: var(--fg-3); }
  .fcount { font: var(--type-label) / 1.8 var(--font-sans); color: var(--fg-3); font-variant-numeric: tabular-nums; }
  .fcount .add { color: var(--add); }
  .fcount .del { color: var(--del); }
  .fdir { grid-column: 1 / -1; display: flex; align-items: center; gap: 6px; font: var(--text-xs) / 1.4 var(--font-mono); color: var(--fg-3); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .center { padding: var(--space-4) var(--space-5); display: grid; gap: var(--space-3); align-content: start; }
  .fhead { display: flex; align-items: center; gap: var(--space-2); flex-wrap: wrap; }
  .fhead h2 { font: var(--weight-strong) var(--type-body) / 1.4 var(--font-sans); overflow-wrap: anywhere; }
  .why { color: var(--fg-2); }
  .shared { font: var(--text-sm) / 1.5 var(--font-sans); color: var(--fg-3); }
  .dbox { border: 1px solid var(--line); border-radius: 10px; overflow: hidden; background: var(--bg-1); min-width: 0; }
  .dbar { display: flex; justify-content: space-between; align-items: center; gap: var(--space-3); padding: var(--space-2) var(--space-3); border-bottom: 1px solid var(--line); font-size: var(--type-label); }
  .dbar .mono { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .seg { display: inline-flex; gap: 2px; padding: 2px; border: 1px solid var(--line); border-radius: var(--radius-control); }
  .seg button { padding: 4px var(--space-3); min-height: 24px; border-radius: 6px; font: var(--text-sm) / 1 var(--font-sans); color: var(--fg-2); }
  .seg button[aria-pressed="true"] { background: var(--bg-3); color: var(--fg); }
  .checked { font: var(--text-sm) / 1.6 var(--font-sans); color: var(--fg-3); }
  .right { border-left: 1px solid var(--line); padding: var(--space-4); display: grid; grid-template-columns: minmax(0, 1fr); gap: var(--space-3); align-content: start; }
  .note p { overflow-wrap: anywhere; }
  .grades { display: flex; align-items: center; gap: var(--space-2); font: var(--type-title) / 1 var(--font-sans); font-variant-numeric: tabular-nums; }
  .grades .n { color: var(--fg-2); }
  .to { color: var(--ok); }
  .cats li { display: flex; justify-content: space-between; padding: 3px 0; }
  .cats b { font-weight: var(--weight-medium); }
  .warn { color: var(--sev-high); font-size: var(--type-label); line-height: 1.5; }
  .yours { margin-top: var(--space-3); }
  .note { padding: var(--space-3); display: grid; gap: var(--space-2); }
  .note b { font: var(--weight-medium) var(--text-sm) / 1.4 var(--font-sans); }
  .note p { color: var(--fg-2); font: var(--text-sm) / 1.55 var(--font-sans); }
  .note .linkish { justify-self: start; font-size: var(--type-label); }
  .bar { display: flex; align-items: center; gap: var(--space-3); padding: var(--space-3) var(--space-6); border-top: 1px solid var(--line); background: var(--side); }
  .done { display: flex; align-items: center; gap: var(--space-2); font-size: var(--text-md); color: var(--fg); }
  .fine { margin-left: auto; text-align: right; font: var(--text-sm) / 1.5 var(--font-sans); color: var(--fg-3); }
  /* A small window scrolls the three parts as one: the diff keeps a readable height. */
  @media (max-width: 1100px) {
    .cols3 { grid-template-columns: 200px minmax(0, 1fr); grid-auto-rows: max-content; overflow: auto; }
    .files, .center { min-height: 340px; overflow: visible; }
    .right { overflow: visible; }
    .right { grid-column: 1 / -1; border-left: 0; border-top: 1px solid var(--line); }
  }
  @media (min-width: 1600px) and (min-height: 860px) {
    .cols3 { grid-template-columns: 360px minmax(0, 1fr) 420px; }
    .center { padding: var(--space-5) var(--space-6); }
    .right { padding: var(--space-5); }
    .fbtn { padding-block: 14px; }
  }
</style>
