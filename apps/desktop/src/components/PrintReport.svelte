<script lang="ts">
  // Shown only when printing (Report → PDF): the same markup as the HTML export.
  // reportBody escapes every value; reportHtml marks it as TrustedHTML (S18).
  import { reportBody } from "../lib/export";
  import { app } from "../lib/state.svelte";
  import { reportHtml } from "../lib/trusted";
  import type { Report } from "../lib/types";
  let { report }: { report: Report } = $props();
</script>

<div class="print-only">{@html reportHtml(reportBody(report, app.lang))}</div>
