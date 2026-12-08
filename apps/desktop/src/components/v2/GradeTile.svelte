<script lang="ts">
  // The grade letter in a square, colored by its band (v2): A and B ok, C medium,
  // D high, F critical. The large tile has the notch cut from its top-right corner.
  let { grade, size = "md", label }: { grade: string | null; size?: "sm" | "md" | "lg"; label?: string } = $props();
  const band = $derived(!grade ? "none" : grade.startsWith("A") || grade === "B" ? "ok" : grade === "C" ? "c" : grade === "D" ? "d" : "f");
</script>

<span class="gt gt-{size} band-{band}" class:notched={size === "lg"} role={label ? "img" : undefined} aria-label={label} aria-hidden={label ? undefined : "true"}>
  {grade ?? "–"}
</span>

<style>
  .gt {
    --g: var(--fg-3);
    display: inline-grid; place-items: center; flex: none; color: var(--g);
    border: 1.5px solid var(--g); background: color-mix(in srgb, var(--g) 7%, transparent);
    font-family: var(--font-mono);
  }
  .band-ok { --g: var(--ok); }
  .band-c { --g: var(--sev-medium); }
  .band-d { --g: var(--sev-high); }
  .band-f { --g: var(--sev-critical); }
  .gt-sm { width: 22px; height: 22px; font: var(--weight-strong) var(--type-label) / 1 var(--font-mono); border-width: 1px; }
  .gt-md { width: 32px; height: 32px; font: var(--weight-strong) var(--type-body) / 1 var(--font-mono); }
  .gt-lg { width: 88px; height: 88px; font: var(--weight-medium) var(--type-display) / 1 var(--font-mono); }
  /* Notched outline: the tile is painted in the grade color, an inner square with the
     same cut covers all but a 1.5 px edge. */
  .notched {
    --n: calc(var(--radius-notch) * 2);
    position: relative; isolation: isolate; border: 0; background: var(--g);
    clip-path: polygon(0 0, calc(100% - var(--n)) 0, calc(100% - var(--n)) var(--n), 100% var(--n), 100% 100%, 0 100%);
  }
  .notched::before {
    content: ""; position: absolute; inset: 1.5px; z-index: -1; background: color-mix(in srgb, var(--g) 8%, var(--bg-1));
    clip-path: polygon(0 0, calc(100% - var(--n)) 0, calc(100% - var(--n)) var(--n), 100% var(--n), 100% 100%, 0 100%);
  }
  @media (forced-colors: active) {
    .gt { border-color: CanvasText; }
    .notched { forced-color-adjust: none; background: CanvasText; color: CanvasText; }
    .notched::before { background: Canvas; }
  }
</style>
