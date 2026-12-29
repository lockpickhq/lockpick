<script lang="ts">
  // "What's new" (DK0): the 3 cards of the running version, on the first start after
  // an update. One click closes it: the main button opens the latest project, the
  // link goes to the full notes. Text from whats-new.json, rendered as text only.
  import { onMount } from "svelte";
  import type { NewsEntry } from "../lib/news";
  import { app, t, go, openProject } from "../lib/state.svelte";
  import { closeNews } from "../lib/whatsnew.svelte";
  import { Icon } from "./icons";
  import NewsPicture from "./v2/NewsPicture.svelte";

  let { entry }: { entry: NewsEntry } = $props();

  let dialog = $state<HTMLDialogElement | null>(null);
  let main = $state<HTMLButtonElement | null>(null);
  // Enter takes the main button, as its ↵ says; Esc closes.
  onMount(() => {
    dialog?.showModal();
    main?.focus();
  });

  const latest = $derived(app.projects[0] ?? null);

  function close() {
    closeNews();
  }
  async function see() {
    const p = latest;
    closeNews();
    if (p) await openProject(p);
  }
  function notes() {
    closeNews();
    go("news");
  }
</script>

<dialog
  bind:this={dialog}
  class="wn"
  aria-labelledby="wn-title"
  oncancel={(e) => {
    e.preventDefault();
    close();
  }}
>
  <div class="box fade-in">
    <div class="head">
      <div>
        <p class="label">{t("news.newIn", { v: entry.version })}</p>
        <h2 class="title" id="wn-title">{entry.title[app.lang]}</h2>
        <p class="lead">{entry.lead[app.lang]}</p>
      </div>
      <button class="btn ghost icon-only x" aria-label={t("news.close")} onclick={close}><Icon name="close" /></button>
    </div>
    <div class="cards">
      {#each entry.cards as c, i (c.picture)}
        <article class="card">
          <NewsPicture picture={c.picture} />
          <span class="n" aria-hidden="true">{String(i + 1).padStart(2, "0")}</span>
          <h3>{c.title[app.lang]}</h3>
          <p>{c.body[app.lang]}</p>
        </article>
      {/each}
    </div>
    <div class="foot">
      <button class="more" onclick={notes}>{t("news.notes", { v: entry.version })}<Icon name="arrow" /></button>
      <span class="cli">{t("news.terminal")} <code>lockpick news</code></span>
      <button class="btn lg" bind:this={main} onclick={see}>
        {latest ? t("news.see") : t("news.start")}<span class="k" aria-hidden="true">↵</span>
      </button>
    </div>
  </div>
</dialog>

<style>
  .wn { padding: 0; border: 0; background: transparent; margin: auto; width: min(920px, calc(100vw - 48px)); color: var(--fg); overflow: visible; }
  .wn::backdrop { background: var(--scrim); }
  .box { background: var(--bg-overlay); border: 1px solid var(--line-2); box-shadow: var(--shadow-lg); border-radius: var(--radius-card); max-height: calc(100vh - 48px); overflow: auto; }
  .head { display: flex; justify-content: space-between; align-items: flex-start; gap: var(--space-5); padding: var(--space-6) var(--space-6) var(--space-5); }
  .title { margin-top: 6px; }
  .lead { color: var(--fg-2); margin-top: var(--space-2); max-width: 62ch; }
  .x { flex: none; color: var(--fg-3); }
  .cards { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); border-top: 1px solid var(--line); border-bottom: 1px solid var(--line); }
  .card { padding: var(--space-5); display: grid; gap: var(--space-3); align-content: start; }
  .card + .card { border-left: 1px solid var(--line); }
  .card h3 { font: var(--weight-strong) var(--type-body) / 1.3 var(--font-sans); }
  .card p { color: var(--fg-2); }
  .n { font: var(--text-xs) / 1 var(--font-sans); color: var(--fg-3); font-variant-numeric: tabular-nums; }
  .foot { display: flex; align-items: center; gap: var(--space-4); padding: var(--space-4) var(--space-6); }
  .more { display: inline-flex; gap: 6px; align-items: center; color: var(--fg-2); }
  .more:hover { color: var(--fg); }
  .cli { font: var(--text-xs) / 1 var(--font-sans); color: var(--fg-3); }
  .cli code { color: var(--fg-3); }
  .foot .btn { margin-left: auto; }
  @media (max-width: 760px) {
    .cards { grid-template-columns: minmax(0, 1fr); }
    .card + .card { border-left: 0; border-top: 1px solid var(--line); }
    .cli { display: none; }
  }
</style>
