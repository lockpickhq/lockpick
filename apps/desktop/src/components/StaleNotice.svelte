<script lang="ts">
  // "This version is old" (X9): the build's own date against this computer's
  // clock, from app_info; nothing is requested to know it. It points to the
  // update settings, and "Not now" puts it off for a while (install.ts).
  import { LOCALE } from "../lib/i18n";
  import { readSnooze, showStale, snoozeUntil } from "../lib/install";
  import { app, t, go } from "../lib/state.svelte";
  import { sys } from "../lib/sys.svelte";
  import { Icon } from "./icons";

  const KEY = "lp.staleSnooze";

  function read(): number | null {
    try {
      return readSnooze(localStorage.getItem(KEY));
    } catch {
      return null;
    }
  }

  let snoozed = $state(read());
  const show = $derived(showStale(app.info, snoozed, Date.now()));
  const updatesOn = $derived(sys.net.find((f) => f.id === "updates")?.enabled ?? false);
  const day = $derived(
    app.info?.built
      ? new Intl.DateTimeFormat(LOCALE[app.lang], { dateStyle: "long", timeZone: "UTC" }).format(new Date(`${app.info.built}T00:00:00Z`))
      : "",
  );

  function later() {
    snoozed = snoozeUntil(Date.now());
    try {
      localStorage.setItem(KEY, String(snoozed));
    } catch {
      /* it comes back next start, which is harmless */
    }
  }
  function open() {
    later();
    go("settings");
  }
</script>

{#if show && app.info}
  <div class="stale fade-in" role="status">
    <Icon name="info" />
    <div class="what">
      <p class="st">{t("stale.title", { d: day })}</p>
      <p>{updatesOn ? t("stale.bodyOn", { v: app.info.version }) : t("stale.bodyOff", { v: app.info.version })}</p>
      <div class="row">
        <button class="btn sm" onclick={open}>{updatesOn ? t("stale.check") : t("stale.turnOn")}</button>
        <button class="btn ghost sm" onclick={later}>{t("stale.later")}</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .stale {
    position: absolute; right: 16px; bottom: 16px; z-index: var(--z-toast); max-width: 420px;
    display: flex; gap: 12px; align-items: flex-start; padding: 14px 16px;
    background: var(--bg-1); border: 1px solid var(--line-2); box-shadow: var(--shadow-lg); border-radius: var(--radius-card);
  }
  .stale > :global(.icon) { color: var(--sev-info); margin-top: 2px; flex: none; }
  .what { display: grid; gap: 4px; min-width: 0; }
  .st { font: 500 var(--text-md) / 1.4 var(--sans); color: var(--fg); }
  .what p:not(.st) { font-size: var(--text-md); color: var(--fg-2); }
  .row { display: flex; gap: 8px; margin-top: 8px; flex-wrap: wrap; }
</style>
