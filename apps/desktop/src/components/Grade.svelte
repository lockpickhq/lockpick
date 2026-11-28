<script lang="ts">
  import { t } from "../lib/state.svelte";
  let { grade, score, size = 84 }: { grade: string; score: number; size?: number } = $props();
  const cls = $derived(`grade-${grade.replace("+", "p")}`);
</script>

<div class="grade {cls}" style:width="{size}px" style:height="{size}px" role="img" aria-label="{t('report.score')} {grade}, {score}/100">
  <span class="g">{grade}</span>
  <span class="s">{score}<span>/100</span></span>
</div>

<style>
  .grade { flex: none; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 4px; border: 1px solid currentColor; background: color-mix(in srgb, currentColor 7%, transparent); }
  .g { font: 500 34px/1 var(--mono); letter-spacing: -0.04em; }
  .s { font: 400 11px/1 var(--mono); color: var(--fg-2); }
  .s span { color: var(--fg-3); }
</style>
