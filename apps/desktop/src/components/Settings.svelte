<script lang="ts">
  import { app, t, setLang, setTheme, type Theme } from "../lib/state.svelte";
  import type { Lang } from "../lib/i18n";
  import Logo from "./Logo.svelte";

  const langs: { id: Lang; label: string }[] = [
    { id: "pt", label: "Português (Brasil)" },
    { id: "en", label: "English" },
  ];
  const themes: { id: Theme; key: "set.system" | "set.dark" | "set.light" }[] = [
    { id: "system", key: "set.system" },
    { id: "dark", key: "set.dark" },
    { id: "light", key: "set.light" },
  ];
</script>

<div class="page">
  <h1>{t("set.title")}</h1>

  <section>
    <h2 id="lang-h">{t("set.lang")}</h2>
    <div class="seg" role="radiogroup" aria-labelledby="lang-h">
      {#each langs as l (l.id)}
        <button role="radio" aria-checked={app.lang === l.id} onclick={() => setLang(l.id)}>{l.label}</button>
      {/each}
    </div>
  </section>

  <section>
    <h2 id="theme-h">{t("set.theme")}</h2>
    <div class="seg" role="radiogroup" aria-labelledby="theme-h">
      {#each themes as th (th.id)}
        <button role="radio" aria-checked={app.theme === th.id} onclick={() => setTheme(th.id)}>{t(th.key)}</button>
      {/each}
    </div>
  </section>

  <section>
    <h2>{t("set.about")}</h2>
    <div class="about">
      <Logo height={20} />
      {#if app.info}
        <p class="mono">{t("set.version", { v: app.info.version, e: app.info.engine })}</p>
        <p class="mono dim">{t("set.rules", { r: app.info.rules, a: app.info.advisories })}</p>
      {/if}
      <p class="priv"><span class="lock" aria-hidden="true">■</span>{t("set.privacy")}</p>
      <p class="dim">{t("set.license")} github.com/lockpickhq/lockpick</p>
    </div>
  </section>
</div>

<style>
  .page { padding: 48px 56px; overflow: auto; height: 100%; max-width: 820px; }
  h1 { font: 400 28px/1.15 var(--mono); letter-spacing: -0.03em; }
  section { margin-top: 36px; padding-top: 24px; border-top: 1px solid var(--line); }
  h2 { font: 400 12px/1 var(--mono); color: var(--fg-3); margin-bottom: 14px; }
  .seg { display: inline-flex; border: 1px solid var(--line-2); }
  .seg button { padding: 9px 16px; font-size: 13px; color: var(--fg-2); }
  .seg button + button { border-left: 1px solid var(--line-2); }
  .seg button:hover { color: var(--fg); }
  .seg button[aria-checked="true"] { background: var(--btn-bg); color: var(--btn-fg); }
  .about { display: flex; flex-direction: column; gap: 10px; }
  .about :global(svg) { margin-bottom: 8px; }
  .mono { font-size: 13px; }
  .priv { display: flex; gap: 10px; align-items: baseline; max-width: 64ch; color: var(--fg-2); margin-top: 6px; }
  .lock { color: var(--ok); font-size: 9px; }
</style>
