<script lang="ts">
  import { onMount, tick } from "svelte";
  import { api, onFolderDrop, onOpenFolder, onUpdateAvailable } from "./lib/api";
  import { handleKey, registerReport } from "./lib/commands";
  import { errorText } from "./lib/edge";
  import { app, t, fail, refreshProjects, startScan, scanning } from "./lib/state.svelte";
  import { refreshSys, sys } from "./lib/sys.svelte";
  import { checkNews, news } from "./lib/whatsnew.svelte";
  import { initWatch } from "./lib/watch.svelte";
  import { Icon } from "./components/icons";
  import TitleBar from "./components/TitleBar.svelte";
  import Sidebar from "./components/Sidebar.svelte";
  import Overview from "./components/Overview.svelte";
  import Home from "./components/Home.svelte";
  import Scanning from "./components/Scanning.svelte";
  import ReportView from "./components/Report.svelte";
  import History from "./components/History.svelte";
  import Compare from "./components/Compare.svelte";
  import Settings from "./components/Settings.svelte";
  import News from "./components/News.svelte";
  import Paths from "./components/Paths.svelte";
  import FixAll from "./components/FixAll.svelte";
  import Github from "./components/Github.svelte";
  import WhatsNew from "./components/WhatsNew.svelte";
  import PrintReport from "./components/PrintReport.svelte";
  import CommandPalette from "./components/CommandPalette.svelte";
  import AskPanel from "./components/AskPanel.svelte";
  import Shortcuts from "./components/Shortcuts.svelte";
  import Tour from "./components/Tour.svelte";
  import FirstRun from "./components/FirstRun.svelte";
  import StaleNotice from "./components/StaleNotice.svelte";
  import { needsAsk } from "./lib/install";

  /** D10: below this window width the report is one column with a sliding detail. */
  const NARROW = 1100;

  let dragging = $state(false);
  let width = $state(window.innerWidth);
  let reportView = $state<ReturnType<typeof ReportView> | null>(null);
  const narrow = $derived(width < NARROW);
  // The sidebar keeps its words down to 760 px: icons alone are a riddle to a first-time user.
  // "Fix all" is three panes: below the narrow width the sidebar gives it its words' room.
  const tiny = $derived(width < 760 || (app.screen === "fixall" && narrow));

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
  // The tray icon follows the report on screen (0.3.1): its grade, and a warning
  // when this scan is worse than the one before. Rust reads both from the history.
  $effect(() => {
    const r = app.report;
    if (!r || app.historic || !r.scan_id || !r.project_id) return;
    api.trayShow(r.project_id, r.scan_id, app.lang).catch(() => {});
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
    const projects = refreshProjects();
    refreshSys();
    api
      .info()
      .then(async (i) => {
        app.info = i;
        // DK0: after an update, the new version's news, once.
        await projects;
        checkNews(i.version, app.projects.length > 0);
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
    // Rust may have found a release before the page was listening: ask once.
    onUpdateAvailable((u) => (sys.update = u)).then(async (f) => {
      offs.push(f);
      const on = (await api.privacy().catch(() => [])).some((n) => n.id === "updates" && n.enabled);
      if (on) sys.update = await api.updateCheck().catch(() => sys.update);
    });
    return () => offs.forEach((f) => f());
  });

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

<div class="win" class:dragging class:narrow class:tiny>
  <TitleBar narrow={tiny} />
  <div class="shell">
    <Sidebar narrow={tiny} />
    <main class="main" id="main" tabindex="-1">
      {#if app.screen === "home"}
        <Home {dragging} />
      {:else if app.screen === "scanning"}
        <Scanning />
      {:else if app.screen === "overview" && app.report}
        <Overview report={app.report} />
      {:else if app.screen === "fixall" && app.report && app.folder}
        <FixAll />
      {:else if app.screen === "paths" && app.report}
        <Paths report={app.report} />
      {:else if app.screen === "report" && app.report}
        <ReportView bind:this={reportView} report={app.report} {narrow} />
      {:else if app.screen === "history" && app.folder}
        <History />
      {:else if app.screen === "compare" && app.folder}
        <Compare />
      {:else if app.screen === "settings"}
        <Settings />
      {:else if app.screen === "news"}
        <News />
      {:else if app.screen === "github"}
        <Github />
      {:else}
        <Home {dragging} />
      {/if}
    </main>
    {#if app.ask}<AskPanel />{/if}
  </div>

  {#if app.error && shownError}
    <div class="error fade-in" role="alert">
      <Icon name="error" />
      <div>
        <p class="etitle">{shownError.title}</p>
        <p class="sel">{shownError.body}</p>
        <!-- S8: the technical text, apart and copyable. -->
        {#if shownError.detail}<details><summary>{t("err.details")}</summary><pre class="sel">{shownError.detail}</pre></details>{/if}
      </div>
      <button class="btn ghost sm" onclick={() => (app.error = null)}>{t("err.dismiss")}</button>
    </div>
  {/if}
  <div class="toast-region" role="status" aria-live="polite">
    {#if app.toast}<div class="toast sel fade-in">{app.toast}</div>{/if}
  </div>

  <Tour />
</div>

{#if news.open}<WhatsNew entry={news.open} />{:else if needsAsk(sys.net)}<FirstRun />{/if}
{#if !app.error}<StaleNotice />{/if}
{#if app.palette}<CommandPalette />{/if}
{#if app.shortcuts}<Shortcuts />{/if}

{#if app.report}
  <PrintReport report={app.report} />
{/if}

<style>
  .skip {
    position: absolute; left: 8px; top: -60px; z-index: var(--z-toast); padding: 10px 14px;
    background: var(--btn-bg); color: var(--btn-fg); font: var(--weight-medium) var(--text-md) / 1 var(--sans); text-decoration: none;
  }
  .skip:focus { top: 8px; }
  .win { display: grid; grid-template-rows: auto minmax(0, 1fr); height: 100%; position: relative; }
  .shell { display: grid; grid-template-columns: var(--sidebar) minmax(0, 1fr); min-height: 0; position: relative; }
  .main { min-width: 0; min-height: 0; overflow: hidden; display: flex; flex-direction: column; outline: none; }

  .error {
    position: absolute; right: 16px; bottom: 16px; z-index: var(--z-toast); max-width: 460px;
    display: flex; gap: 12px; align-items: flex-start; padding: 14px 16px;
    background: var(--bg-overlay); border: 1px solid var(--line-2); box-shadow: var(--shadow-lg); border-radius: var(--radius-card);
  }
  .error > :global(.icon) { color: var(--danger); margin-top: 2px; }
  .etitle { font: var(--weight-medium) var(--text-md) / 1.4 var(--sans); color: var(--danger); margin-bottom: 4px; }
  .error p:last-child { font-size: var(--text-md); color: var(--fg-2); word-break: break-word; }
  .toast-region { position: absolute; left: 50%; bottom: 16px; transform: translateX(-50%); z-index: var(--z-toast); max-width: 70%; }
  .toast { padding: 10px 16px; background: var(--fg); color: var(--bg); font: var(--weight-medium) var(--text-sm) / 1.4 var(--sans); word-break: break-word; border-radius: var(--radius-pill); box-shadow: var(--shadow-lg); }

  .win.narrow { --sidebar: 224px; }
  /* D10: in a very small window the sidebar keeps only its icons. */
  .win.tiny { --sidebar: 56px; }
  :global(.grade-Ap), :global(.grade-A) { color: var(--ok); }
  :global(.grade-B) { color: var(--sev-info); }
  :global(.grade-C) { color: var(--sev-medium); }
  :global(.grade-D) { color: var(--sev-high); }
  :global(.grade-F) { color: var(--sev-critical); }
</style>
