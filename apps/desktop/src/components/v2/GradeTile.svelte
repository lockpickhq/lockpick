<script lang="ts">
  // The grade letter in a square, colored by its band (v2): A and B ok, C medium,
  // D high, F critical. v3: rounded corners, the card radius on the large tile.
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
    border: 1.5px solid var(--g); background: color-mix(in srgb, var(--g) 7%, transparent);
    font-family: var(--font-mono); border-radius: 7px;
  }
  .band-ok { --g: var(--ok); }
  .band-c { --g: var(--sev-medium); }
  .band-d { --g: var(--sev-high); }
  .band-f { --g: var(--sev-critical); }
  .gt-sm { width: 22px; height: 22px; border-radius: 6px; font: var(--weight-strong) var(--type-label) / 1 var(--font-mono); border-width: 1px; }
  .gt-md { width: 32px; height: 32px; font: var(--weight-strong) var(--type-body) / 1 var(--font-mono); }
  .gt-lg { width: 88px; height: 88px; border-radius: var(--radius-card); border-width: 2px; font: var(--weight-strong) var(--type-display) / 1 var(--font-sans); }
  @media (forced-colors: active) {
    .gt { border-color: CanvasText; }
  }
</style>
