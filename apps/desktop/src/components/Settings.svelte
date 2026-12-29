<script lang="ts">
  import { sys, shortDate as sysDate } from "../lib/sys.svelte";
  import { app, t, setLang, setTheme, setDensity, setZoom, ZOOMS, type Theme, type Density } from "../lib/state.svelte";
  import { keyLabel } from "../lib/commands";
  import type { Lang } from "../lib/i18n";
  import { Icon } from "./icons";
  import Logo from "./Logo.svelte";
  import { api, asError } from "../lib/api";
  import type { BackupStatus, DbStatus, NetFeature, UpdateChannel } from "../lib/types";
  import { watch, setWatchNotify } from "../lib/watch.svelte";

  const langs: { id: Lang; label: string }[] = [
    { id: "pt", label: "Português (Brasil)" },
    { id: "en", label: "English" },
  ];
  const themes: { id: Theme; key: "set.system" | "set.dark" | "set.light" }[] = [
    { id: "system", key: "set.system" },
    { id: "dark", key: "set.dark" },
    { id: "light", key: "set.light" },
  ];
  const densities: { id: Density; key: "set.comfortable" | "set.compact" }[] = [
    { id: "comfortable", key: "set.comfortable" },
    { id: "compact", key: "set.compact" },
  ];

  // Network features (D26): Rust holds the switches and does the connecting.
  let net = $state<NetFeature[]>([]);
  let channel = $state<UpdateChannel>("stable");
  let checking = $state(false);
  let checked = $state("");
  api.privacy().then(
    (l) => {
      net = l;
      channel = l.find((f) => f.channel)?.channel ?? "stable";
    },
    () => {},
  );

  async function setNet(f: NetFeature, on: boolean) {
    checked = "";
    try {
      net = await api.setPrivacy(f.id, on);
      sys.net = net;
      if (f.id === "updates" && !on) sys.update = null;
    } catch (e) {
      checked = asError(e)[app.lang];
    }
  }
  async function setChannel(c: UpdateChannel) {
    channel = c;
    sys.update = null;
    await api.setUpdateChannel(c).catch(() => {});
  }
  async function checkNow() {
    checking = true;
    checked = "";
    try {
      const u = await api.updateCheck();
      sys.update = u;
      checked = u ? "" : t("set.upToDate");
    } catch (e) {
      checked = asError(e)[app.lang];
    } finally {
      checking = false;
    }
  }
  // D23: without this button a newer version could only be installed by hand.
  let installing = $state("");
  async function installUpdate() {
    checked = "";
    installing = t("set.updating");
    try {
      await api.updateInstall((p) => {
        installing =
          p.stage === "downloading" && p.total
            ? t("set.downloading", { pct: Math.min(100, Math.round((p.done / p.total) * 100)) })
            : t("set.updating");
      });
    } catch (e) {
      checked = asError(e)[app.lang];
    } finally {
      installing = "";
    }
  }
  // The advisory base (F7): Rust downloads, checks the signature and installs.
  let db = $state<DbStatus | null>(null);
  let updatingDb = $state(false);
  let dbMsg = $state("");
  const dbOn = $derived(net.find((f) => f.id === "advisory-db")?.enabled ?? false);
  api.dbStatus().then(
    (s) => (db = s),
    () => {},
  );
  // S4: backups sealed without the keychain are never silent.
  let backups = $state<BackupStatus | null>(null);
  api.backupStatus().then(
    (s) => (backups = s),
    () => {},
  );
  const shortDate = (iso: string) => sysDate(app.lang, iso);
  async function updateDb() {
    updatingDb = true;
    dbMsg = t("set.dbUpdating");
    try {
      const u = await api.dbUpdate();
      db = u.status;
      sys.db = db;
      dbMsg = u.installed ? t("set.dbInstalled", { d: shortDate(u.status.date) }) : t("set.dbCurrent");
    } catch (e) {
      dbMsg = asError(e)[app.lang];
    } finally {
      updatingDb = false;
    }
  }
  const onOff = $derived([
    { id: "on", label: t("set.netOn") },
    { id: "off", label: t("set.netOff") },
  ]);

  // Radio groups move with the arrows, like native radios (one tab stop each).
  function arrows(e: KeyboardEvent) {
    if (!["ArrowRight", "ArrowLeft", "ArrowDown", "ArrowUp"].includes(e.key)) return;
    const radios = [...(e.currentTarget as HTMLElement).querySelectorAll<HTMLButtonElement>("[role=radio]")];
    const i = radios.indexOf(document.activeElement as HTMLButtonElement);
    const next = radios[(i + (e.key === "ArrowRight" || e.key === "ArrowDown" ? 1 : -1) + radios.length) % radios.length];
    e.preventDefault();
    next.focus();
    next.click();
  }
</script>

{#snippet seg<T extends string>(id: string, items: { id: T; label: string }[], value: T, set: (v: T) => void)}
  <div class="seg" role="radiogroup" aria-labelledby={id} tabindex="-1" onkeydown={arrows}>
    {#each items as it (it.id)}
      <button role="radio" aria-checked={value === it.id} tabindex={value === it.id ? 0 : -1} onclick={() => set(it.id)}>{it.label}</button>
    {/each}
  </div>
{/snippet}

<div class="page">
  <h1>{t("set.title")}</h1>

  <section>
    <h2 id="lang-h">{t("set.lang")}</h2>
    {@render seg("lang-h", langs, app.lang, setLang)}
  </section>

  <section>
    <h2 id="theme-h">{t("set.theme")}</h2>
    {@render seg("theme-h", themes.map((x) => ({ id: x.id, label: t(x.key) })), app.theme, setTheme)}
  </section>

  <section>
    <h2 id="dens-h">{t("set.density")}</h2>
    {@render seg("dens-h", densities.map((x) => ({ id: x.id, label: t(x.key) })), app.density, setDensity)}
    <p class="hint">{t("set.densityHint")}</p>
  </section>

  <section>
    <h2 id="zoom-h">{t("set.zoom")}</h2>
    {@render seg("zoom-h", ZOOMS.map((z) => ({ id: z, label: `${Math.round(Number(z) * 100)} %` })), app.zoom, setZoom)}
    <p class="hint">{t("set.zoomHint", { plus: `${keyLabel("Mod")} +`, minus: `${keyLabel("Mod")} −`, reset: `${keyLabel("Mod")} 0` })}</p>
  </section>

  <section>
    <h2>{t("cmd.shortcuts")}</h2>
    <div class="row">
      <button class="btn ghost" onclick={() => (app.shortcuts = true)}><Icon name="command" />{t("set.showShortcuts")}<kbd>?</kbd></button>
      <button class="btn ghost" onclick={() => (app.palette = true)}><Icon name="search" />{t("cmd.palette")}<kbd>{keyLabel("Mod")}</kbd><kbd>K</kbd></button>
    </div>
  </section>

  <section>
    <h2>{t("set.watch")}</h2>
    <p class="hint top">{t("set.watchHint")}</p>
    <div class="feature">
      <p class="purpose" id="watch-notify-h">{t("set.watchNotify")}</p>
      {@render seg("watch-notify-h", onOff, watch.notify ? "on" : "off", (v) => setWatchNotify(v === "on"))}
      <p class="hint">{t("set.watchNotifyHint")}</p>
      {#if Object.keys(watch.states).length}
        <p class="hint">{t("set.watchCount", { n: Object.keys(watch.states).length })}</p>
      {/if}
    </div>
  </section>

  <section id="set-db">
    <h2>{t("set.db")}</h2>
    {#if db}
      <div class="feature">
        <div class="row center">
          <p>{t("set.dbLine", { d: shortDate(db.date), n: db.advisories.toLocaleString(app.lang === "pt" ? "pt-BR" : "en-US") })}</p>
          <button class="btn ghost" disabled={updatingDb} aria-busy={updatingDb} onclick={updateDb}><Icon name="rescan" />{t("set.dbUpdate")}</button>
        </div>
        <p class="hint">{db.source === "downloaded" ? t("set.dbDownloaded") : t("set.dbBundled")}</p>
        {#if db.stale}<p class="hint warn">{t("set.dbStale", { n: db.age_days })}</p>{/if}
        {#if db.broken}<p class="hint warn">{t("set.dbBroken")}</p>{/if}
        {#if !dbOn}<p class="hint">{t("set.dbOff")}</p>{/if}
      </div>
    {/if}
    <p class="hint" role="status">{dbMsg}</p>
  </section>

  <section>
    <h2>{t("set.net")}</h2>
    <p class="hint top">{t("set.netHint")}</p>
    {#each net as f (f.id)}
      <div class="feature">
        <p class="purpose" id={`net-${f.id}`}>{f.purpose[app.lang]}</p>
        {@render seg(`net-${f.id}`, onOff, f.enabled ? "on" : "off", (v) => setNet(f, v === "on"))}
        <p class="hint">{t("set.netSends", { s: f.sends[app.lang] })}</p>
        <p class="hint mono">{t("set.netHosts")}: {f.hosts.join(", ")}</p>
        {#if f.id === "updates" && f.enabled}
          <h3 id="chan-h">{t("set.channel")}</h3>
          <div class="row">
            {@render seg("chan-h", [{ id: "stable", label: t("set.stable") }, { id: "beta", label: t("set.beta") }] as { id: UpdateChannel; label: string }[], channel, setChannel)}
            <button class="btn ghost" disabled={checking} onclick={checkNow}>{t("set.checkNow")}</button>
          </div>
          {#if sys.update}
            <p role="status">{installing || t("set.updateFound", { v: sys.update.version })}</p>
            <button class="btn primary" data-update disabled={!!installing} aria-busy={!!installing} onclick={installUpdate}>{t("set.installUpdate")}</button>
          {/if}
        {/if}
      </div>
    {/each}
    {#if checked}<p class="hint" role="status">{checked}</p>{/if}
  </section>

  <section>
    <h2>{t("set.about")}</h2>
    <div class="about">
      <Logo height={20} />
      {#if app.info}
        <p>{t("set.version", { v: app.info.version, e: app.info.engine })}</p>
        <p class="dim">{t("set.rules", { r: app.info.rules, a: app.info.advisories })}</p>
      {/if}
      <p class="priv"><Icon name="lock" />{t("set.privacy")}</p>
      {#if backups?.key_store === "file"}
        <p class="priv" role="note"><Icon name="warning" />{t("set.noKeychain")}</p>
        {#if backups.keychain_error}<p class="mono dim sel">{backups.keychain_error}</p>{/if}
      {/if}
      <p class="dim">{t("set.license")} github.com/lockpickhq/lockpick</p>
    </div>
  </section>
</div>

<style>
  .page { padding: var(--space-6) var(--space-7) var(--space-8); overflow: auto; height: 100%; max-width: 820px; margin: 0 auto; }
  h1 { font: var(--weight-strong) var(--text-3xl) / 1.2 var(--sans); letter-spacing: -0.015em; }
  h1 { margin-bottom: var(--space-4); }
  /* One setting per line: its name on the left, the control beside it. */
  section { display: grid; grid-template-columns: 168px minmax(0, 1fr); column-gap: var(--space-5); align-content: start; padding: var(--space-4) 0; border-top: 1px solid var(--line); }
  section > :global(*) { grid-column: 2; justify-self: start; min-width: 0; }
  section > h2 { grid-column: 1; grid-row: 1 / span 40; }
  h2 { font: var(--weight-medium) var(--type-body) / 28px var(--sans); color: var(--fg); }
  .seg { display: inline-flex; flex-wrap: wrap; gap: 2px; padding: 2px; background: var(--bg); border: 1px solid var(--line); border-radius: var(--radius-control); }
  .seg button { min-height: 28px; padding: 0 14px; border-radius: 6px; font-size: var(--text-md); color: var(--fg-2); transition: background-color var(--duration-fast) var(--ease), color var(--duration-fast) var(--ease); }
  .seg button:hover { color: var(--fg); }
  .seg button[aria-checked="true"] { background: var(--bg-3); color: var(--fg); }
  .hint { margin-top: 10px; font-size: var(--text-sm); color: var(--fg-3); }
  .hint.top { margin: 0 0 16px; max-width: 64ch; }
  .feature { display: flex; flex-direction: column; gap: 10px; align-items: flex-start; }
  .feature + .feature { margin-top: var(--space-5); }
  .purpose { max-width: 64ch; color: var(--fg-2); }
  h3 { font: var(--weight-medium) var(--text-md) / 1.2 var(--sans); color: var(--fg-2); margin-top: 8px; }
  .feature .hint { margin-top: 0; max-width: 64ch; }
  .row { display: flex; flex-wrap: wrap; gap: 10px; }
  .row kbd { margin-left: 2px; }
  .row.center { align-items: center; gap: 16px; }
  .hint.warn { color: var(--sev-medium); }
  .about { display: flex; flex-direction: column; gap: 10px; }
  .about :global(svg:not(.icon)) { margin-bottom: 8px; }
  .mono { font-size: var(--text-md); }
  .priv { display: flex; gap: 10px; align-items: flex-start; max-width: 64ch; color: var(--fg-2); margin-top: 6px; }
  .priv :global(.icon) { color: var(--ok); margin-top: 3px; }
  @media (max-width: 1099px) {
    .page { padding: var(--space-5); }
  }
  @media (max-width: 640px) {
    .page { padding: var(--space-4); }
    section { grid-template-columns: minmax(0, 1fr); row-gap: var(--space-2); }
    section > :global(*), section > h2 { grid-column: 1; grid-row: auto; }
  }
  @media (forced-colors: active) {
    .seg button[aria-checked="true"] { forced-color-adjust: none; background: Highlight; color: HighlightText; }
  }
</style>
