<script lang="ts">
  // A unified diff from the engine's fixer, shown like an editor's diff view.
  // Secrets the fix moves come hidden from Rust (S2), as
  // \uE000secret:<index>:<chars>\uE001; "Show" asks Rust for one, by index.
  import { t } from "../lib/state.svelte";
  import { hiddenParts } from "../lib/hidden";

  let { diff, reveal }: { diff: string; reveal?: (index: number) => Promise<string> } = $props();
  let shown = $state<Record<number, string>>({});
  // Indexes belong to one plan: a new diff forgets what was revealed.
  $effect(() => {
    void diff;
    shown = {};
  });

  async function show(index: number) {
    if (!reveal) return;
    const asked = diff;
    try {
      const value = await reveal(index);
      // A new plan came while Rust answered: its index `index` is another value.
      if (diff === asked) shown[index] = value;
    } catch {
      /* the plan changed: the dialog re-plans and shows the new diff */
    }
  }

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
      <span class="c" role="cell"><span class="sr">{r.kind === "add" ? "added: " : r.kind === "del" ? "removed: " : ""}</span>{#each hiddenParts(r.text || " ") as part, j (j)}{#if part.kind === "text"}{part.text}{:else if shown[part.index] !== undefined}{shown[part.index]}{:else}<span class="hidden">{t("diff.hidden", { n: part.chars })}</span>{#if reveal}<button type="button" class="show" aria-label={t("diff.showLabel", { n: part.chars })} onclick={() => show(part.index)}>{t("diff.show")}</button>{/if}{/if}{/each}</span>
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
  .hidden { font-style: italic; color: var(--fg-3); }
  @media (max-width: 1100px) {
    .r { grid-template-columns: 30px 30px 14px minmax(0, 1fr); white-space: pre-wrap; overflow-wrap: anywhere; }
    .c { padding-right: 8px; }
  }
  .show { margin-left: 6px; font: inherit; color: inherit; text-decoration: underline; background: none; border: 0; padding: 0; cursor: pointer; }
</style>
