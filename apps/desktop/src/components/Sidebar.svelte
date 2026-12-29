<script lang="ts">
  // The sidebar (0.5): the open project on a card with its screens under it, the other
  // recent projects with their grade, the app's own screens, and at the foot what this
  // copy of Lockpick is using (advisory base, network, plan). In a narrow window only
  // the tiles and icons stay.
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

  const current = $derived(app.folder ? app.projects.find((p) => p.id === app.folder!.project_id) ?? null : null);
  const grade = $derived(app.report && app.folder && app.report.project_id === app.folder.project_id ? app.report.grade : (current?.last_grade ?? null));
  const findings = $derived(app.report?.status === "empty" ? 0 : (app.report?.findings.length ?? 0));
  const paths = $derived(app.report ? pathsOf(app.report).length : 0);
  const fixable = $derived(app.report && !app.historic ? fixableCount(app.report) : 0);
  const watching = $derived(Object.keys(watch.states).length);
  // Every other project the app knows; the open one is the card above them.
  const list = $derived(app.projects.filter((p) => p.id !== app.folder?.project_id).slice(0, 30));

  type Item = { id: Screen; label: string; icon: IconName; count?: number };
  const projectNav = $derived<Item[]>(
    app.report && app.folder
      ? [
          { id: "overview", label: t("nav.overview"), icon: "home" },
          ...(paths ? [{ id: "paths", label: t("nav.paths"), icon: "path", count: paths } satisfies Item] : []),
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
  const isOpen = (p: ProjectEntry) => app.folder?.project_id === p.id;

  async function pick(p: ProjectEntry) {
    if (isOpen(p) && app.report) return go("overview");
    await openProject(p);
  }
  async function choose() {
    try {
      const f = await api.pickFolder();
      if (f) await startScan(f);
    } catch (e) {
      fail(e);
    }
  }
  function toUpdate() {
    go("settings");
    queueMicrotask(() => document.getElementById("net-updates")?.scrollIntoView({ block: "start" }));
  }
  function toDb() {
    go("settings");
    queueMicrotask(() => document.getElementById("set-db")?.scrollIntoView({ block: "start" }));
  }
</script>

<aside class="side" class:narrow aria-label={t("a11y.sidebar")}>
  {#snippet nav(items: Item[], home = false)}
    {#each items as n (n.id)}
      <button class="item" class:on={isOn(n.id) && !(home && n.id === "home" && inProject(app.screen))} aria-current={isOn(n.id) ? "page" : undefined} disabled={scanning() && n.id !== "report"} onclick={() => go(n.id)} title={narrow ? n.label : undefined}>
        <Icon name={n.icon} /><span class="nl">{n.label}</span>
        {#if n.count}
          {#if home}<span class="count" title={t("side.watching", { n: n.count })}><Icon name="eye" />{fmtNum(app.lang, n.count)}</span>
          {:else}<span class="count">{fmtNum(app.lang, n.count)}</span>{/if}
        {/if}
      </button>
    {/each}
  {/snippet}

  <nav class="projects" aria-label={t("nav.projects")}>
    {#if app.folder}
      {#if current}
        {@const open = current}
        <button class="proj current" aria-current="true" disabled={scanning()} onclick={() => pick(open)} title={`${app.folder.name}\n${open.path}`}>
          <GradeTile grade={grade} size="md" />
          <span class="who"><b>{app.folder.name}</b><span class="mono">{folderWhere(app.folder)}</span></span>
        </button>
      {:else}
        <span class="proj current" aria-current="true" title={`${app.folder.name}\n${folderWhere(app.folder)}`}>
          <GradeTile grade={grade} size="md" />
          <span class="who"><b>{app.folder.name}</b><span class="mono">{folderWhere(app.folder)}</span></span>
        </span>
      {/if}
      {#if projectNav.length}<div class="sub" aria-label={t("side.project")}>{@render nav(projectNav)}</div>{/if}
    {/if}

    <div class="phead">
      <p class="sec">{app.folder ? t("side.recent") : t("nav.projects")}</p>
      <button class="add" onclick={choose} disabled={scanning()} title={t("home.choose")}><Icon name="plus" /><span class="sr">{t("home.choose")}</span></button>
    </div>
    <ul>
      {#each list as p (p.id)}
        <li>
          <button class="proj" disabled={scanning()} onclick={() => pick(p)} title={`${p.name}\n${p.path}`}>
            <GradeTile grade={p.last_grade} size="sm" />
            <span class="who"><b>{p.name}</b></span>
          </button>
        </li>
      {:else}
        {#if !app.folder}
          <li class="none"><b>{t("side.noProject")}</b><span>{t("side.pick")}</span></li>
        {/if}
      {/each}
    </ul>
  </nav>

  <nav class="nav" aria-label={t("a11y.nav")}>
    {@render nav(appNav, true)}
  </nav>

  {#if !narrow}
    <div class="foot">
      {#if sys.update}
        <div class="row">
          <span>{t("set.updateFound", { v: sys.update.version })}</span>
          <button class="link" onclick={toUpdate}>{t("side.update")}</button>
        </div>
      {/if}
      {#if sys.db}
        <div class="row">
          <span>{t("side.db")} <b class:warn={sys.db.stale || sys.db.broken}>{shortDate(app.lang, sys.db.date)}</b></span>
          <button class="link" onclick={toDb}>{t("side.update")}</button>
        </div>
      {/if}
      <div class="row">
        <span class="netdot" class:on={netOn.length > 0}>{netOn.length ? t("side.netOn", { what: netText }) : t("side.offline")}</span>
        <span>Free</span>
      </div>
    </div>
  {/if}
</aside>

<style>
  .side { display: flex; flex-direction: column; min-height: 0; min-width: 0; background: var(--side); border-right: 1px solid var(--line); }
  .projects { flex: 1; min-height: 0; overflow: hidden auto; padding: var(--space-3) var(--space-2) var(--space-2); }
  .projects ul { display: grid; grid-template-columns: minmax(0, 1fr); gap: 1px; }
  .phead { display: flex; align-items: center; justify-content: space-between; padding: var(--space-4) var(--space-1) var(--space-1) 10px; }
  .projects > .phead:first-child { padding-top: 0; }
  .sec { font: var(--weight-medium) var(--text-xs) / 1 var(--font-sans); color: var(--fg-3); }
  .add { display: grid; place-items: center; width: 24px; height: 24px; border-radius: 6px; color: var(--fg-3); }
  .add:hover:not(:disabled) { background: var(--hover); color: var(--fg); }
  .proj {
    width: 100%; display: flex; align-items: center; gap: var(--space-3); height: 32px; padding: 0 var(--space-2);
    border-radius: var(--radius-control); text-align: left; color: var(--fg-2);
  }
  button.proj:hover:not(:disabled) { background: var(--hover); color: var(--fg); }
  button.proj:disabled { opacity: 0.6; }
  .proj.current { height: auto; padding: var(--space-2); background: var(--bg-1); border: 1px solid var(--line); border-radius: 10px; margin-bottom: var(--space-3); color: var(--fg); }
  button.proj.current:hover:not(:disabled) { background: var(--bg-2); }
  .who { min-width: 0; flex: 1; }
  .who b { display: block; font: var(--weight-regular) var(--type-small) / 1.3 var(--font-sans); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .current .who b { font-weight: var(--weight-medium); }
  /* A name too long for the sidebar ends in an ellipsis; hovering tells it in
     full and the keyboard focus unfolds it in place. */
  .proj:focus-visible { height: auto; min-height: 32px; }
  .proj:focus-visible .who b, .proj:focus-visible .who span { white-space: normal; overflow-wrap: anywhere; }
  .who span { display: block; font: var(--text-xs) / 1.4 var(--font-mono); color: var(--fg-3); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .none { padding: var(--space-2) 10px; display: grid; gap: 2px; font: var(--type-small) / 1.3 var(--font-sans); }
  .none b { font-weight: var(--weight-medium); }
  .none span { color: var(--fg-3); font-size: var(--text-xs); }
  .sub { display: grid; grid-template-columns: minmax(0, 1fr); gap: 1px; }
  .narrow .projects { padding: var(--space-2) var(--space-2); }
  .narrow .phead { justify-content: center; padding: var(--space-3) 0 var(--space-2); }
  .narrow .sec { display: none; }
  .narrow .proj { justify-content: center; padding: 0; }
  .narrow .proj.current { padding: var(--space-1) 0; margin-bottom: var(--space-2); }
  .narrow .who { display: none; }
  .narrow .none { display: none; }

  .nav { padding: var(--space-2); display: grid; grid-template-columns: minmax(0, 1fr); gap: 1px; align-content: start; }
  .item {
    position: relative; display: flex; align-items: center; gap: var(--space-3);
    height: 32px; padding: 0 var(--space-3) 0 10px; color: var(--fg-2); font: var(--type-small) / 1 var(--font-sans);
    border-radius: var(--radius-control);
  }
  .item :global(.icon) { color: var(--fg-3); }
  .item:hover:not(:disabled) { background: var(--hover); color: var(--fg); }
  .item:disabled { color: var(--fg-disabled); }
  .item.on { background: var(--bg-2); color: var(--fg); }
  .item.on :global(.icon) { color: var(--fg); }
  .nl { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; text-align: left; }
  .count { margin-left: auto; display: inline-flex; align-items: center; gap: 4px; font: var(--text-xs) / 1 var(--font-sans); color: var(--fg-3); font-variant-numeric: tabular-nums; }
  .count :global(.icon) { width: 12px; height: 12px; }

  .narrow .item { justify-content: center; padding: 0; }
  .narrow .nl, .narrow .count { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0); white-space: nowrap; }

  .foot { padding: var(--space-3) var(--space-4) var(--space-4); display: grid; gap: var(--space-2); font: var(--text-xs) / 1.4 var(--font-sans); color: var(--fg-3); }
  .row { display: flex; align-items: center; justify-content: space-between; gap: var(--space-2); }
  .row b { color: var(--fg-2); font-weight: var(--weight-regular); }
  .row b.warn { color: var(--sev-medium); }
  .link { color: var(--link); font: inherit; }
  .link:hover { text-decoration: underline; }
  .netdot { display: inline-flex; align-items: center; gap: 8px; }
  .netdot::before { content: ""; width: 6px; height: 6px; border-radius: var(--radius-pill); background: var(--ok); }
  .netdot.on::before { background: var(--sev-medium); }
  @media (min-width: 1600px) and (min-height: 860px) {
    .item, .proj { height: 38px; }
    .proj.current, .proj:focus-visible { height: auto; }
  }
</style>
