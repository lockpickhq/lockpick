<script lang="ts">
  // The sidebar (DK1): the open project and how to switch, the project's screens, the
  // app's screens, and at the foot what this copy of Lockpick is using (plan, advisory
  // base, network). In a narrow window only the icons stay.
  import { api } from "../lib/api";
  import { app, t, go, openProject, startScan, fail, inProject, scanning, folderWhere, type Screen } from "../lib/state.svelte";
  import { sys, shortDate } from "../lib/sys.svelte";
  import { watch } from "../lib/watch.svelte";
  import { fmtNum } from "../lib/i18n";
  import type { ProjectEntry } from "../lib/types";
  import { Icon, type IconName } from "./icons";
  import GradeTile from "./v2/GradeTile.svelte";
  import { pathsOf } from "../lib/paths";
  import { fixableCount } from "../lib/overview";

  let { narrow = false }: { narrow?: boolean } = $props();

  let menuOpen = $state(false);
  let switcher = $state<HTMLButtonElement | null>(null);
  let menu = $state<HTMLDivElement | null>(null);

  const current = $derived(app.folder ? app.projects.find((p) => p.id === app.folder!.project_id) ?? null : null);
  const grade = $derived(app.report && app.folder && app.report.project_id === app.folder.project_id ? app.report.grade : (current?.last_grade ?? null));
  const findings = $derived(app.report?.status === "empty" ? 0 : (app.report?.findings.length ?? 0));
  const paths = $derived(app.report ? pathsOf(app.report).length : 0);
  const fixable = $derived(app.report && !app.historic ? fixableCount(app.report) : 0);
  const watching = $derived(Object.keys(watch.states).length);

  type Item = { id: Screen; label: string; icon: IconName; count?: number; hot?: boolean };
  const projectNav = $derived<Item[]>(
    app.report && app.folder
      ? [
          { id: "overview", label: t("nav.overview"), icon: "home" },
          ...(paths ? [{ id: "paths", label: t("nav.paths"), icon: "path", count: paths, hot: true } satisfies Item] : []),
          ...(fixable ? [{ id: "fixall", label: t("nav.fixAll"), icon: "fix", count: fixable } satisfies Item] : []),
          { id: "report", label: t("nav.findings"), icon: "report", count: findings },
          { id: "history", label: t("nav.history"), icon: "history" },
        ]
      : [],
  );
  const appNav = $derived<Item[]>([
    { id: "home", label: t("nav.projects"), icon: "projects", count: watching || undefined },
    { id: "news", label: t("nav.news"), icon: "news" },
    { id: "settings", label: t("nav.settings"), icon: "settings" },
  ]);

  const isOn = (id: Screen) =>
    app.screen === id ||
    (id === "report" && app.screen === "scanning") ||
    (id === "history" && app.screen === "compare");

  const netOn = $derived(sys.net.filter((f) => f.enabled));
  const netText = $derived(
    netOn.length === 0 ? t("side.netOff") : netOn.length === 1 ? t(netOn[0].id === "updates" ? "side.netUpdates" : netOn[0].id === "github" ? "side.netGithub" : "side.netDb") : t("side.netSome", { n: netOn.length }),
  );

  function toggle() {
    menuOpen = !menuOpen;
    if (menuOpen) queueMicrotask(() => menu?.querySelector<HTMLButtonElement>("button")?.focus());
  }
  function close(focus = true) {
    menuOpen = false;
    if (focus) switcher?.focus();
  }
  function onMenuKey(e: KeyboardEvent) {
    const items = [...(menu?.querySelectorAll<HTMLButtonElement>("button") ?? [])];
    const i = items.indexOf(document.activeElement as HTMLButtonElement);
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      close();
    } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      items[(i + (e.key === "ArrowDown" ? 1 : -1) + items.length) % items.length]?.focus();
    }
  }
  function outside(e: MouseEvent) {
    if (!menuOpen) return;
    const el = e.target as Node;
    if (!menu?.contains(el) && !switcher?.contains(el)) close(false);
  }
  // Tab or Shift+Tab out of the menu and its switcher closes it too: the nav under it
  // stays inert while it is open.
  function onMenuFocusOut(e: FocusEvent) {
    const to = e.relatedTarget as Node | null;
    if (to && !menu?.contains(to) && !switcher?.contains(to)) close(false);
  }
  async function pick(p: ProjectEntry) {
    close();
    // The open project stays as it is (a scan opened from History, a GitHub commit).
    if (app.folder?.project_id === p.id && app.report) return go("overview");
    await openProject(p);
  }
  async function choose() {
    close();
    try {
      const f = await api.pickFolder();
      if (f) await startScan(f);
    } catch (e) {
      fail(e);
    }
  }
  function toDb() {
    go("settings");
    queueMicrotask(() => document.getElementById("set-db")?.scrollIntoView({ block: "start" }));
  }
</script>

<svelte:window onmousedown={outside} />

<aside class="side" class:narrow aria-label={t("a11y.sidebar")}>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="sw-wrap" onfocusout={onMenuFocusOut}>
    <button
      class="switcher"
      bind:this={switcher}
      aria-haspopup="true"
      aria-expanded={menuOpen}
      aria-controls="project-menu"
      disabled={scanning()}
      onclick={toggle}
      title={app.folder ? folderWhere(app.folder) : undefined}
    >
      <GradeTile grade={app.folder ? grade : null} />
      {#if !narrow}
        <span class="who">
          {#if app.folder}
            <b>{app.folder.name}</b><span>{folderWhere(app.folder)}</span>
          {:else}
            <b>{t("side.noProject")}</b><span>{t("side.pick")}</span>
          {/if}
        </span>
        <Icon name="chevron-down" />
      {/if}
      <span class="sr">{t("side.switch")}</span>
    </button>
    {#if menuOpen}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="menu fade-in" id="project-menu" bind:this={menu} onkeydown={onMenuKey}>
        {#if app.projects.length}
          <p class="label">{t("nav.projects")}</p>
          <ul>
            {#each app.projects.slice(0, 8) as p (p.id)}
              <li>
                <button class="m-item" aria-current={app.folder?.project_id === p.id ? "true" : undefined} onclick={() => pick(p)}>
                  <GradeTile grade={p.last_grade} size="sm" />
                  <span class="m-name">{p.name}</span>
                  <span class="m-path">{p.path}</span>
                </button>
              </li>
            {/each}
          </ul>
        {/if}
        <button class="m-item m-new" onclick={choose}><Icon name="folder" /><span class="m-name">{t("home.choose")}</span></button>
      </div>
    {/if}
  </div>

  <!-- Under the open menu: out of reach until it closes, which any click outside does. -->
  <nav class="nav" aria-label={t("a11y.nav")} inert={menuOpen}>
    {#if projectNav.length}
      <p class="label">{t("side.project")}</p>
      {#each projectNav as n (n.id)}
        <button class="item" class:on={isOn(n.id)} aria-current={isOn(n.id) ? "page" : undefined} disabled={scanning() && n.id !== "report"} onclick={() => go(n.id)}>
          <Icon name={n.icon} /><span class="nl">{n.label}</span>
          {#if n.count}<span class="count" class:hot={n.hot}>{fmtNum(app.lang, n.count)}</span>{/if}
        </button>
      {/each}
    {/if}
    <p class="label">Lockpick</p>
    {#each appNav as n (n.id)}
      <button class="item" class:on={isOn(n.id) && !(n.id === "home" && inProject(app.screen))} aria-current={isOn(n.id) ? "page" : undefined} disabled={scanning()} onclick={() => go(n.id)}>
        <Icon name={n.icon} /><span class="nl">{n.label}</span>
        {#if n.count}<span class="count" title={t("side.watching", { n: n.count })}><Icon name="eye" />{fmtNum(app.lang, n.count)}</span>{/if}
      </button>
    {/each}
  </nav>

  {#if !narrow}
    <div class="foot">
      <div class="row"><span>{t("side.plan")}</span><b>Free</b></div>
      {#if sys.db}
        <div class="row">
          <span>{t("side.db")}</span>
          <span><b class:warn={sys.db.stale || sys.db.broken}>{shortDate(app.lang, sys.db.date)}</b> · <button class="link" onclick={toDb}>{t("side.update")}</button></span>
        </div>
      {/if}
      <div class="row"><span class="netdot" class:on={netOn.length > 0}>{t("side.net")}</span><b>{netText}</b></div>
    </div>
  {/if}
</aside>

<style>
  .side { display: flex; flex-direction: column; min-height: 0; min-width: 0; background: var(--bg-1); border-right: 1px solid var(--line); }
  .sw-wrap { position: relative; margin: var(--space-3); }
  .switcher {
    width: 100%; display: flex; align-items: center; gap: var(--space-3); padding: var(--space-2);
    border: 1px solid var(--line); background: var(--bg-2); text-align: left; color: var(--fg-3);
  }
  .switcher:hover:not(:disabled) { border-color: var(--fg-3); }
  .switcher:active:not(:disabled) { background: var(--bg-3); }
  .switcher[aria-expanded="true"] { border-color: var(--line-2); background: var(--bg-3); }
  .who { min-width: 0; flex: 1; }
  .who b { display: block; font: var(--weight-medium) var(--type-body) / 1.3 var(--font-mono); color: var(--fg); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .who span { display: block; font: var(--type-label) / 1.3 var(--font-mono); color: var(--fg-3); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .narrow .sw-wrap { margin: var(--space-2); }
  .narrow .switcher { justify-content: center; padding: var(--space-1); }

  .menu {
    position: absolute; left: 0; top: calc(100% + 4px); z-index: var(--z-overlay); width: 280px; max-height: 60vh; overflow: auto;
    padding: var(--space-2); background: var(--bg-2); border: 1px solid var(--line-2); box-shadow: var(--shadow);
  }
  .menu .label { padding: var(--space-2) var(--space-2) var(--space-1); }
  .m-item { width: 100%; display: grid; grid-template-columns: 22px minmax(0, 1fr); column-gap: var(--space-3); align-items: center; padding: var(--space-2); text-align: left; }
  .m-item:hover, .m-item:focus-visible { background: var(--bg-3); }
  .m-item:focus-visible { outline-offset: -2px; }
  .m-item:active { background: var(--line); }
  .m-item[aria-current] { background: var(--key-bg); }
  .m-name { font: var(--weight-medium) var(--type-body) / 1.3 var(--font-mono); color: var(--fg); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .m-path { grid-column: 2; font: var(--type-label) / 1.3 var(--font-mono); color: var(--fg-3); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .m-new { margin-top: var(--space-1); border-top: 1px solid var(--line); color: var(--fg-2); }
  .m-new :global(.icon) { justify-self: center; }

  .nav { padding: var(--space-2) var(--space-3); display: grid; gap: 2px; align-content: start; }
  .nav .label { padding: var(--space-4) var(--space-2) var(--space-2); }
  .item {
    position: relative; display: flex; align-items: center; gap: var(--space-3);
    height: var(--grid-control); padding: 0 var(--space-2); color: var(--fg-2); font: var(--type-body) / 1 var(--font-sans);
  }
  .item:hover:not(:disabled) { background: var(--bg-2); color: var(--fg); }
  .item:active:not(:disabled) { background: var(--bg-3); }
  .item:focus-visible { outline-offset: -2px; }
  .item:disabled { opacity: 0.45; cursor: not-allowed; }
  .item.on { background: var(--key-bg); color: var(--fg); }
  .item.on::before { content: ""; position: absolute; left: -12px; top: 6px; bottom: 6px; width: 2px; background: var(--key); }
  .item.on :global(.icon) { color: var(--key); }
  .nl { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; text-align: left; }
  .count { margin-left: auto; display: inline-flex; align-items: center; gap: 4px; font: var(--type-label) / 1 var(--font-mono); color: var(--fg-3); }
  .count :global(.icon) { width: 12px; height: 12px; }
  .count.hot { color: var(--sev-critical); }

  .narrow .nav { padding: var(--space-2); }
  .narrow .nav .label { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0); white-space: nowrap; }
  .narrow .item { justify-content: center; padding: 0; }
  .narrow .item.on::before { left: -8px; }
  .narrow .nl, .narrow .count { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0); white-space: nowrap; }

  .foot { margin-top: auto; padding: var(--space-4); border-top: 1px solid var(--line); display: grid; gap: var(--space-2); font: var(--type-label) / 1.5 var(--font-mono); color: var(--fg-3); }
  .row { display: flex; align-items: center; justify-content: space-between; gap: var(--space-2); }
  .row b { color: var(--fg-2); font-weight: var(--weight-medium); }
  .row b.warn { color: var(--sev-medium); }
  .link { color: var(--key); font: inherit; }
  .link:hover { text-decoration: underline; text-underline-offset: 3px; }
  .netdot { display: inline-flex; align-items: center; gap: 6px; }
  .netdot::before { content: ""; width: 6px; height: 6px; background: var(--fg-3); }
  .netdot.on::before { background: var(--key); }
</style>
