<script lang="ts">
  // Severity as shape + color + word (v2): ■ critical, ◆ high, ▲ medium, ● low, ○ info,
  // the same marks as the CLI. `text` replaces the word ("3 critical").
  import { sevLabel } from "../../lib/i18n";
  import { app } from "../../lib/state.svelte";
  import type { Sev } from "../../lib/types";

  let { sev, text }: { sev: Sev; text?: string } = $props();
</script>

<span class="sv sv-{sev}">{text ?? sevLabel(app.lang, sev)}</span>

<style>
  .sv {
    display: inline-flex; align-items: center; gap: 6px; white-space: nowrap;
    font: var(--weight-medium) var(--type-label) / 1 var(--font-mono); letter-spacing: var(--tracking-label); text-transform: uppercase;
  }
  .sv::before { content: ""; width: 8px; height: 8px; background: currentColor; flex: none; }
  .sv-critical { color: var(--sev-critical); }
  .sv-high { color: var(--sev-high); }
  .sv-high::before { transform: rotate(45deg) scale(0.86); }
  .sv-medium { color: var(--sev-medium); }
  .sv-medium::before { clip-path: polygon(50% 0, 100% 100%, 0 100%); width: 9px; }
  .sv-low { color: var(--sev-low); }
  .sv-low::before { border-radius: 50%; width: 7px; height: 7px; }
  .sv-info { color: var(--sev-info); }
  .sv-info::before { background: none; border: 1.5px solid currentColor; border-radius: 50%; width: 7px; height: 7px; }
  @media (forced-colors: active) {
    .sv::before { forced-color-adjust: none; background: CanvasText; }
    .sv-info::before { background: none; border-color: CanvasText; }
  }
</style>
