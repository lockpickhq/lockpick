<script lang="ts">
  // The picture on a "What's new" card (DK0), drawn with the same parts as the real
  // screens: the overview with its 3 things to do, an attack path cut at one step,
  // and a reviewed fix on its way to a pull request. Decoration: hidden from readers.
  import type { Picture } from "../../lib/news";
  import { Icon } from "../icons";

  let { picture }: { picture: Picture } = $props();

  // Text expressions keep the indentation, which markup would collapse.
  const DIFF: [string, string][] = [
    ["", "  export async function POST(req) {"],
    ["d", "-   const event = await req.json();"],
    ["a", "+   const body = await req.text();"],
    ["a", "+   const sig = req.headers.get(…);"],
    ["a", "+   event = constructEvent(body, sig, …);"],
    ["", "    if (event.type === …) {"],
  ];
</script>

{#if picture === "overview"}
  <div class="pic panel" aria-hidden="true">
    <div class="sb"><i class="on"></i><i></i><i></i><i></i><i></i></div>
    <div class="ct">
      <span class="grade"><svg viewBox="0 0 40 40"><circle cx="20" cy="20" r="17" /><circle class="arc" cx="20" cy="20" r="17" pathLength="100" /></svg><b>62</b></span>
      <div class="lines"><i class="w60"></i><i class="w90"></i><i class="w40"></i></div>
      <div class="todo3"><div><i></i><b></b></div><div><i></i><b></b></div><div class="hi"><i></i><b></b></div></div>
    </div>
  </div>
{:else if picture === "path"}
  <div class="pic route" aria-hidden="true">
    <svg viewBox="0 0 260 132" preserveAspectRatio="xMidYMid meet">
      <rect x="14" y="48" width="44" height="36" rx="7" /><rect x="78" y="48" width="44" height="36" rx="7" /><rect class="bad" x="142" y="48" width="44" height="36" rx="7" /><rect x="206" y="48" width="44" height="36" rx="7" stroke-dasharray="3 3" />
      <path d="M60 66 H76" /><path class="hot" d="M124 66 H140" /><path class="hot" d="M188 66 H204" />
      <rect class="cut" x="137" y="43" width="54" height="46" rx="10" stroke-dasharray="4 3" />
    </svg>
  </div>
{:else}
  <div class="pic diff" aria-hidden="true">
    {#each DIFF as [kind, line] (line)}<div class={kind}>{line}</div>{/each}
    <span class="pr"><Icon name="pr" />PR #42</span>
  </div>
{/if}

<style>
  .pic { height: 132px; border: 1px solid var(--line); background: var(--bg); position: relative; overflow: hidden; border-radius: var(--radius-control); }
  .panel { display: grid; grid-template-columns: 44px 1fr; }
  .sb { background: var(--bg-1); border-right: 1px solid var(--line); padding: 8px 6px; display: grid; gap: 6px; align-content: start; }
  .sb i { height: 4px; border-radius: 2px; background: var(--bg-3); }
  .sb i.on { background: var(--fg-3); width: 70%; }
  .ct { padding: 12px; display: grid; grid-template-columns: 40px 1fr; gap: 10px; align-content: start; }
  .grade { position: relative; display: grid; place-items: center; width: 40px; height: 40px; }
  .grade svg { position: absolute; inset: 0; transform: rotate(-90deg); }
  .grade circle { fill: none; stroke: var(--bg-3); stroke-width: 3; }
  .grade .arc { stroke: var(--sev-medium); stroke-dasharray: 62 100; stroke-linecap: round; }
  .grade b { font: var(--weight-strong) 13px / 1 var(--font-sans); color: var(--fg); }
  .lines { display: grid; gap: 6px; align-content: start; padding-top: 2px; }
  .lines i { height: 5px; border-radius: 3px; background: var(--bg-3); }
  .w60 { width: 60%; }
  .w90 { width: 90%; }
  .w40 { width: 40%; }
  .todo3 { grid-column: 1 / -1; display: grid; gap: 5px; }
  .todo3 div { display: grid; grid-template-columns: 8px 1fr 22px; gap: 6px; align-items: center; height: 14px; border-radius: 4px; background: var(--bg-1); padding: 0 4px; }
  .todo3 div::before { content: ""; width: 6px; height: 6px; border-radius: 50%; background: var(--sev-critical); }
  .todo3 div.hi::before { background: var(--sev-high); }
  .todo3 i { height: 3px; border-radius: 2px; background: var(--bg-3); }
  .todo3 b { height: 3px; border-radius: 2px; background: var(--ok); }
  .route svg { position: absolute; inset: 0; width: 100%; height: 100%; }
  .route rect { fill: var(--bg-1); stroke: var(--line-2); stroke-width: 1.5; }
  .route rect.bad { stroke: var(--sev-critical); fill: color-mix(in srgb, var(--sev-critical) 10%, var(--bg-1)); }
  .route path { fill: none; stroke: var(--fg-3); stroke-width: 1.5; }
  .route path.hot { stroke: var(--sev-critical); }
  .route rect.cut { fill: none; stroke: var(--fg-2); stroke-width: 1.5; }
  .diff { padding: 10px 0; font: 10px / 1.6 var(--font-mono); }
  .diff div { padding: 0 10px; white-space: pre; color: var(--fg-3); }
  .diff .a { background: var(--add-bg); color: var(--add); }
  .diff .d { background: var(--del-bg); color: var(--del); }
  .pr {
    position: absolute; right: 10px; bottom: 10px; display: flex; align-items: center; gap: 6px; padding: 4px 8px;
    border-radius: var(--radius-pill); background: var(--key); color: var(--key-ink); font: var(--weight-medium) 10px / 1 var(--font-sans);
  }
  .pr :global(.icon) { width: 12px; height: 12px; }
</style>
