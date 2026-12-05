<script lang="ts">
  // Folder watch switch (D19), in the report's header. A real switch (role="switch"),
  // with a fixed accessible name; the state line next to it is for the eye only, the
  // alert below the summary is what screen readers hear.
  import { fmtAgo } from "../lib/i18n";
  import { app, t } from "../lib/state.svelte";
  import { watch, setWatching } from "../lib/watch.svelte";
  import type { FolderInfo } from "../lib/types";
  import { Icon } from "./icons";

  let { folder }: { folder: FolderInfo } = $props();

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

<div class="watch" class:on>
  <button
    class="sw"
    role="switch"
    aria-checked={on}
    aria-label={t("watch.toggle")}
    title={t("watch.toggleHint")}
    disabled={busy}
    onclick={() => setWatching(folder, !on)}
  >
    <Icon name="eye" />
    <span class="lbl">{on ? t("watch.on") : t("watch.toggle")}</span>
    <span class="track" aria-hidden="true"><span class="knob"></span></span>
  </button>
  {#if s}
    <span class="state" class:err={s.status === "error"} aria-hidden="true">
      {#if s.status === "scanning"}<span class="spin"></span>{/if}{line}
    </span>
  {/if}
</div>

<style>
  .watch { display: inline-flex; align-items: center; gap: 10px; min-width: 0; }
  .sw {
    display: inline-flex; align-items: center; gap: 8px; height: var(--control-sm); padding: 0 8px 0 10px;
    font: 500 var(--text-md) / var(--leading-none) var(--sans); color: var(--fg-2);
    border: 1px solid var(--line-2); white-space: nowrap;
    transition: border-color var(--duration-fast) var(--ease), color var(--duration-fast) var(--ease), background-color var(--duration-fast) var(--ease);
  }
  .sw:hover:not(:disabled) { border-color: var(--fg-3); color: var(--fg); }
  .sw:active:not(:disabled) { background: var(--bg-2); }
  .sw:disabled { opacity: 0.55; }
  .on .sw { color: var(--fg); border-color: color-mix(in srgb, var(--ok) 55%, transparent); }
  .on .sw :global(.icon) { color: var(--ok); }

  /* A square switch, like the rest of the app: a track and a knob that slides. */
  .track { position: relative; width: 22px; height: 12px; border: 1px solid var(--fg-3); flex: none; transition: border-color var(--duration-fast) var(--ease), background-color var(--duration-fast) var(--ease); }
  .knob { position: absolute; top: 1px; left: 1px; width: 8px; height: 8px; background: var(--fg-3); transition: transform var(--duration-fast) var(--ease), background-color var(--duration-fast) var(--ease); }
  .on .track { border-color: var(--ok); background: var(--ok-bg); }
  .on .knob { transform: translateX(10px); background: var(--ok); }

  .state { font: 400 var(--text-xs) / 1 var(--mono); color: var(--fg-3); white-space: nowrap; display: inline-flex; align-items: center; gap: 6px; }
  .state.err { color: var(--sev-high); }

  @media (max-width: 1099px) {
    .state { display: none; }
  }
  @media (forced-colors: active) {
    .on .track { forced-color-adjust: none; background: Highlight; border-color: Highlight; }
    .on .knob { forced-color-adjust: none; background: HighlightText; }
    .knob { forced-color-adjust: none; background: ButtonText; }
  }
</style>
