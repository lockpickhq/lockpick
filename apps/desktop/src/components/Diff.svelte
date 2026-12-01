<script lang="ts">
  // A unified diff from the engine's fixer, shown like an editor's diff view.
  let { diff }: { diff: string } = $props();

  type Row = { kind: "add" | "del" | "ctx" | "hunk"; text: string; a: number | null; b: number | null };
  const rows = $derived.by(() => {
    const out: Row[] = [];
    let a = 0;
    let b = 0;
    for (const line of diff.split("\n")) {
      if (line.startsWith("---") || line.startsWith("+++")) continue;
      const h = /^@@ -(\d+)(?:,\d+)? \+(\d+)(?:,\d+)? @@/.exec(line);
      if (h) {
        a = Number(h[1]);
        b = Number(h[2]);
        out.push({ kind: "hunk", text: line, a: null, b: null });
      } else if (line.startsWith("+")) out.push({ kind: "add", text: line.slice(1), a: null, b: b++ });
      else if (line.startsWith("-")) out.push({ kind: "del", text: line.slice(1), a: a++, b: null });
      else if (line.startsWith(" ")) out.push({ kind: "ctx", text: line.slice(1), a: a++, b: b++ });
    }
    return out;
  });
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div class="diff sel" role="table" tabindex="0" aria-label="diff">
  {#each rows as r, i (i)}
    <div class="r {r.kind}" role="row">
      <span class="n" role="cell">{r.a ?? ""}</span>
      <span class="n" role="cell">{r.b ?? ""}</span>
      <span class="m" role="cell" aria-hidden="true">{r.kind === "add" ? "+" : r.kind === "del" ? "−" : ""}</span>
      <span class="c" role="cell"><span class="sr">{r.kind === "add" ? "added: " : r.kind === "del" ? "removed: " : ""}</span>{r.text || " "}</span>
    </div>
  {/each}
</div>

<style>
  .diff { font: 400 12px/1.65 var(--mono); overflow: auto; background: var(--bg); }
  .r { display: grid; grid-template-columns: 40px 40px 18px max-content; min-width: 100%; white-space: pre; }
  .n { color: var(--fg-3); text-align: right; padding-right: 8px; opacity: 0.7; }
  .m { text-align: center; }
  .c { padding-right: 16px; }
  .add { background: var(--add-bg); }
  .add .m { color: var(--add); }
  .del { background: var(--del-bg); }
  .del .m { color: var(--del); }
  .del .c { color: var(--fg-2); }
  .hunk { background: var(--bg-2); color: var(--fg-3); }
  .hunk .c { grid-column: 4; }
</style>
