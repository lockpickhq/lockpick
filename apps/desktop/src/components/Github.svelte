<script lang="ts">
  // GitHub (DK4): connect with the device flow, the list of repositories the user gave
  // the lockpick-desktop App, disconnect. Rust does every request and keeps the token
  // in the system keychain; this page sees the code to type and the account's name.
  import { onDestroy } from "svelte";
  import { api, asError, codeOf } from "../lib/api";
  import { fmtAgo } from "../lib/i18n";
  import { clock } from "../lib/clock";
  import { refreshSys } from "../lib/sys.svelte";
  import { app, t, fail, scanRepo, scanning } from "../lib/state.svelte";
  import GradeTile from "./v2/GradeTile.svelte";
  import type { DeviceCode, GithubStatus, RepoList } from "../lib/types";
  import { Icon } from "./icons";

  let status = $state<GithubStatus | null>(null);
  let code = $state<DeviceCode | null>(null);
  let repos = $state<RepoList | null>(null);
  let loading = $state(false);
  let query = $state("");
  let copied = $state(false);
  /** A public repository typed by hand (DK5): no connection needed. */
  let typed = $state("");

  const shown = $derived.by(() => {
    const q = query.trim().toLowerCase();
    const all = repos?.repos ?? [];
    return q ? all.filter((r) => r.full_name.toLowerCase().includes(q)) : all;
  });

  async function load() {
    try {
      status = await api.githubStatus();
      if (status.login && status.enabled) await list();
    } catch (e) {
      fail(e);
    }
  }
  load();

  async function list() {
    loading = true;
    try {
      repos = await api.githubRepos();
    } catch (e) {
      // GitHub took the access back: show the connect button again.
      if (codeOf(asError(e)) === "github-auth") status = await api.githubStatus();
      fail(e);
    } finally {
      loading = false;
    }
  }

  async function connect() {
    try {
      code = await api.githubConnect();
      refreshSys();
      status = await api.githubWait();
      code = null;
      await list();
    } catch (e) {
      code = null;
      if (codeOf(asError(e)) !== "cancelled") fail(e);
    } finally {
      refreshSys();
    }
  }

  async function cancel() {
    await api.githubCancel().catch(() => {});
  }

  async function disconnect() {
    try {
      status = await api.githubDisconnect();
      repos = null;
      query = "";
    } catch (e) {
      fail(e);
    } finally {
      refreshSys();
    }
  }

  async function open(page: "device" | "install" | "authorizations") {
    try {
      await api.githubOpen(page);
    } catch (e) {
      fail(e);
    }
  }

  async function copy() {
    if (!code) return;
    try {
      await navigator.clipboard.writeText(code.user_code);
      copied = true;
      setTimeout(() => (copied = false), 1500);
    } catch {
      /* clipboard unavailable */
    }
  }

  // Leaving the screen while the code is shown stops waiting for it.
  onDestroy(() => {
    if (code) void api.githubCancel().catch(() => {});
  });

  /** The last scan of a repository, from the projects list (DK5). */
  const lastOf = (fullName: string) => app.projects.find((p) => p.remote?.toLowerCase() === fullName.toLowerCase()) ?? null;

  function scanTyped(e: SubmitEvent) {
    e.preventDefault();
    const repo = typed.trim();
    if (repo) void scanRepo(repo);
  }

  const ago = (iso: string | null) => (iso ? fmtAgo(app.lang, Date.parse(iso), clock.now()) : t("gh.never"));
</script>

<div class="scroll">
  <div class="page2 gh">
    <header class="page2-head">
      <div>
        <p class="label">{t("nav.github")}</p>
        <h1 class="title">{t("gh.title")}</h1>
        {#if status?.login}
          <p class="meta"><span>{t("gh.as", { login: status.login })}</span></p>
        {/if}
      </div>
      {#if status?.login}
        <div class="actions">
          <button class="btn ghost" onclick={() => open("install")}><Icon name="plus" />{t("gh.choose")}</button>
          <button class="btn ghost" onclick={disconnect}><Icon name="close" />{t("gh.disconnect")}</button>
        </div>
      {/if}
    </header>

    {#if status && !status.configured}
      <div class="panel">
        <Icon name="info" />
        <p>{t("gh.unavailable")}</p>
      </div>
    {:else if status && !status.login}
      <section class="connect">
        {#if code}
          <p class="lead">{t("gh.typeCode")}</p>
          <div class="code" aria-live="polite">
            <span class="mono big sel" aria-label={t("gh.codeLabel")}>{code.user_code}</span>
            <button class="btn ghost" onclick={copy}><Icon name={copied ? "check" : "copy"} />{copied ? t("f.copied") : t("f.copy")}</button>
          </div>
          <div class="row">
            <button class="btn" onclick={() => open("device")}><Icon name="external" />{t("gh.openDevice")}</button>
            <span class="dim mono">github.com/login/device</span>
          </div>
          <p class="hint" role="status"><span class="spin" aria-hidden="true"></span>{t("gh.waiting")}</p>
          <button class="btn ghost" onclick={cancel}>{t("gh.cancel")}</button>
        {:else}
          <p class="lead">{t("gh.lead")}</p>
          <ul class="facts">
            <li><Icon name="lock" />{t("gh.factKeychain")}</li>
            <li><Icon name="repo" />{t("gh.factRepos")}</li>
            <li><Icon name="globe" />{t("gh.factHosts", { hosts: status.hosts.join(", ") })}</li>
          </ul>
          <button class="btn" onclick={connect}><Icon name="repo" />{t("gh.connect")}</button>
        {/if}
      </section>
    {:else if status?.login}
      {#if !status.enabled}
        <div class="panel">
          <Icon name="info" />
          <p>{t("gh.off")}</p>
        </div>
      {:else}
        <div class="search">
          <Icon name="search" />
          <input type="search" bind:value={query} placeholder={t("gh.search")} aria-label={t("gh.search")} />
          {#if repos}<span class="dim mono">{t("gh.count", { n: shown.length })}</span>{/if}
        </div>
        {#if loading && !repos}
          <p class="hint" role="status"><span class="spin" aria-hidden="true"></span>{t("gh.loading")}</p>
        {:else if repos && repos.repos.length === 0}
          <div class="panel">
            <Icon name="info" />
            <div>
              <p>{t("gh.none")}</p>
              <button class="btn ghost" onclick={() => open("install")}>{t("gh.choose")}</button>
            </div>
          </div>
        {:else if repos}
          <ul class="list" aria-label={t("gh.listLabel")}>
            {#each shown as r (r.full_name)}
              {@const last = lastOf(r.full_name)}
              <li class="tr">
                <GradeTile grade={last?.last_grade ?? null} size="sm" />
                <span class="nm mono">{r.full_name}{#if r.archived} <span class="tag">{t("gh.archived")}</span>{/if}</span>
                <span class="tag">{r.private ? t("gh.private") : t("gh.public")}</span>
                <span class="when">{last ? t("gh.scanned", { when: fmtAgo(app.lang, last.last_scan_at, clock.now()) }) : t("gh.pushed", { when: ago(r.pushed_at) })}</span>
                <button class="btn ghost sm" onclick={() => scanRepo(r.full_name)} disabled={!!app.fetching || scanning()} aria-label={t("gh.scanOne", { repo: r.full_name })}>
                  {#if app.fetching === r.full_name}<span class="spin" aria-hidden="true"></span>{t("gh.downloading")}{:else}<Icon name="rescan" />{t("gh.scan")}{/if}
                </button>
              </li>
            {/each}
          </ul>
          {#if repos.truncated}<p class="hint">{t("gh.truncated", { n: repos.repos.length })}</p>{/if}
        {/if}
      {/if}
      <p class="foot"><Icon name="lock" />{t("gh.foot")} <button class="linkish" onclick={() => open("authorizations")}>{t("gh.revoke")}</button></p>
    {/if}

    {#if status && !code}
      <section class="public" aria-labelledby="gh-public">
        <h2 id="gh-public" class="label">{t("gh.publicTitle")}</h2>
        <p class="lead">{t("gh.publicLead")}</p>
        {#if !status.enabled}
          <p class="hint"><Icon name="info" />{t("gh.off")}</p>
        {/if}
        <form class="typed" onsubmit={scanTyped}>
          <label class="search">
            <Icon name="repo" />
            <input
              aria-label={t("gh.publicLabel")}
              bind:value={typed}
              placeholder={t("gh.publicPlaceholder")}
              autocomplete="off"
              autocapitalize="off"
              spellcheck="false"
              disabled={!status.enabled}
            />
          </label>
          <button class="btn" type="submit" disabled={!status.enabled || !typed.trim() || !!app.fetching || scanning()}>
            {#if app.fetching && app.fetching === typed.trim()}<span class="spin" aria-hidden="true"></span>{t("gh.downloading")}{:else}<Icon name="rescan" />{t("gh.scan")}{/if}
          </button>
        </form>
      </section>
    {/if}
  </div>
</div>

<style>
  .scroll { height: 100%; overflow: auto; }
  .gh .title { margin-top: 6px; }
  .connect { margin-top: var(--space-6); display: flex; flex-direction: column; align-items: flex-start; gap: var(--space-4); max-width: 64ch; }
  .lead { color: var(--fg-2); }
  .facts { display: flex; flex-direction: column; gap: var(--space-2); color: var(--fg-2); }
  .facts li { display: flex; align-items: center; gap: var(--space-2); }
  .facts :global(.icon) { color: var(--fg-3); flex: none; }
  .code { display: flex; align-items: center; gap: var(--space-4); padding: var(--space-4) var(--space-5); border: 1px solid var(--line-2); background: var(--bg-1); }
  .big { font-size: 28px; letter-spacing: 0.12em; }
  .row { display: flex; align-items: center; gap: var(--space-3); flex-wrap: wrap; }
  .hint { display: flex; align-items: center; gap: var(--space-2); color: var(--fg-2); }
  .panel { display: flex; align-items: flex-start; gap: var(--space-3); margin-top: var(--space-6); padding: var(--space-4) var(--space-5); border: 1px solid var(--line-2); background: var(--bg-1); color: var(--fg-2); }
  .panel .btn { margin-top: var(--space-3); }
  .search { display: flex; align-items: center; gap: var(--space-3); margin-top: var(--space-5); padding: 0 var(--space-4); height: 40px; border: 1px solid var(--line-2); background: var(--bg-1); }
  .search :global(.icon) { color: var(--fg-3); }
  .search input { flex: 1; min-width: 0; height: 100%; background: none; border: 0; color: var(--fg); font: var(--type-body) / 1 var(--font-mono); outline: none; }
  .search:focus-within { border-color: var(--key); }
  .list { margin-top: var(--space-3); border: 1px solid var(--line); }
  .tr { display: grid; grid-template-columns: 32px minmax(0, 1fr) auto 180px 120px; align-items: center; gap: var(--space-4); height: var(--grid-row); padding: 0 var(--space-4); border-top: 1px solid var(--line); }
  .tr:first-child { border-top: 0; }
  .nm { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .nm .tag { margin-left: var(--space-2); }
  .when { color: var(--fg-3); font: var(--type-body) / 1 var(--font-mono); white-space: nowrap; }
  .foot { display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-2); margin-top: var(--space-5); color: var(--fg-3); font: var(--type-label) / 1.5 var(--font-mono); }
  .linkish { color: var(--key); font: inherit; }
  .linkish:hover { text-decoration: underline; }
  .dim { color: var(--fg-3); }
  .public { margin-top: var(--space-6); padding-top: var(--space-5); border-top: 1px solid var(--line); display: flex; flex-direction: column; gap: var(--space-3); max-width: 64ch; }
  .typed { display: flex; gap: var(--space-3); align-items: center; }
  .typed .search { flex: 1; margin-top: 0; }
  .typed .btn { height: 40px; }
</style>
