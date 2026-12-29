<script lang="ts">
  // First run (X9): one screen asks which network features to turn on, all off
  // by default. Rust holds the switches; answering, even with everything off,
  // records the choice so the question does not come back. Esc keeps all off.
  import { onMount } from "svelte";
  import { api } from "../lib/api";
  import { FIRST_RUN } from "../lib/install";
  import { app, t } from "../lib/state.svelte";
  import { sys } from "../lib/sys.svelte";
  import type { NetFeatureId } from "../lib/types";
  import { Icon } from "./icons";

  const features = $derived(FIRST_RUN.map((id) => sys.net.find((f) => f.id === id)).filter((f) => f !== undefined));
  let on = $state<Record<string, boolean>>({});
  let saving = $state(false);
  const any = $derived(Object.values(on).some(Boolean));

  let dialog = $state<HTMLDialogElement | null>(null);
  let main = $state<HTMLButtonElement | null>(null);
  onMount(() => {
    dialog?.showModal();
    main?.focus();
  });

  async function save(choice: Record<string, boolean>) {
    if (saving) return;
    saving = true;
    // One at a time: turning one on may ask the system to confirm.
    for (const id of FIRST_RUN as NetFeatureId[]) {
      const enabled = choice[id] === true;
      try {
        sys.net = await api.setPrivacy(id, enabled);
      } catch {
        // Not confirmed or not saved: record it off, so the answer still counts.
        if (enabled) sys.net = await api.setPrivacy(id, false).catch(() => sys.net);
      }
    }
    saving = false;
    // Whatever happened, the dialog does not stay in the way.
    sys.net = sys.net.map((f) => (FIRST_RUN.includes(f.id) ? { ...f, asked: true } : f));
  }
</script>

<dialog
  bind:this={dialog}
  class="fr"
  aria-labelledby="fr-title"
  aria-describedby="fr-lead"
  oncancel={(e) => {
    e.preventDefault();
    save({});
  }}
>
  <div class="box fade-in">
    <p class="label">{t("first.label")}</p>
    <h2 class="title" id="fr-title">{t("first.title")}</h2>
    <p class="lead" id="fr-lead">{t("first.lead")}</p>
    <ul class="list">
      {#each features as f (f.id)}
        <li class="item" class:on={on[f.id]}>
          <Icon name={f.id === "updates" ? "rescan" : "database"} />
          <div class="what">
            <b id="fr-{f.id}">{t(f.id === "updates" ? "first.updates" : "first.advisory-db")}</b>
            <span>{f.purpose[app.lang]}</span>
            <small>{t("first.hosts", { h: f.hosts.join(", ") })}</small>
          </div>
          <button
            class="sw"
            role="switch"
            aria-checked={on[f.id] === true}
            aria-labelledby="fr-{f.id}"
            disabled={saving}
            onclick={() => (on[f.id] = !on[f.id])}
          >
            <span class="track" aria-hidden="true"><span class="knob"></span></span>
          </button>
        </li>
      {/each}
    </ul>
    <div class="foot">
      <p class="hint">{t("first.later")}</p>
      <button class="btn lg" bind:this={main} disabled={saving} onclick={() => save(on)}>
        {any ? t("first.continue") : t("first.continueOff")}<span class="k" aria-hidden="true">↵</span>
      </button>
    </div>
  </div>
</dialog>

<style>
  .fr { padding: 0; border: 0; background: transparent; margin: auto; width: min(600px, calc(100vw - 48px)); color: var(--fg); overflow: visible; }
  .fr::backdrop { background: var(--scrim); }
  .box { padding: var(--space-6); background: var(--bg-1); border: 1px solid var(--line-2); box-shadow: var(--shadow-lg); border-radius: var(--radius-card); max-height: calc(100vh - 48px); overflow: auto; }
  .title { margin-top: 6px; }
  .lead { color: var(--fg-2); margin-top: var(--space-2); }
  .list { list-style: none; margin: var(--space-5) 0 0; padding: 0; display: grid; gap: var(--space-3); }
  .item { display: flex; gap: var(--space-4); align-items: flex-start; padding: var(--space-4); border: 1px solid var(--line); border-radius: var(--radius-card); color: var(--fg-3); }
  .item > :global(.icon) { flex: none; margin-top: 2px; }
  .item.on > :global(.icon) { color: var(--ok); }
  .what { flex: 1; min-width: 0; display: grid; gap: 4px; }
  .what b { color: var(--fg); font-weight: var(--weight-medium); }
  .what span { color: var(--fg-2); }
  .what small { font-size: var(--text-sm); word-break: break-word; }
  .foot { display: flex; align-items: center; gap: var(--space-4); margin-top: var(--space-5); }
  .hint { flex: 1; font-size: var(--text-sm); color: var(--fg-3); }

  /* The switch of WatchToggle: a track and a knob that slides. */
  .sw { flex: none; display: inline-flex; align-items: center; height: 32px; padding: 0 4px; border-radius: var(--radius-control); }
  .sw:disabled { opacity: 0.55; }
  .track { position: relative; width: 30px; height: 18px; border-radius: 999px; background: var(--bg-3); transition: background-color var(--duration-fast) var(--ease); }
  .knob { position: absolute; top: 3px; left: 3px; width: 12px; height: 12px; border-radius: 50%; background: var(--fg-2); transition: transform var(--duration-fast) var(--ease), background-color var(--duration-fast) var(--ease); }
  .on .track { background: color-mix(in srgb, var(--ok) 35%, transparent); }
  .on .knob { transform: translateX(12px); background: var(--ok); }

  @media (max-width: 640px) {
    .foot { flex-direction: column; align-items: stretch; }
  }
  @media (forced-colors: active) {
    .track { border: 1px solid ButtonText; }
    .on .track { forced-color-adjust: none; background: Highlight; border-color: Highlight; }
    .on .knob { forced-color-adjust: none; background: HighlightText; }
    .knob { forced-color-adjust: none; background: ButtonText; }
  }
</style>
