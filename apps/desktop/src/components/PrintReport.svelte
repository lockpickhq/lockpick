<script lang="ts">
  // Shown only when printing (Report → PDF): the same markup as the HTML export.
  import { reportBody } from "../lib/export";
  import { app } from "../lib/state.svelte";
  import type { Report } from "../lib/types";
  let { report }: { report: Report } = $props();
</script>

<div class="print-only">{@html reportBody(report, app.lang)}</div>
