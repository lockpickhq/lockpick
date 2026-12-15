<script lang="ts">
  // "?" (D8): the shortcuts, read from the same list the key handler runs, so
  // what is shown here is exactly what works.
  import { onMount } from "svelte";
  import { commands, keyLabel, type Section } from "../lib/commands";
  import { app, t } from "../lib/state.svelte";
  import { Icon } from "./icons";

  let dialog = $state<HTMLDialogElement | null>(null);
  const back = document.activeElement as HTMLElement | null;
  onMount(() => {
    dialog?.showModal();
    return () => back?.focus?.();
  });

  const SECTIONS: Section[] = ["go", "report", "project", "view"];
  // Keys that belong to a place rather than a command.
  const extra: Record<Section, { keys: string[]; label: string }[]> = {
    go: [{ keys: ["Esc"], label: t("keys.esc") }],
    report: [
      { keys: ["↑", "↓"], label: t("keys.arrows") },
      { keys: ["Home", "End"], label: t("keys.ends") },
    ],
    project: [{ keys: ["Esc"], label: t("keys.cancelScan") }],
    view: [],
  };
  const close = () => (app.shortcuts = false);
</script>

<dialog
  bind:this={dialog}
  class="keys"
  aria-labelledby="keys-title"
  oncancel={(e) => {
    e.preventDefault();
    close();
  }}
  onclick={(e) => e.target === dialog && close()}
>
  <div class="box fade-in">
    <header>
      <h2 id="keys-title">{t("cmd.shortcuts")}</h2>
      <button class="btn ghost sm icon-only" aria-label={t("fix.close")} onclick={close}><Icon name="close" /></button>
    </header>
    <div class="cols">
      {#each SECTIONS as s (s)}
        <section aria-labelledby="ks-{s}">
          <h3 id="ks-{s}" class="eyebrow">{t(`pal.${s}`)}</h3>
          <dl>
            {#each commands.filter((c) => c.section === s && c.keys) as c (c.id)}
              <div><dt>{t(c.label)}</dt><dd>{#each c.keys ?? [] as k (k)}<kbd>{keyLabel(k)}</kbd>{/each}</dd></div>
            {/each}
            {#each extra[s] as x (x.label)}
              <div><dt>{x.label}</dt><dd>{#each x.keys as k (k)}<kbd>{k}</kbd>{/each}</dd></div>
            {/each}
          </dl>
        </section>
      {/each}
    </div>
    <p class="foot dim">{t("keys.note")}</p>
  </div>
</dialog>

<style>
  .keys { padding: 0; border: 0; background: transparent; margin: 10vh auto auto; width: min(760px, calc(100vw - 48px)); color: var(--fg); overflow: visible; }
  .keys::backdrop { background: var(--scrim); }
  .box { background: var(--bg-overlay); border: 1px solid var(--line-2); box-shadow: var(--shadow-lg); border-radius: var(--radius-card); max-height: 78vh; overflow: auto; }
  header { display: flex; align-items: center; justify-content: space-between; padding: 14px 16px 14px 20px; border-bottom: 1px solid var(--line); }
  h2 { font: var(--weight-strong) var(--text-xl) / 1.2 var(--sans); letter-spacing: -0.02em; }
  .cols { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 8px 32px; padding: 12px 20px 16px; }
  section { padding-top: 10px; }
  dl { margin: 10px 0 0; }
  dl div { display: flex; align-items: center; justify-content: space-between; gap: 12px; min-height: 30px; border-bottom: 1px solid var(--line); font-size: var(--text-md); }
  dt { color: var(--fg-2); }
  dd { margin: 0; display: inline-flex; gap: 3px; flex: none; }
  .foot { padding: 10px 20px 14px; font: var(--text-sm) / 1.4 var(--sans); color: var(--fg-3); border-top: 1px solid var(--line); }
  @media (max-width: 760px) {
    .cols { grid-template-columns: minmax(0, 1fr); }
  }
</style>
