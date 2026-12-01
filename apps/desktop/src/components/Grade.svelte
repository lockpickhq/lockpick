<script lang="ts">
  import { t } from "../lib/state.svelte";
  import Rolling from "./Rolling.svelte";

  let { grade, score, size = 84 }: { grade: string | null; score: number | null; size?: number } = $props();
  const cls = $derived(grade ? `grade-${grade.replace("+", "p")}` : "grade-none");
</script>

<div
  class="grade {cls}"
  style:width="{size}px"
  style:height="{size}px"
  role="img"
  aria-label={grade && score !== null ? t("report.gradeLabel", { grade, score }) : t("report.noGrade")}
>
  {#key grade}<span class="g roll">{grade ?? "—"}</span>{/key}
  {#if score !== null}<span class="s"><Rolling value={score} /><span>/100</span></span>{/if}
</div>

<style>
  .grade { flex: none; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 4px; border: 1px solid currentColor; background: color-mix(in srgb, currentColor 7%, transparent); overflow: hidden; }
  .grade-none { color: var(--fg-3); }
  .g { font: 500 34px/1 var(--mono); letter-spacing: -0.04em; }
  .s { font: 400 var(--text-xs) / 1 var(--mono); color: var(--fg-2); }
  .s > span:last-child { color: var(--fg-3); }
</style>
