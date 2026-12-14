<script lang="ts">
  // Severity as a word in a tinted pill (0.5): red only for critical, amber for high,
  // yellow for medium, gray for low, blue for info. The word always says it, so color
  // is never the only cue. `text` replaces the word ("3 critical"); `dot` shows only
  // a colored dot and the word for screen readers, for dense lists.
  import { sevLabel } from "../../lib/i18n";
  import { app } from "../../lib/state.svelte";
  import type { Sev } from "../../lib/types";

  let { sev, text, dot = false }: { sev: Sev; text?: string; dot?: boolean } = $props();
  const word = $derived(text ?? sevLabel(app.lang, sev));
  const sentence = $derived(word);
</script>

{#if dot}
  <span class="sd sv-{sev}" title={sentence}><span class="sr">{sentence}</span></span>
{:else}
  <span class="sv sv-{sev}">{sentence}</span>
{/if}

<style>
  .sv {
    display: inline-flex; align-items: center; gap: 6px; height: 20px; padding: 0 8px; white-space: nowrap; flex: none;
    font: var(--weight-medium) var(--text-xs) / 1 var(--font-sans); border-radius: var(--radius-pill);
    color: var(--c); background: var(--cb);
  }
  .sd { display: inline-block; width: 8px; height: 8px; border-radius: 50%; background: var(--c); flex: none; }
  .sv-critical { --c: var(--sev-critical); --cb: var(--sev-critical-bg); }
  .sv-high { --c: var(--sev-high); --cb: var(--sev-high-bg); }
  .sv-medium { --c: var(--sev-medium); --cb: var(--sev-medium-bg); }
  .sv-low { --c: var(--sev-low); --cb: var(--sev-low-bg); }
  .sv-info { --c: var(--sev-info); --cb: var(--sev-info-bg); }
  @media (forced-colors: active) {
    .sv { border: 1px solid CanvasText; }
    .sd { forced-color-adjust: none; background: CanvasText; }
  }
</style>
