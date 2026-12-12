<script lang="ts">
  // The grade letter on a tinted tile, colored by its band: A and B ok, C medium,
  // D high, F critical. Sans, no border (0.5), the same tile in every list.
  let { grade, size = "md", label }: { grade: string | null; size?: "sm" | "md" | "lg"; label?: string } = $props();
  const band = $derived(!grade ? "none" : grade.startsWith("A") || grade === "B" ? "ok" : grade === "C" ? "c" : grade === "D" ? "d" : "f");
</script>

<span class="gt gt-{size} band-{band}" role={label ? "img" : undefined} aria-label={label} aria-hidden={label ? undefined : "true"}>
  {grade ?? "–"}
</span>

<style>
  .gt {
    --g: var(--fg-3);
    display: inline-grid; place-items: center; flex: none; color: var(--g);
    background: color-mix(in srgb, var(--g) 13%, transparent);
    font-family: var(--font-sans); border-radius: 8px;
  }
  .band-ok { --g: var(--ok); }
  .band-c { --g: var(--sev-medium); }
  .band-d { --g: var(--sev-high); }
  .band-f { --g: var(--sev-critical); }
  .gt-sm { width: 22px; height: 22px; border-radius: 6px; font: var(--weight-strong) var(--text-xs) / 1 var(--font-sans); }
  .gt-md { width: 30px; height: 30px; font: var(--weight-strong) var(--type-body) / 1 var(--font-sans); }
  .gt-lg { width: 88px; height: 88px; border-radius: var(--radius-card); font: var(--weight-strong) var(--type-display) / 1 var(--font-sans); }
  @media (forced-colors: active) {
    .gt { border: 1px solid CanvasText; }
  }
</style>
