<script lang="ts">
  import { onMount } from "svelte";
  import { api, asError } from "../lib/api";
  import { pick } from "../lib/i18n";
  import { app, t, applyFixResult, afterUndo, toast } from "../lib/state.svelte";
  import type { AppError, Finding, FixPreview, FixResult, FolderInfo } from "../lib/types";
  import Diff from "./Diff.svelte";

  let { finding, folder, findings, onclose }: { finding: Finding; folder: FolderInfo; findings: Finding[]; onclose: () => void } = $props();

  type Phase = "planning" | "review" | "applying" | "done" | "error";
  let phase = $state<Phase>("planning");
  let preview = $state<FixPreview | null>(null);
  let result = $state<FixResult | null>(null);
  let error = $state<AppError | null>(null);
  let open = $state<Set<string>>(new Set());
  let dialog = $state<HTMLDialogElement | null>(null);

  onMount(() => {
    dialog?.showModal();
    // Capture what the engine fixes before it changes, then preview.
    api
      .fixPreview(folder.path, finding.rule_id)
      .then((p) => {
        preview = p;
        open = new Set(p.patches.slice(0, 1).map((x) => x.file));
        phase = "review";
      })
      .catch((e) => {
        error = asError(e);
        phase = "error";
      });
  });

  async function apply() {
    if (!preview) return;
    phase = "applying";
    try {
      const before = findings;
      result = await api.fixApply(folder.path, preview.rule_id, preview.token);
      applyFixResult(before, result);
      phase = "done";
    } catch (e) {
      error = asError(e);
      phase = "error";
    }
  }

  async function undo() {
    if (!result) return;
    try {
      const r = await api.fixUndo(result.backup_id);
      afterUndo(r, result.backup_id);
      toast(t("fix.undone"));
      close();
    } catch (e) {
      error = asError(e);
      phase = "error";
    }
  }

  function close() {
    if (phase === "applying") return;
    dialog?.close();
    onclose();
  }

  function toggle(file: string) {
    const n = new Set(open);
    if (n.has(file)) n.delete(file);
    else n.add(file);
    open = n;
  }

  const check = $derived(result?.checks[0] ?? preview?.checks[0] ?? null);
</script>

<dialog
  bind:this={dialog}
  aria-labelledby="fix-title"
  oncancel={(e) => {
    e.preventDefault();
    close();
  }}
>
  <header>
    <p class="eyebrow">{finding.rule_id}</p>
    <h2 id="fix-title">{t("fix.title", { rule: pick(app.lang, finding.title) })}</h2>
  </header>

  <div class="body" aria-live="polite">
    {#if phase === "planning"}
      <p class="wait"><span class="spin"></span> {t("fix.planning")}</p>
    {:else if phase === "error" && error}
      <p class="err sel">{error[app.lang]}</p>
    {:else if (phase === "review" || phase === "applying") && preview}
      <p class="tested" class:ok={preview.closes === preview.targeted && preview.targeted > 0}>
        <span aria-hidden="true">{preview.closes === preview.targeted ? "✓" : "!"}</span>
        {t("fix.tested", { closes: preview.closes, targeted: preview.targeted })}
        {#if check}<span class="dim">· {check.rule_id}: {check.before} → {check.after}</span>{/if}
      </p>

      <p class="eyebrow files">{t("fix.files", { n: preview.patches.length })}</p>
      <ul class="patches">
        {#each preview.patches as p (p.file)}
          <li>
            <button class="ph" aria-expanded={open.has(p.file)} onclick={() => toggle(p.file)}>
              <span class="chev" aria-hidden="true">{open.has(p.file) ? "▾" : "▸"}</span>
              <span class="pf">{p.file}</span>
              {#if p.created}<span class="tag">{t("fix.created")}</span>{/if}
              <span class="grow"></span>
              <span class="plus">+{p.added}</span><span class="minus">−{p.removed}</span>
            </button>
            {#if open.has(p.file)}<Diff diff={p.diff} />{/if}
          </li>
        {/each}
      </ul>

      {#if preview.notes.length}
        <div class="notes">
          <p class="eyebrow">{t("fix.manual")}</p>
          <ul>{#each preview.notes as n, i (i)}<li class="sel">{pick(app.lang, n)}</li>{/each}</ul>
        </div>
      {/if}
    {:else if phase === "done" && result}
      <div class="done">
        <p class="big">✓ {t("fix.done")}</p>
        {#if check}<p>{t("fix.doneLead", { rule: check.rule_id, before: check.before, after: check.after })}</p>{/if}
        {#if result.still_open.length}<p class="warn">{t("fix.partial", { n: result.still_open.length })}</p>{/if}
        <ul class="written mono">{#each result.files as f (f)}<li>✎ {f}</li>{/each}</ul>
        {#if preview?.notes.length}
          <div class="notes">
            <p class="eyebrow">{t("fix.manual")}</p>
            <ul>{#each preview.notes as n, i (i)}<li class="sel">{pick(app.lang, n)}</li>{/each}</ul>
          </div>
        {/if}
      </div>
    {/if}
  </div>

  <footer>
    {#if phase === "review" || phase === "applying"}
      <span class="dim small">{phase === "applying" ? "" : t("fix.backup")}</span>
      <span class="grow"></span>
      <button class="btn ghost" onclick={close} disabled={phase === "applying"}>{t("fix.cancel")}</button>
      <button class="btn" onclick={apply} disabled={phase === "applying" || !preview?.patches.length}>
        {#if phase === "applying"}<span class="spin"></span> {t("fix.applying")}{:else}{t("fix.apply")}{/if}
      </button>
    {:else if phase === "done"}
      <button class="btn ghost" onclick={undo}>{t("fix.undo")}</button>
      <span class="grow"></span>
      <button class="btn" onclick={close}>{t("fix.viewReport")}</button>
    {:else}
      <span class="grow"></span>
      <button class="btn ghost" onclick={close}>{t("fix.close")}</button>
    {/if}
  </footer>
</dialog>

<style>
  dialog { width: min(920px, calc(100vw - 64px)); max-height: calc(100vh - 64px); padding: 0; border: 1px solid var(--line-2); background: var(--bg); color: var(--fg); display: flex; flex-direction: column; box-shadow: 0 24px 80px rgba(0, 0, 0, 0.5); }
  dialog:not([open]) { display: none; }
  dialog::backdrop { background: rgba(0, 0, 0, 0.6); }
  header { padding: 20px 24px 16px; border-bottom: 1px solid var(--line); }
  h2 { font: 400 19px/1.3 var(--mono); letter-spacing: -0.02em; margin-top: 8px; }
  .body { padding: 20px 24px; overflow: auto; min-height: 120px; flex: 1; }
  .wait { font: 400 13px/1.5 var(--mono); color: var(--fg-2); }
  .err { color: var(--sev-critical); font-size: 14px; }
  .tested { display: flex; flex-wrap: wrap; gap: 8px; align-items: baseline; padding: 12px 14px; border: 1px solid var(--line); background: var(--bg-1); font: 400 13px/1.5 var(--mono); }
  .tested.ok { border-color: color-mix(in srgb, var(--ok) 40%, transparent); background: var(--ok-bg); }
  .tested.ok > span:first-child { color: var(--ok); }
  .files { margin: 22px 0 10px; }
  .patches { border: 1px solid var(--line); }
  .patches li + li { border-top: 1px solid var(--line); }
  .ph { width: 100%; display: flex; align-items: center; gap: 10px; padding: 10px 12px; font: 400 12.5px/1 var(--mono); background: var(--bg-1); }
  .ph:hover { background: var(--bg-2); }
  .chev { color: var(--fg-3); width: 10px; }
  .grow { flex: 1; }
  .plus { color: var(--add); }
  .minus { color: var(--del); }
  .patches :global(.diff) { max-height: 340px; border-top: 1px solid var(--line); }
  .notes { margin-top: 22px; padding: 14px 16px; border: 1px solid var(--line); border-left: 2px solid var(--sev-medium); }
  .notes ul { margin-top: 10px; display: flex; flex-direction: column; gap: 6px; font-size: 13.5px; }
  .done .big { font: 400 22px/1.2 var(--mono); color: var(--ok); }
  .done > p { margin-top: 10px; font-size: 14px; }
  .warn { color: var(--sev-high); }
  .written { margin-top: 16px; font-size: 12.5px; color: var(--fg-2); display: flex; flex-direction: column; gap: 4px; }
  footer { display: flex; align-items: center; gap: 10px; padding: 14px 24px; border-top: 1px solid var(--line); background: var(--bg-1); }
  .small { font-size: 12.5px; }
</style>
