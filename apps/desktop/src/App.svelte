<script lang="ts">
  import { onMount } from "svelte";
  import { api, onFolderDrop } from "./lib/api";
  import { app, t, fail, refreshProjects, startScan, openProject, type Screen } from "./lib/state.svelte";
  import Logo from "./components/Logo.svelte";
  import { Icon, type IconName } from "./components/icons";
  import Home from "./components/Home.svelte";
  import Scanning from "./components/Scanning.svelte";
  import ReportView from "./components/Report.svelte";
  import History from "./components/History.svelte";
  import Settings from "./components/Settings.svelte";
  import PrintReport from "./components/PrintReport.svelte";

  let dragging = $state(false);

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

  onMount(() => {
    refreshProjects();
    api.info().then((i) => (app.info = i)).catch(fail);
    let off = () => {};
    onFolderDrop({
      over: (on) => (dragging = on && app.screen !== "scanning"),
      drop: async (path) => {
        if (app.screen === "scanning") return;
        try {
          await startScan(await api.inspectFolder(path));
        } catch (e) {
          fail(e);
        }
      },
    }).then((f) => (off = f));
    return () => off();
  });

  const nav: { id: Screen; key: "nav.home" | "nav.report" | "nav.history" | "nav.settings"; icon: IconName; needs?: boolean }[] = [
    { id: "home", key: "nav.home", icon: "home" },
    { id: "report", key: "nav.report", icon: "report", needs: true },
    { id: "history", key: "nav.history", icon: "history", needs: true },
  ];

  function go(s: Screen) {
    if (app.screen === "scanning" && app.run && !app.run.error) return;
    app.screen = s;
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape" && app.error) app.error = null;
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="shell" class:dragging>
  <aside class="side" aria-label="Lockpick">
    <div class="brand"><Logo height={17} /></div>
    <nav class="nav">
      {#each nav as n (n.id)}
        <button
          class="nav-i"
          class:on={app.screen === n.id || (n.id === "report" && app.screen === "scanning")}
          disabled={n.needs && !app.report}
          aria-current={app.screen === n.id ? "page" : undefined}
          onclick={() => go(n.id)}
        >
          <span class="ico"><Icon name={n.icon} /></span>
          {t(n.key)}
        </button>
      {/each}
    </nav>

    <div class="projects">
      <p class="eyebrow">{t("nav.projects")}</p>
      {#if app.projects.length === 0}
        <p class="empty">{t("nav.noProjects")}</p>
      {:else}
        <ul>
          {#each app.projects as p (p.id)}
            <li>
              <button
                class="proj"
                class:on={app.folder?.project_id === p.id && app.screen !== "home" && app.screen !== "settings"}
                title={p.path}
                onclick={() => openProject(p)}
              >
                <span class="pname">{p.name}</span>
                <span class="pgrade grade-{p.last_grade.replace('+', 'p')}">{p.last_grade}</span>
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    </div>

    <button class="nav-i settings" class:on={app.screen === "settings"} onclick={() => go("settings")}>
      <span class="ico"><Icon name="settings" /></span>{t("nav.settings")}
    </button>
  </aside>

  <main class="main">
    {#if app.screen === "home"}
      <Home {dragging} />
    {:else if app.screen === "scanning"}
      <Scanning />
    {:else if app.screen === "report" && app.report}
      <ReportView report={app.report} />
    {:else if app.screen === "history" && app.folder}
      <History />
    {:else if app.screen === "settings"}
      <Settings />
    {:else}
      <Home {dragging} />
    {/if}
  </main>

  <footer class="status">
    <span class="live"><span class="dot ok" aria-hidden="true"></span>{t("status.local")}</span>
    <span>{t("status.offline")}</span>
    <span class="grow"></span>
    {#if app.info}
      <span>{t("status.rules", { n: app.info.rules })}</span>
      <span>lockpick {app.info.engine}</span>
    {/if}
  </footer>

  {#if app.error}
    <div class="error" role="alert">
      <div>
        <p class="etitle">{t("err.generic")}</p>
        <p class="sel">{app.error[app.lang]}</p>
      </div>
      <button class="btn ghost sm" onclick={() => (app.error = null)}>{t("err.dismiss")}</button>
    </div>
  {/if}
  {#if app.toast}
    <div class="toast sel" role="status">{app.toast}</div>
  {/if}
</div>

{#if app.report}
  <PrintReport report={app.report} />
{/if}

<style>
  .shell {
    display: grid;
    grid-template-columns: 220px minmax(0, 1fr);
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
  }
  .brand { height: 52px; display: flex; align-items: center; padding: 0 18px; color: var(--fg); border-bottom: 1px solid var(--line); }
  .nav { display: flex; flex-direction: column; padding: 10px 8px; gap: 2px; }
  .nav-i {
    display: flex; align-items: center; gap: 10px; height: 32px; padding: 0 10px;
    font: 400 13px/1 var(--sans); color: var(--fg-2); border-left: 2px solid transparent;
  }
  .nav-i:hover:not(:disabled) { color: var(--fg); background: var(--bg-2); }
  .nav-i:disabled { opacity: 0.4; }
  .nav-i.on { color: var(--fg); background: var(--bg-2); border-left-color: var(--fg); }
  .ico { display: inline-flex; color: var(--fg-3); }
  .nav-i:hover:not(:disabled) .ico, .nav-i.on .ico { color: var(--fg); }
  .projects { padding: 16px 8px 8px; border-top: 1px solid var(--line); flex: 1; min-height: 0; overflow: auto; }
  .projects .eyebrow { padding: 0 10px 10px; }
  .empty { padding: 0 10px; color: var(--fg-3); font-size: 12.5px; }
  .proj {
    width: 100%; display: flex; align-items: center; justify-content: space-between; gap: 8px;
    height: 30px; padding: 0 10px; font: 400 12.5px/1 var(--mono); color: var(--fg-2);
  }
  .proj:hover { background: var(--bg-2); color: var(--fg); }
  .proj.on { background: var(--bg-2); color: var(--fg); }
  .pname { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .pgrade { font: 500 11px/1 var(--mono); padding: 3px 5px; border: 1px solid currentColor; }
  .settings { margin: 8px; }

  .main { grid-row: 1; min-width: 0; min-height: 0; overflow: hidden; display: flex; flex-direction: column; }

  .status {
    grid-column: 1 / -1; display: flex; align-items: center; gap: 16px; padding: 0 12px;
    border-top: 1px solid var(--line); background: var(--bg-1);
    font: 400 11.5px/1 var(--mono); color: var(--fg-3);
  }
  .live { display: inline-flex; align-items: center; gap: 6px; color: var(--fg-2); }
  .dot.ok { background: var(--ok); }
  .grow { flex: 1; }

  .error {
    position: absolute; right: 16px; bottom: 42px; z-index: 30; max-width: 460px;
    display: flex; gap: 16px; align-items: flex-start; padding: 14px 16px;
    background: var(--bg-2); border: 1px solid var(--sev-critical); box-shadow: 0 12px 40px rgba(0, 0, 0, 0.35);
  }
  .etitle { font: 500 13px/1.4 var(--sans); color: var(--sev-critical); margin-bottom: 4px; }
  .error p:last-child { font-size: 13px; color: var(--fg-2); word-break: break-word; }
  .toast {
    position: absolute; left: 50%; bottom: 42px; transform: translateX(-50%); z-index: 30;
    padding: 10px 14px; background: var(--btn-bg); color: var(--btn-fg); font: 400 12.5px/1.4 var(--mono);
    max-width: 70%; word-break: break-all;
  }

  :global(.grade-Ap), :global(.grade-A) { color: var(--ok); }
  :global(.grade-B) { color: var(--sev-info); }
  :global(.grade-C) { color: var(--sev-medium); }
  :global(.grade-D) { color: var(--sev-high); }
  :global(.grade-F) { color: var(--sev-critical); }
</style>
