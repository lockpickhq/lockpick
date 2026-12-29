<script lang="ts">
  // What's new (DK0), the sidebar's screen: every version in whats-new.json, newest
  // first, with its 3 cards and the full notes. Built into the app, read offline.
  import { app, t } from "../lib/state.svelte";
  import { entries } from "../lib/whatsnew.svelte";
  import NewsPicture from "./v2/NewsPicture.svelte";
</script>

<!-- A long page with nothing to focus: the region takes the keyboard so it can be scrolled. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div class="scroll" tabindex="0" role="region" aria-label={t("news.title")}>
  <div class="page2">
    <header class="page2-head">
      <div>
        <h1 class="title">{t("news.title")}</h1>
        <p class="lead">{t("news.lead")}</p>
      </div>
    </header>
    {#each entries as e (e.version)}
      <section class="ver" aria-labelledby="v-{e.version}">
        <p class="label">{t("news.version", { v: e.version })} · {e.date}</p>
        <h2 class="title" id="v-{e.version}">{e.title[app.lang]}</h2>
        <p class="lead">{e.lead[app.lang]}</p>
        <div class="cards">
          {#each e.cards as c (c.picture)}
            <article class="card">
              <NewsPicture picture={c.picture} />
              <h3>{c.title[app.lang]}</h3>
              <p>{c.body[app.lang]}</p>
            </article>
          {/each}
        </div>
        <ul class="notes">
          {#each e.notes[app.lang] as n (n)}<li>{n}</li>{/each}
        </ul>
      </section>
    {/each}
  </div>
</div>

<style>
  .scroll { flex: 1; min-height: 0; overflow: auto; }
  .lead { color: var(--fg-2); margin-top: var(--space-2); max-width: 70ch; }
  .ver { padding: var(--space-6) 0; border-bottom: 1px solid var(--line); }
  .ver .title { margin-top: 6px; }
  .cards { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: var(--grid-gutter); margin-top: var(--space-5); }
  .card { display: grid; gap: var(--space-3); align-content: start; padding: var(--space-4); background: var(--bg-1); border: 1px solid var(--line); border-radius: var(--radius-card); }
  .card h3 { font: var(--weight-strong) var(--type-body) / 1.3 var(--font-sans); }
  .card p { color: var(--fg-2); }
  .notes { margin-top: var(--space-5); display: grid; gap: var(--space-2); max-width: 80ch; }
  .notes li { position: relative; padding-left: var(--space-4); color: var(--fg-2); }
  .notes li::before { content: ""; position: absolute; left: 0; top: 0.6em; width: 5px; height: 5px; border-radius: 50%; background: var(--fg-3); }
  @media (max-width: 900px) {
    .cards { grid-template-columns: minmax(0, 1fr); }
  }
</style>
