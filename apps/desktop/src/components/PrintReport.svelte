<script lang="ts">
  // Shown only when printing (Report → PDF): the same markup as the HTML export.
  // export.ts builds the report (every value escaped) and marks exactly that
  // string as TrustedHTML (S18; the policy is private to it).
  import { reportHtml } from "../lib/export";
  import { app } from "../lib/state.svelte";
  import type { Report } from "../lib/types";
  let { report }: { report: Report } = $props();
</script>

<div class="print-only">{@html reportHtml(report, app.lang)}</div>
