<script lang="ts">
  // The app's own title bar (DK1): the symbol and version over the sidebar, where you
  // are, the command palette, and on Windows the window buttons. macOS keeps its
  // traffic lights over the left end; Linux keeps the system bar above this one,
  // so the buttons and the drag are Windows and macOS only.
  import { api, inTauri } from "../lib/api";
  import { keyLabel } from "../lib/commands";
  import { app, t, chrome, inProject, folderWhere } from "../lib/state.svelte";
  import { Icon } from "./icons";
  import Logo from "./Logo.svelte";

  let { narrow = false }: { narrow?: boolean } = $props();

  const project = $derived(!!app.folder && inProject(app.screen));
  const here = $derived(app.screen === "settings" ? t("nav.settings") : app.screen === "news" ? t("nav.news") : t("nav.home"));

  // Mouse down on the bar itself (not a button): drag, or maximize on a double click.
  function down(e: MouseEvent) {
    if (e.button !== 0 || chrome === "linux" || !inTauri) return;
    if ((e.target as HTMLElement).closest("button")) return;
    api.windowControl(e.detail === 2 ? "toggle-maximize" : "drag").catch(() => {});
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<header class="tb" class:mac={chrome === "mac"} class:narrow onmousedown={down}>
  <div class="brand">
    <Logo symbol height={14} />
    {#if !narrow}
      <b>Lockpick</b>
      {#if app.info}<span class="ver">{app.info.version}</span>{/if}
    {/if}
  </div>
  <div class="crumbs">
    {#if project && app.folder}
      <span>{t("nav.projects")}</span><span class="sep" aria-hidden="true">/</span><b title={`${app.folder.name}\n${folderWhere(app.folder)}`}>{app.folder.name}</b>
    {:else}
      <span>Lockpick</span><span class="sep" aria-hidden="true">/</span><b>{here}</b>
    {/if}
  </div>
  <div class="right">
    <button class="palette" onclick={() => (app.palette = true)}>
      <Icon name="search" /><span class="pl">{t("tb.palette")}</span><span class="kbd">{keyLabel("Mod")} K</span>
    </button>
    <button class="ask-open" class:on={app.ask} aria-pressed={app.ask} onclick={() => (app.ask = !app.ask)} title={`${t("cmd.ask")} (${keyLabel("Mod")} J)`}>
      <Icon name="chat" /><span class="pl">{t("cmd.ask")}</span>
    </button>
    {#if chrome === "windows"}
      <button class="wc" aria-label={t("tb.minimize")} title={t("tb.minimize")} onclick={() => api.windowControl("minimize")}><Icon name="minimize" /></button>
      <button class="wc" aria-label={t("tb.maximize")} title={t("tb.maximize")} onclick={() => api.windowControl("toggle-maximize")}><Icon name="maximize" /></button>
      <button class="wc close" aria-label={t("tb.close")} title={t("tb.close")} onclick={() => api.windowControl("close")}><Icon name="close" /></button>
    {/if}
  </div>
</header>

<style>
  .tb {
    display: grid; grid-template-columns: var(--sidebar) minmax(0, 1fr) auto; align-items: center;
    height: var(--grid-titlebar); border-bottom: 1px solid var(--line); background: var(--side); min-width: 0;
  }
  .tb.mac { grid-template-columns: calc(var(--sidebar) + 0px) minmax(0, 1fr) auto; }
  .tb.mac .brand { padding-left: 80px; }
  .brand { display: flex; align-items: center; gap: var(--space-2); padding: 0 var(--space-4); height: 100%; color: var(--fg); min-width: 0; }
  .brand b { font: var(--weight-strong) var(--type-small) / 1 var(--font-sans); letter-spacing: -0.01em; }
  .ver { margin-left: auto; font: var(--text-xs) / 1 var(--font-sans); color: var(--fg-3); font-variant-numeric: tabular-nums; }
  .narrow .brand { justify-content: center; padding: 0; }
  .crumbs { display: flex; align-items: center; gap: var(--space-2); padding: 0 var(--space-4); font: var(--type-small) / 1 var(--font-sans); color: var(--fg-3); min-width: 0; white-space: nowrap; }
  .crumbs b { color: var(--fg); font-weight: var(--weight-medium); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; }
  .crumbs .sep { opacity: 0.6; }
  .right { display: flex; align-items: center; gap: var(--space-1); height: 100%; padding-left: var(--space-2); }
  .palette {
    display: flex; align-items: center; gap: var(--space-2); width: 260px; height: 28px; padding: 0 6px 0 10px; margin-right: var(--space-1);
    border: 1px solid var(--line); background: var(--bg-1); color: var(--fg-3); font: var(--type-small) / 1 var(--font-sans);
    border-radius: var(--radius-control);
  }
  .palette .kbd { margin-left: auto; }
  .palette:hover { color: var(--fg-2); border-color: var(--line-2); }
  .ask-open {
    display: flex; align-items: center; gap: var(--space-2); height: 28px; padding: 0 10px; margin-right: var(--space-2);
    border-radius: var(--radius-control); color: var(--fg-2); font: var(--type-small) / 1 var(--font-sans);
  }
  .ask-open:hover { color: var(--fg); background: var(--hover); }
  .ask-open.on { color: var(--fg); background: var(--bg-2); }
  .kbd { font: var(--text-2xs) / 1 var(--font-mono); padding: 3px 5px; background: var(--bg-3); border-radius: 4px; color: var(--fg-3); }
  .narrow .pl { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0); white-space: nowrap; }
  .narrow .palette { width: auto; padding: 0 6px; }
  .narrow .ask-open { padding: 0 6px; }
  .wc { display: grid; place-items: center; width: 44px; height: 100%; color: var(--fg-3); transition: background-color var(--duration-fast) var(--ease), color var(--duration-fast) var(--ease); }
  .wc:hover { background: var(--bg-3); color: var(--fg); }
  .wc.close:hover, .wc.close:active { background: var(--wc-close); color: var(--wc-close-fg); }
  .wc:focus-visible { outline-offset: -2px; }
  @media (max-width: 1040px) {
    .crumbs > span { display: none; }
  }
  @media (max-width: 640px) {
    .crumbs { padding: 0 var(--space-2); }
    .palette .kbd { display: none; }
  }
  @media (forced-colors: active) {
    .wc.close:hover { forced-color-adjust: none; background: Highlight; color: HighlightText; }
  }
</style>
