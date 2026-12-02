<script lang="ts">
  // A number that rolls to its new value (D15): the grade after a fix, a
  // category score. Screen readers get the final value only, never the frames.
  import { roll } from "../lib/motion";

  let { value, decimals = 0 }: { value: number; decimals?: number } = $props();
  let shown = $state(0);
  let last: number | null = null;

  $effect(() => {
    const to = value;
    const from = last ?? to;
    last = to;
    return roll(from, to, (v) => (shown = v));
  });
</script>

<span class="rolling" aria-hidden="true">{shown.toFixed(decimals)}</span><span class="sr">{value.toFixed(decimals)}</span>

<style>
  .rolling { font-variant-numeric: tabular-nums; }
</style>
