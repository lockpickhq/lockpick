<script lang="ts">
  import { onMount } from "svelte";
  import { api, asError } from "../lib/api";
  import { errorText } from "../lib/edge";
  import { pick } from "../lib/i18n";
  import { catLabel } from "../lib/labels";
  import { deltas, scorecardOf } from "../lib/score";
  import { app, t, applyFixResult, afterUndo, toast } from "../lib/state.svelte";
  import type { AppError, Finding, FixPreview, FixResult, FolderInfo } from "../lib/types";
  import Diff from "./Diff.svelte";
  import { Icon } from "./icons";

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
  const conflicts = $derived(preview?.conflicts ?? []);
  const shownError = $derived(error ? errorText(app.lang, error) : null);
  // D3: what the fix did to the grade, per category, against the scan before it.
  const impact = $derived.by(() => {
    if (!result || !app.baseline) return null;
    const now = scorecardOf(result.report);
    const before = scorecardOf(app.baseline);
    return { overall: [before.overall ?? 0, now.overall ?? 0], cats: deltas(now, before).filter((c) => c.delta !== 0) };
  });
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
    <p class="eyebrow mono">{finding.rule_id}</p>
    <h2 id="fix-title">{t("fix.title", { rule: pick(app.lang, finding.title) })}</h2>
  </header>

  <div class="body" aria-live="polite">
    {#if phase === "planning"}
      <p class="wait"><span class="spin"></span> {t("fix.planning")}</p>
      <div class="ph" aria-hidden="true"><i class="shimmer"></i><i class="shimmer"></i><i class="shimmer"></i></div>
    {:else if phase === "error" && shownError}
      <div class="err" role="alert">
        <Icon name="error" size={20} />
        <div>
          <p class="et">{shownError.title}</p>
          <p class="sel">{shownError.body}</p>
          <!-- S8: the technical text, apart and copyable. -->
          {#if shownError.detail}<details><summary>{t("err.details")}</summary><pre class="sel">{shownError.detail}</pre></details>{/if}
        </div>
      </div>
    {:else if (phase === "review" || phase === "applying") && preview}
      <p class="tested" class:ok={preview.closes === preview.targeted && preview.targeted > 0}>
        <Icon name={preview.closes === preview.targeted ? "check" : "warning"} />
        {t("fix.tested", { closes: preview.closes, targeted: preview.targeted })}
        {#if check}<span class="dim">· {check.rule_id}: {check.before} → {check.after}</span>{/if}
      </p>

      {#if conflicts.length}
        <div class="conflicts" role="alert">
          <p class="et"><Icon name="warning" />{t("fix.conflict")}</p>
          <ul class="mono">{#each conflicts as c (c.file)}<li>{c.file} · {c.rules.join(", ")}</li>{/each}</ul>
        </div>
      {/if}

      <p class="eyebrow files">{t("fix.files", { n: preview.patches.length })}</p>
      <ul class="patches">
        {#each preview.patches as p (p.file)}
          <li>
            <button class="ph" aria-expanded={open.has(p.file)} onclick={() => toggle(p.file)}>
              <span class="chev"><Icon name={open.has(p.file) ? "chevron-down" : "chevron-right"} /></span>
              <span class="pf">{p.file}</span>
              {#if p.created}<span class="tag">{t("fix.created")}</span>{/if}
              <span class="grow"></span>
              <span class="plus">+{p.added}</span><span class="minus">−{p.removed}</span>
            </button>
            {#if open.has(p.file)}<Diff diff={p.diff} reveal={(i) => api.fixReveal(folder.path, preview!.token, i, { ruleId: preview!.rule_id })} />{/if}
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
        <p class="big"><span class="draw"><Icon name="check" size={20} /></span>{t("fix.done")}</p>
        {#if check}<p>{t("fix.doneLead", { rule: check.rule_id, before: check.before, after: check.after })}</p>{/if}
        {#if result.still_open.length}<p class="warn"><Icon name="warning" />{t("fix.partial", { n: result.still_open.length })}</p>{/if}
        {#if impact && (impact.cats.length || impact.overall[0] !== impact.overall[1])}
          <div class="impact">
            <p class="eyebrow">{t("fix.impact")}</p>
            <ul>
              <li class="tot"><span>{t("fix.overall")}</span><span class="num">{impact.overall[0]} → <b>{impact.overall[1]}</b></span></li>
              {#each impact.cats as c (c.id)}
                <li>
                  <span>{catLabel(app.lang, c.id)}</span>
                  <span class="num">{c.before} → <b>{c.score}</b> <span class:up={c.delta > 0} class:down={c.delta < 0}>{c.delta > 0 ? "+" : "−"}{Math.abs(c.delta)}</span></span>
                </li>
              {/each}
            </ul>
          </div>
        {/if}
        <ul class="written mono">{#each result.files as f (f)}<li><Icon name="edit" />{f}</li>{/each}</ul>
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
      <button class="btn" onclick={apply} disabled={phase === "applying" || !preview?.patches.length || conflicts.length > 0}>
        {#if phase === "applying"}<span class="spin"></span> {t("fix.applying")}{:else}{t("fix.apply")}{/if}
      </button>
    {:else if phase === "done"}
      <button class="btn ghost" onclick={undo}><Icon name="undo" />{t("fix.undo")}</button>
      <span class="grow"></span>
      <button class="btn" onclick={close}>{t("fix.viewReport")}</button>
    {:else}
      <span class="grow"></span>
      <button class="btn ghost" onclick={close}>{t("fix.close")}</button>
    {/if}
  </footer>
</dialog>

<style>
  dialog { width: min(920px, calc(100vw - 64px)); max-height: calc(100vh - 64px); padding: 0; border: 1px solid var(--line-2); background: var(--bg-overlay); color: var(--fg); display: flex; flex-direction: column; box-shadow: var(--shadow-lg); border-radius: var(--radius-card); }
  dialog:not([open]) { display: none; }
  dialog::backdrop { background: var(--scrim); }
  header { padding: 20px 24px 16px; border-bottom: 1px solid var(--line); }
  h2 { font: var(--weight-strong) 19px/1.3 var(--sans); letter-spacing: -0.02em; margin-top: 8px; }
  .body { padding: 20px 24px; overflow: auto; min-height: 120px; flex: 1; }
  .wait { font: 13px / 1.5 var(--sans); color: var(--fg-2); }
  .err { display: flex; gap: 12px; align-items: flex-start; padding: 12px 14px; border-radius: 10px; background: var(--danger-bg); }
  .err > :global(.icon) { color: var(--danger); flex: none; }
  .et { font: var(--weight-medium) var(--text-md) / 1.4 var(--sans); display: flex; align-items: center; gap: 8px; }
  .err p:not(.et) { margin-top: 4px; font-size: var(--text-md); color: var(--fg-2); }
  .ph { display: flex; flex-direction: column; gap: 8px; margin-top: 18px; }
  .ph i { display: block; height: 10px; width: 70%; }
  .ph i:nth-child(2) { width: 90%; }
  .ph i:nth-child(3) { width: 45%; }
  .conflicts { margin-top: 16px; padding: 12px 14px; border-radius: 10px; background: var(--sev-high-bg); color: var(--sev-high); }
  .conflicts ul { margin-top: 8px; font-size: var(--text-sm); color: var(--fg-2); }
  .impact { margin-top: 18px; background: var(--bg-1); border: 1px solid var(--line); border-radius: 10px; padding: 12px 14px; }
  .impact ul { margin-top: 10px; display: flex; flex-direction: column; gap: 6px; font-size: var(--text-md); }
  .impact li { display: flex; justify-content: space-between; gap: 16px; }
  .impact .tot { padding-bottom: 6px; border-bottom: 1px solid var(--line); }
  .impact .up { color: var(--ok); }
  .impact .down { color: var(--sev-high); }
  .tested { display: flex; flex-wrap: wrap; gap: 8px; align-items: baseline; padding: 10px 14px; border-radius: 10px; background: var(--bg-1); border: 1px solid var(--line); font: 13px / 1.5 var(--sans); }
  .tested .dim { font-family: var(--mono); font-size: var(--text-sm); }
  .tested.ok { border-color: transparent; background: var(--ok-bg); }
  .tested > :global(.icon) { align-self: center; }
  .tested.ok > :global(.icon) { color: var(--ok); }
  .files { margin: 22px 0 10px; }
  .patches { border: 1px solid var(--line); border-radius: 10px; overflow: hidden; }
  .patches li + li { border-top: 1px solid var(--line); }
  .ph { width: 100%; display: flex; align-items: center; gap: 10px; padding: 10px 12px; font: 400 12.5px/1 var(--mono); background: var(--bg-1); }
  .ph:hover { background: var(--bg-2); }
  .chev { color: var(--fg-3); display: inline-flex; }
  .grow { flex: 1; }
  .plus { color: var(--add); }
  .minus { color: var(--del); }
  .patches :global(.diff) { max-height: 340px; border-top: 1px solid var(--line); }
  .notes { margin-top: 22px; padding: 14px 16px; border-radius: 10px; background: var(--bg-1); border: 1px solid var(--line); }
  .notes ul { margin-top: 10px; display: flex; flex-direction: column; gap: 6px; font-size: 13.5px; }
  .done .big { display: flex; align-items: center; gap: 10px; font: var(--weight-strong) 20px / 1.2 var(--sans); color: var(--ok); }
  .done > p { margin-top: 10px; font-size: 14px; }
  .warn { display: flex; align-items: center; gap: 8px; color: var(--sev-high); }
  .written { margin-top: 16px; font-size: 12.5px; color: var(--fg-2); display: flex; flex-direction: column; gap: 4px; }
  .written li { display: flex; align-items: center; gap: 8px; }
  footer { display: flex; align-items: center; gap: 10px; padding: 14px 24px; border-top: 1px solid var(--line); background: var(--bg-1); }
  .small { font-size: 12.5px; }
</style>
