<script lang="ts">
  import { onMount, tick } from "svelte";
  import { api, onFolderDrop, onOpenFolder } from "./lib/api";
  import { handleKey, registerReport } from "./lib/commands";
  import { errorText } from "./lib/edge";
  import { app, t, fail, refreshProjects, startScan, openProject, go, scanning, type Screen } from "./lib/state.svelte";
  import { initWatch, watch } from "./lib/watch.svelte";
  import Logo from "./components/Logo.svelte";
  import { Icon, type IconName } from "./components/icons";
  import Home from "./components/Home.svelte";
  import Scanning from "./components/Scanning.svelte";
  import ReportView from "./components/Report.svelte";
  import History from "./components/History.svelte";
  import Compare from "./components/Compare.svelte";
  import Settings from "./components/Settings.svelte";
  import PrintReport from "./components/PrintReport.svelte";
  import CommandPalette from "./components/CommandPalette.svelte";
  import Shortcuts from "./components/Shortcuts.svelte";
  import Tour from "./components/Tour.svelte";

  /** D10: below this window width the report is one column with a sliding detail. */
  const NARROW = 1100;

  let dragging = $state(false);
  let width = $state(window.innerWidth);
  let reportView = $state<ReturnType<typeof ReportView> | null>(null);
  const narrow = $derived(width < NARROW);

  // Theme and language follow the settings, live.
  $effect(() => {
    const root = document.documentElement;
    const dark = window.matchMedia("(prefers-color-scheme: dark)");
    const apply = () => {
      root.dataset.theme = app.theme === "system" ? (dark.matches ? "dark" : "light") : app.theme;
    };
    apply();
    dark.addEventListener("change", apply);
    return () => dark.removeEventListener("change", apply);
  });
  $effect(() => {
    document.documentElement.lang = app.lang === "pt" ? "pt-BR" : "en";
  });
  // D16 and the zoom of D8: one attribute and one property on the root. Set through
  // the CSSOM, which the CSP (style-src 'self') allows, unlike a style attribute.
  $effect(() => {
    document.documentElement.dataset.density = app.density;
  });
  $effect(() => {
    document.documentElement.style.setProperty("zoom", app.zoom);
  });
  // Leaving the narrow layout closes the sliding detail.
  $effect(() => {
    if (!narrow) app.detailOpen = false;
  });

  $effect(() =>
    registerReport({
      move: (d) => reportView?.move(d),
      open: () => {
        if (narrow) app.detailOpen = true;
        else document.querySelector<HTMLElement>(".detail")?.focus({ preventScroll: true });
      },
    }),
  );

  onMount(() => {
    refreshProjects();
    api
      .info()
      .then((i) => {
        app.info = i;
      })
      .catch(fail);
    // D29: the window starts hidden and shows after the first real paint.
    tick().then(() =>
      requestAnimationFrame(() =>
        requestAnimationFrame(() => {
          api.windowReady().catch(() => {
            /* an older backend shows the window by itself */
          });
        }),
      ),
    );
    const offs: (() => void)[] = [];
    const take = async (folder: Parameters<typeof startScan>[0]) => {
      if (scanning()) return;
      await startScan(folder);
    };
    onFolderDrop({
      over: (on) => (dragging = on && !scanning()),
      drop: async (path) => {
        if (scanning()) return;
        try {
          await take(await api.inspectFolder(path));
        } catch (e) {
          fail(e);
        }
      },
    }).then((f) => offs.push(f));
    onOpenFolder((f) => take(f)).then((f) => offs.push(f));
    initWatch().then((f) => offs.push(f));
    return () => offs.forEach((f) => f());
  });

  const nav: { id: Screen; key: "nav.home" | "nav.report" | "nav.history"; icon: IconName; needs?: "report" | "folder" }[] = [
    { id: "home", key: "nav.home", icon: "home" },
    { id: "report", key: "nav.report", icon: "report", needs: "report" },
    { id: "history", key: "nav.history", icon: "history", needs: "folder" },
  ];
  const isOn = (id: Screen) =>
    app.screen === id || (id === "report" && app.screen === "scanning") || (id === "history" && app.screen === "compare");

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape" && app.error && !app.palette && !app.shortcuts) {
      app.error = null;
      return;
    }
    handleKey(e);
  }

  const shownError = $derived(app.error ? errorText(app.lang, app.error) : null);
</script>

<svelte:window onkeydown={onKey} bind:innerWidth={width} />

<a class="skip" href="#main">{t("a11y.skip")}</a>

<div class="shell" class:dragging class:narrow>
  <aside class="side" aria-label={t("a11y.sidebar")}>
    <div class="brand">{#if narrow}<Logo symbol height={17} />{:else}<Logo height={17} />{/if}</div>
    <nav class="nav" aria-label={t("a11y.nav")}>
      {#each nav as n (n.id)}
        <button
          class="nav-i"
          class:on={isOn(n.id)}
          disabled={(n.needs === "report" && !app.report) || (n.needs === "folder" && !app.folder)}
          aria-current={isOn(n.id) ? "page" : undefined}
          onclick={() => go(n.id)}
        >
          <span class="ico"><Icon name={n.icon} /></span>
          <span class="nl">{t(n.key)}</span>
        </button>
      {/each}
      <button class="nav-i search" onclick={() => (app.palette = true)}>
        <span class="ico"><Icon name="search" /></span>
        <span class="nl">{t("nav.search")}</span>
        <span class="kb" aria-hidden="true"><kbd>{navigator.platform.includes("Mac") ? "⌘" : "Ctrl"}</kbd><kbd>K</kbd></span>
      </button>
    </nav>

    <div class="projects">
      <p class="eyebrow" id="proj-h">{t("nav.projects")}</p>
      {#if app.projects.length === 0}
        <p class="empty">{t("nav.noProjects")}</p>
      {:else}
        <ul aria-labelledby="proj-h">
          {#each app.projects as p (p.id)}
            {@const on = app.folder?.project_id === p.id && app.screen !== "home" && app.screen !== "settings"}
            <li>
              <button class="proj" class:on title={p.path} aria-current={on ? "true" : undefined} onclick={() => openProject(p)}>
                <span class="pname">{p.name}</span>
                {#if watch.states[p.id]}
                  <span class="pwatch" class:alert={watch.states[p.id].alert_total > 0}>
                    <Icon name="eye" label={watch.states[p.id].alert_total ? t("watch.badge", { n: watch.states[p.id].alert_total }) : t("watch.on")} />
                  </span>
                {/if}
                <span class="pgrade grade-{p.last_grade.replace('+', 'p')}">{p.last_grade}</span>
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    </div>

    <button class="nav-i settings" class:on={app.screen === "settings"} aria-current={app.screen === "settings" ? "page" : undefined} onclick={() => go("settings")}>
      <span class="ico"><Icon name="settings" /></span><span class="nl">{t("nav.settings")}</span>
    </button>
  </aside>

  <main class="main" id="main" tabindex="-1">
    {#if app.screen === "home"}
      <Home {dragging} />
    {:else if app.screen === "scanning"}
      <Scanning />
    {:else if app.screen === "report" && app.report}
      <ReportView bind:this={reportView} report={app.report} {narrow} />
    {:else if app.screen === "history" && app.folder}
      <History />
    {:else if app.screen === "compare" && app.folder}
      <Compare />
    {:else if app.screen === "settings"}
      <Settings />
    {:else}
      <Home {dragging} />
    {/if}
  </main>

  <footer class="status">
    <span class="live"><span class="dot ok" aria-hidden="true"></span>{t("status.local")}</span>
    <span class="hide-narrow">{t("status.offline")}</span>
    <span class="grow"></span>
    <button class="hint" onclick={() => (app.shortcuts = true)}><kbd>?</kbd>{t("status.shortcuts")}</button>
    {#if app.info}
      <span>{t("status.rules", { n: app.info.rules })}</span>
      <span class="hide-narrow">lockpick {app.info.engine}</span>
    {/if}
  </footer>

  {#if app.error && shownError}
    <div class="error fade-in" role="alert">
      <Icon name="error" />
      <div>
        <p class="etitle">{shownError.title}</p>
        <p class="sel">{shownError.body}</p>
      </div>
      <button class="btn ghost sm" onclick={() => (app.error = null)}>{t("err.dismiss")}</button>
    </div>
  {/if}
  <div class="toast-region" role="status" aria-live="polite">
    {#if app.toast}<div class="toast sel fade-in">{app.toast}</div>{/if}
  </div>

  <Tour />
</div>

{#if app.palette}<CommandPalette />{/if}
{#if app.shortcuts}<Shortcuts />{/if}

{#if app.report}
  <PrintReport report={app.report} />
{/if}

<style>
  .skip {
    position: absolute; left: 8px; top: -60px; z-index: var(--z-toast); padding: 10px 14px;
    background: var(--btn-bg); color: var(--btn-fg); font: 500 var(--text-md) / 1 var(--sans); text-decoration: none;
  }
  .skip:focus { top: 8px; }
  .shell {
    display: grid;
    grid-template-columns: var(--sidebar) minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr) 26px;
    height: 100%;
    position: relative;
  }
  .side {
    grid-row: 1;
    display: flex;
    flex-direction: column;
    border-right: 1px solid var(--line);
    background: var(--bg-1);
    min-height: 0;
    min-width: 0;
  }
  .brand { height: 52px; display: flex; align-items: center; padding: 0 18px; color: var(--fg); border-bottom: 1px solid var(--line); }
  .nav { display: flex; flex-direction: column; padding: 10px 8px; gap: 2px; }
  .nav-i {
    display: flex; align-items: center; gap: 10px; min-height: 32px; padding: 0 10px;
    font: 400 var(--text-md) / 1 var(--sans); color: var(--fg-2); border-left: 2px solid transparent;
    transition: background-color var(--duration-fast) var(--ease), color var(--duration-fast) var(--ease);
  }
  .nav-i:hover:not(:disabled) { color: var(--fg); background: var(--bg-2); }
  .nav-i:disabled { opacity: 0.4; }
  .nav-i.on { color: var(--fg); background: var(--bg-2); border-left-color: var(--fg); }
  .nl { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .kb { display: inline-flex; gap: 2px; }
  .search { margin-top: 6px; color: var(--fg-3); }
  .ico { display: inline-flex; color: var(--fg-3); }
  .nav-i:hover:not(:disabled) .ico, .nav-i.on .ico { color: var(--fg); }
  .projects { padding: 16px 8px 8px; border-top: 1px solid var(--line); flex: 1; min-height: 0; overflow: auto; }
  .projects .eyebrow { padding: 0 10px 10px; }
  .empty { padding: 0 10px; color: var(--fg-3); font-size: var(--text-sm); }
  .proj {
    width: 100%; display: flex; align-items: center; justify-content: space-between; gap: 8px;
    min-height: 30px; padding: 0 10px; font: 400 var(--text-sm) / 1 var(--mono); color: var(--fg-2);
  }
  .proj:hover { background: var(--bg-2); color: var(--fg); }
  .proj.on { background: var(--bg-2); color: var(--fg); }
  .pname { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; flex: 1; text-align: left; }
  .pwatch { display: inline-flex; color: var(--ok); }
  .pwatch.alert { color: var(--sev-high); }
  .pgrade { font: 500 var(--text-2xs) / 1 var(--mono); padding: 3px 5px; border: 1px solid currentColor; }
  .settings { margin: 8px; }

  .main { grid-row: 1; min-width: 0; min-height: 0; overflow: hidden; display: flex; flex-direction: column; outline: none; }

  .status {
    grid-column: 1 / -1; display: flex; align-items: center; gap: 16px; padding: 0 12px;
    border-top: 1px solid var(--line); background: var(--bg-1);
    font: 400 var(--text-xs) / 1 var(--mono); color: var(--fg-3);
  }
  .live { display: inline-flex; align-items: center; gap: 6px; color: var(--fg-2); }
  .dot.ok { background: var(--ok); }
  .grow { flex: 1; }
  .hint { display: inline-flex; align-items: center; gap: 6px; min-height: 24px; color: var(--fg-3); }
  .hint:hover { color: var(--fg); }
  .hint kbd { height: 16px; min-width: 16px; }

  .error {
    position: absolute; right: 16px; bottom: 42px; z-index: var(--z-toast); max-width: 460px;
    display: flex; gap: 12px; align-items: flex-start; padding: 14px 16px;
    background: var(--bg-2); border: 1px solid var(--sev-critical); box-shadow: var(--shadow);
  }
  .error > :global(.icon) { color: var(--sev-critical); margin-top: 2px; }
  .etitle { font: 500 var(--text-md) / 1.4 var(--sans); color: var(--sev-critical); margin-bottom: 4px; }
  .error p:last-child { font-size: var(--text-md); color: var(--fg-2); word-break: break-word; }
  .toast-region { position: absolute; left: 50%; bottom: 42px; transform: translateX(-50%); z-index: var(--z-toast); max-width: 70%; }
  .toast { padding: 10px 14px; background: var(--btn-bg); color: var(--btn-fg); font: 400 var(--text-sm) / 1.4 var(--mono); word-break: break-all; }

  /* D10: in a narrow window the sidebar keeps only its icons. */
  .shell.narrow { --sidebar: 56px; }
  .narrow .brand { padding: 0; justify-content: center; }
  .narrow .nav-i { justify-content: center; padding: 0; }
  .narrow .nl, .narrow .kb, .narrow .hide-narrow { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0); white-space: nowrap; }
  /* Projects stay one Ctrl+K away (and on the start screen); hidden, not focusable. */
  .narrow .projects { visibility: hidden; }
  .narrow .settings { margin: 8px 4px; }
  .narrow .side { position: relative; }

  :global(.grade-Ap), :global(.grade-A) { color: var(--ok); }
  :global(.grade-B) { color: var(--sev-info); }
  :global(.grade-C) { color: var(--sev-medium); }
  :global(.grade-D) { color: var(--sev-high); }
  :global(.grade-F) { color: var(--sev-critical); }
</style>
