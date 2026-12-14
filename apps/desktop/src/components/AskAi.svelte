<script lang="ts">
  // N1, "Ask your AI to fix it": the engine's text for a problem with no automatic fix
  // (lockpick_engine::fix::prompt), to paste into the AI tool the app was built with.
  // "Check again" scans the project and tells a fix from a hidden problem
  // (retested in lib/state.svelte.ts). No network: the text is copied, never sent.
  import { pick } from "../lib/i18n";
  import { app, t, checkAgain, scanning } from "../lib/state.svelte";
  import type { Finding } from "../lib/types";
  import { Icon } from "./icons";

  let { finding: f }: { finding: Finding } = $props();
  let copied = $state(false);

  const text = $derived(f.ai_prompt ? pick(app.lang, f.ai_prompt) : "");
  // Only the latest scan of the project on screen can be checked again.
  const canCheck = $derived(!!app.folder && app.folder.project_id === app.report?.project_id && !app.historic && !scanning());
  const still = $derived(app.aiResult?.outcome === "open" && app.aiResult.fingerprint === f.fingerprint && app.aiResult.scan_id === app.report?.scan_id);

  async function copy() {
    try {
      await navigator.clipboard.writeText(text);
      copied = true;
      setTimeout(() => (copied = false), 1500);
    } catch {
      /* clipboard unavailable: the text is still there to select */
    }
  }
</script>

<section class="ai" aria-labelledby="ai-h">
  <h3 id="ai-h">{t("ai.title")}</h3>
  <p class="lead">{t("ai.lead")}</p>
  <div class="row">
    <button class="btn ghost" onclick={copy}><Icon name={copied ? "check" : "copy"} />{copied ? t("ai.copied") : t("ai.copy")}</button>
    <button class="btn ghost" disabled={!canCheck} onclick={() => checkAgain(f)}><Icon name="rescan" />{t("ai.check")}</button>
  </div>
  {#if still}<p class="still" role="status"><Icon name="warning" />{t("ai.stillThere")}</p>{/if}
  <details>
    <summary>{t("ai.show")}</summary>
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <pre class="sel" tabindex="0">{text}</pre>
  </details>
  <p class="note">{t("ai.checkHint")}</p>
</section>

<style>
  .ai { margin-top: var(--space-5); }
  h3 { font: var(--weight-medium) var(--text-md) / 1 var(--sans); color: var(--fg-2); margin-bottom: 8px; }
  .lead { font-size: 14px; line-height: 1.6; max-width: 70ch; color: var(--fg-2); text-wrap: pretty; }
  .row { display: flex; align-items: center; gap: 10px; margin-top: 12px; flex-wrap: wrap; }
  .still { display: inline-flex; align-items: center; gap: 6px; margin-top: 10px; color: var(--sev-high); font-size: var(--text-sm); }
  details { margin-top: 12px; max-width: 70ch; }
  summary { cursor: pointer; font-size: var(--text-sm); color: var(--fg-2); }
  summary:hover { color: var(--fg); }
  pre { margin-top: 8px; padding: 10px 14px; max-height: 320px; overflow: auto; background: var(--bg-1); border: 1px solid var(--line); border-radius: 10px; font: 12.5px / 1.6 var(--mono); white-space: pre-wrap; word-break: break-word; }
  .note { margin-top: 8px; font: var(--text-xs) / 1.4 var(--sans); color: var(--fg-3); max-width: 70ch; }
</style>
