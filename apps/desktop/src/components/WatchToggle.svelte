<script lang="ts">
  // Folder watch switch (D19), in the report's header, or as a card on the overview
  // (card: the eye, what it does and the switch at the right end, 0.5). A real switch (role="switch"),
  // with a fixed accessible name; the state line next to it is for the eye only, the
  // alert below the summary is what screen readers hear.
  import { fmtAgo } from "../lib/i18n";
  import { app, t } from "../lib/state.svelte";
  import { watch, setWatching } from "../lib/watch.svelte";
  import type { FolderInfo } from "../lib/types";
  import { Icon } from "./icons";

  let { folder, card = false }: { folder: FolderInfo; card?: boolean } = $props();

  const s = $derived(watch.states[folder.project_id] ?? null);
  const on = $derived(!!s);
  const busy = $derived(watch.busy.includes(folder.project_id));

  // "checked 10 s ago" stays true while the window is open.
  let now = $state(Date.now());
  $effect(() => {
    if (!on) return;
    const id = setInterval(() => (now = Date.now()), 10_000);
    return () => clearInterval(id);
  });
  const line = $derived(
    !s
      ? ""
      : s.status === "scanning"
        ? t("watch.scanning")
        : s.checked_at
          ? t("watch.checked", { ago: fmtAgo(app.lang, s.checked_at, Math.max(now, s.checked_at)) })
          : t("watch.waiting"),
  );
</script>

<div class="watch" class:on class:card>
  {#if card}
    <Icon name="eye" />
    <div class="what"><b>{on ? t("watch.on") : t("watch.toggle")}</b><small>{s ? line : t("watch.toggleHint")}</small></div>
  {/if}
  <button
    class="sw"
    role="switch"
    aria-checked={on}
    aria-label={t("watch.toggle")}
    title={t("watch.toggleHint")}
    disabled={busy}
    onclick={() => setWatching(folder, !on)}
  >
    {#if !card}<Icon name="eye" />{/if}
    <span class="lbl" class:sr={card}>{on ? t("watch.on") : t("watch.toggle")}</span>
    <span class="track" aria-hidden="true"><span class="knob"></span></span>
  </button>
  {#if s && !card}
    <span class="state" class:err={s.status === "error"} aria-hidden="true">
      {#if s.status === "scanning"}<span class="spin"></span>{/if}{line}
    </span>
  {/if}
</div>

<style>
  .watch { display: inline-flex; align-items: center; gap: 10px; min-width: 0; }
  .sw {
    display: inline-flex; align-items: center; gap: 8px; height: var(--control-sm); padding: 0 8px 0 10px;
    font: var(--weight-medium) var(--text-md) / var(--leading-none) var(--sans); color: var(--fg-2);
    border: 1px solid var(--line-2); border-radius: var(--radius-control); white-space: nowrap;
    transition: border-color var(--duration-fast) var(--ease), color var(--duration-fast) var(--ease), background-color var(--duration-fast) var(--ease);
  }
  .sw:hover:not(:disabled) { background: var(--hover); color: var(--fg); }
  .sw:disabled { color: var(--fg-disabled); border-color: var(--line); }
  .on .sw { color: var(--fg); }
  .on :global(.icon) { color: var(--ok); }

  /* A round switch: a track and a knob that slides. */
  .track { position: relative; width: 30px; height: 18px; border-radius: 999px; background: var(--bg-3); flex: none; transition: background-color var(--duration-fast) var(--ease); }
  .knob { position: absolute; top: 3px; left: 3px; width: 12px; height: 12px; border-radius: 50%; background: var(--fg-2); transition: transform var(--duration-fast) var(--ease), background-color var(--duration-fast) var(--ease); }
  .on .track { background: color-mix(in srgb, var(--ok) 35%, transparent); }
  .on .knob { transform: translateX(12px); background: var(--ok); }

  .state { font: 400 var(--text-xs) / 1 var(--sans); color: var(--fg-3); white-space: nowrap; display: inline-flex; align-items: center; gap: 6px; }
  .state.err { color: var(--sev-high); }

  .card { display: flex; gap: var(--space-4); padding: var(--space-3) var(--space-5); background: var(--bg-1); border: 1px solid var(--line); border-radius: var(--radius-card); color: var(--fg-2); }
  .card > :global(.icon) { color: var(--fg-3); flex: none; }
  .card.on > :global(.icon) { color: var(--ok); }
  .what { flex: 1; min-width: 0; }
  .what b { display: block; color: var(--fg); font-weight: var(--weight-medium); }
  .what small { display: block; color: var(--fg-3); font-size: var(--text-sm); }
  /* position: the hidden label is absolute and must stay inside the card. */
  .card .sw { position: relative; border: 0; padding: 0 4px; height: 32px; }
  .card .sw:hover:not(:disabled) { background: transparent; }

  @media (max-width: 1099px) {
    .state { display: none; }
  }
  @media (forced-colors: active) {
    .track { border: 1px solid ButtonText; }
    .on .track { forced-color-adjust: none; background: Highlight; border-color: Highlight; }
    .on .knob { forced-color-adjust: none; background: HighlightText; }
    .knob { forced-color-adjust: none; background: ButtonText; }
  }
</style>
