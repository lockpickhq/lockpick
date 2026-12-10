<script lang="ts">
  import type { Group } from "../lib/groups";
  import { pick, sevLabel } from "../lib/i18n";
  import { catLabel } from "../lib/labels";
  import { categoryOf } from "../lib/score";
  import { app, t, type Resolved } from "../lib/state.svelte";
  import type { Finding } from "../lib/types";
  import { Icon } from "./icons";
  import LeakAssistant from "./LeakAssistant.svelte";
  import AttackRoute from "./v2/AttackRoute.svelte";

  let {
    finding: f,
    group,
    resolved,
    onfix,
  }: { finding: Finding; group: Group | null; resolved: Resolved | null; onfix: (f: Finding) => void } = $props();
  let copied = $state(false);

  const confidence = $derived(t(`f.conf.${f.confidence}`));
  const places = $derived(group && !resolved ? group.findings : []);
  const LEVELS = ["plain", "dev", "audit"] as const;
  const level = $derived(LEVELS[app.explain % 3]);
  const explain = $derived(f.levels ? f.levels[level] : f.explain);

  async function copy(text: string) {
    try {
      await navigator.clipboard.writeText(text);
      copied = true;
      setTimeout(() => (copied = false), 1500);
    } catch {
      /* clipboard unavailable */
    }
  }

  // Engine texts use "1) ... 2) ..." for steps: show them as a list.
  function steps(text: string): string[] {
    const parts = text.split(/\s*(?=\b\d\)\s)/).map((s) => s.replace(/^\d\)\s*/, "").trim()).filter(Boolean);
    return parts.length > 1 ? parts : [text];
  }
  // Inline `code` in engine texts.
  function chunks(text: string): { code: boolean; s: string }[] {
    return text.split(/(`[^`]+`)/).filter(Boolean).map((s) => (s.startsWith("`") && s.endsWith("`") ? { code: true, s: s.slice(1, -1) } : { code: false, s }));
  }
</script>

{#snippet rich(text: string)}
  {#each chunks(text) as c, i (i)}{#if c.code}<code>{c.s}</code>{:else}{c.s}{/if}{/each}
{/snippet}

<article class="d fade-in" aria-labelledby="ftitle">
  <header>
    <div class="meta">
      {#if resolved}
        <span class="tag ok draw"><Icon name="verified" />{t("report.fixed")}</span>
      {:else}
        <span class="sevtag sev-{f.severity}"><span class="dot" aria-hidden="true"></span>{sevLabel(app.lang, f.severity)}</span>
      {/if}
      <span class="tag">{f.rule_id}</span>
      <span class="tag">{catLabel(app.lang, categoryOf(f.category, f.rule_id))}</span>
      {#if f.client_exposed}<span class="tag warn">{t("report.browser")}</span>{/if}
      <span class="conf">{t("f.confidence", { c: confidence })}</span>
    </div>
    <h2 id="ftitle" class:struck={resolved}>{pick(app.lang, f.title)}</h2>
    {#if f.message}<p class="msg sel">{@render rich(pick(app.lang, f.message))}</p>{/if}
  </header>

  {#if places.length > 1}
    <section>
      <h3 id="places-h">{t("f.places", { n: places.length })}</h3>
      <ul class="places" aria-labelledby="places-h">
        {#each places as p (p.fingerprint)}
          <li>
            <button class:on={p.fingerprint === f.fingerprint} aria-current={p.fingerprint === f.fingerprint ? "true" : undefined} onclick={() => (app.place = p.fingerprint)}>
              <span class="pf">{p.file}</span><span class="pl">:{p.line}</span>
              {#if p.message}<span class="pm">{pick(app.lang, p.message)}</span>{/if}
            </button>
          </li>
        {/each}
      </ul>
    </section>
  {/if}

  <section>
    <div class="h3row">
      <h3 id="what-h">{t("f.what")}</h3>
      {#if f.levels}
        <div class="levels" role="radiogroup" aria-labelledby="what-h">
          {#each LEVELS as l, i (l)}
            <button role="radio" aria-checked={level === l} onclick={() => (app.explain = i)}>{t(`f.level.${l}`)}</button>
          {/each}
          <kbd title={t("keys.explain")}>E</kbd>
        </div>
      {/if}
    </div>
    <p class="body sel">{@render rich(pick(app.lang, explain))}</p>
    {#if level === "audit" && (f.cwe?.length || f.owasp?.length)}
      <p class="std mono sel">{[...(f.cwe ?? []), ...(f.owasp ?? []).map((o) => `OWASP ${o}`)].join(" · ")}</p>
    {/if}
  </section>

  <section>
    <h3>{t("f.where")}</h3>
    <figure class="code">
      <figcaption>
        <span class="path sel">{f.file}:{f.line}</span>
        <button class="copy" onclick={() => copy(`${f.file}:${f.line}`)}>
          <Icon name={copied ? "check" : "copy"} />{copied ? t("f.copied") : t("f.copy")}
        </button>
      </figcaption>
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <pre class="sel" tabindex="0" aria-label={`${f.file}:${f.line}`}><code>{#each f.snippet as l (l.line)}<span class="ln" class:hl={l.highlight}><span class="no">{l.line}</span>{l.text || " "}</span>{/each}</code></pre>
    </figure>
  </section>

  {#if f.evidence}
    <section>
      <h3>{t("f.proof")}</h3>
      <pre class="proof sel">{pick(app.lang, f.evidence)}</pre>
      <p class="note">{t("f.proofNote")}</p>
    </section>
  {/if}

  <section class="attack">
    <h3>{t("f.attack")}</h3>
    <p class="body sel">{@render rich(pick(app.lang, f.attack))}</p>
    {#if f.path?.length && !resolved}
      <!-- v3 detail pane: the attacker's path of this very place, step by step, with
           the step a fix breaks; the fix comes right after it. -->
      <div class="route-wrap">
        <p class="label">{t("ap.eyebrow")} · {t("ap.steps", { n: f.path.length })}</p>
        <AttackRoute path={{ finding: f, steps: f.path, more: 0 }} vertical />
      </div>
    {/if}
  </section>

  {#if f.leak && app.folder}
    <!-- A key someone may have copied stays dangerous after the file is fixed: always shown. -->
    <LeakAssistant finding={f} path={app.folder.path} />
  {/if}

  <section>
    <h3>{t("f.fix")}</h3>
    {#if steps(pick(app.lang, f.fix)).length > 1}
      <ol class="steps sel">
        {#each steps(pick(app.lang, f.fix)) as s, i (i)}<li>{@render rich(s)}</li>{/each}
      </ol>
    {:else}
      <p class="body sel">{@render rich(pick(app.lang, f.fix))}</p>
    {/if}
    <div class="fixrow">
      {#if resolved}
        <span class="ok draw"><Icon name="verified" />{t("report.fixed")}</span>
      {:else if f.autofix}
        <button class="btn" onclick={() => onfix(f)}><Icon name="fix" />{t("f.autofix")}<kbd class="onbtn">F</kbd></button>
        <span class="dim small">{group && group.findings.length > 1 ? t("f.fixAll", { n: group.findings.length }) : t("fix.backup")}</span>
      {:else}
        <span class="dim small">{t("f.manual")}</span>
      {/if}
    </div>
  </section>

  {#if f.references.length}
    <section>
      <h3>{t("f.refs")}</h3>
      <ul class="refs sel">{#each f.references as r (r)}<li>{r}</li>{/each}</ul>
    </section>
  {/if}
</article>

<style>
  .d { padding: var(--space-6) var(--space-7) var(--space-9); max-width: 860px; }
  .meta { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; }
  .sevtag { display: inline-flex; align-items: center; gap: 7px; font: 500 var(--text-xs) / 1 var(--mono); color: var(--c); border: 1px solid color-mix(in srgb, var(--c) 50%, transparent); padding: 4px 8px; text-transform: uppercase; letter-spacing: 0.04em; border-radius: var(--radius-pill); }
  .warn { color: var(--sev-high); border-color: color-mix(in srgb, var(--sev-high) 45%, transparent); }
  .conf { font: 400 var(--text-2xs) / 1 var(--mono); color: var(--fg-3); margin-left: 4px; }
  h2 { font: 600 var(--text-2xl) / 1.25 var(--sans); letter-spacing: -0.025em; margin-top: 14px; text-wrap: balance; }
  h2.struck { text-decoration: line-through; text-decoration-color: var(--fg-3); color: var(--fg-2); }
  .msg { margin-top: 8px; color: var(--fg-2); font-size: var(--text-lg); }
  section { margin-top: var(--section-gap); }
  h3 { font: 600 var(--text-sm) / 1 var(--sans); color: var(--fg-2); letter-spacing: 0.01em; margin-bottom: 10px; }
  .h3row { display: flex; align-items: center; justify-content: space-between; gap: var(--space-3); margin-bottom: 10px; }
  .h3row h3 { margin: 0; }
  .levels { display: inline-flex; align-items: center; border: 1px solid var(--line-2); border-radius: var(--radius-control); overflow: hidden; }
  .levels button { min-height: 24px; padding: 0 8px; font: 400 var(--text-xs) / 1 var(--mono); color: var(--fg-2); }
  .levels button + button { border-left: 1px solid var(--line-2); }
  .levels button[aria-checked="true"] { background: var(--btn-bg); color: var(--btn-fg); }
  .levels kbd { margin: 0 4px 0 6px; }
  .std { margin-top: 8px; font-size: var(--text-xs); color: var(--fg-2); }
  .body { font-size: 14.5px; line-height: 1.65; max-width: 70ch; }
  :global(.d code) { font-size: 0.88em; background: var(--bg-2); border: 1px solid var(--line); padding: 1px 5px; border-radius: 5px; }

  .places { border: 1px solid var(--line); max-height: 220px; overflow: auto; border-radius: var(--radius-card); }
  .places li + li { border-top: 1px solid var(--line); }
  .places button { width: 100%; min-height: 32px; display: flex; align-items: baseline; gap: 0; padding: 7px 10px; font: 400 var(--text-sm) / 1.4 var(--mono); color: var(--fg-2); border-left: 2px solid transparent; }
  .places button:hover { background: var(--bg-1); color: var(--fg); }
  .places button.on { background: var(--bg-2); color: var(--fg); border-left-color: var(--fg); }
  .pf { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; }
  .pl { color: var(--fg-3); flex: none; }
  .pm { margin-left: auto; padding-left: 12px; color: var(--fg-3); font-family: var(--sans); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; max-width: 50%; }

  .code { border: 1px solid var(--t-line); background: var(--t-bg); border-radius: var(--radius-card); overflow: hidden; }
  .code figcaption { display: flex; justify-content: space-between; align-items: center; gap: 12px; padding: 6px 8px 6px 12px; border-bottom: 1px solid var(--t-line); background: color-mix(in srgb, var(--t-fg) 4%, var(--t-bg)); font: 400 var(--text-sm) / 1.4 var(--mono); color: #9a9a9a; }
  .copy { display: inline-flex; align-items: center; gap: 6px; min-height: 24px; font: 400 var(--text-2xs) / 1 var(--mono); color: #b0b0b0; border: 1px solid #333; padding: 0 7px; }
  .copy:hover { color: #fff; border-color: #555; }
  .code pre { padding: 10px 0; overflow: auto; font: 400 12.5px/1.6 var(--mono); color: var(--t-fg); }
  .code pre code { background: none; border: 0; padding: 0; font-size: inherit; display: block; min-width: max-content; }
  .ln { display: block; white-space: pre; padding-right: 16px; }
  .ln.hl { background: rgba(255, 95, 95, 0.12); box-shadow: inset 2px 0 0 #ff5f5f; }
  .no { display: inline-block; width: 44px; padding-right: 14px; text-align: right; color: #7a7a7a; user-select: none; }
  .ln.hl .no { color: #ff8a8a; }

  .proof { padding: 12px 14px; border: 1px solid var(--line); border-left: 2px solid var(--sev-critical); background: var(--bg-1); font: 400 12.5px/1.6 var(--mono); white-space: pre-wrap; border-radius: var(--radius-control); word-break: break-word; }
  .note { margin-top: 8px; font: 400 var(--text-xs) / 1.4 var(--mono); color: var(--fg-3); }
  .attack .body { border-left: 2px solid var(--sev-high); padding-left: 14px; }
  .route-wrap { margin-top: var(--space-4); display: grid; gap: var(--space-2); max-width: 70ch; }
  .steps { padding-left: 20px; display: flex; flex-direction: column; gap: 6px; font-size: 14.5px; line-height: 1.6; max-width: 70ch; }
  .steps li::marker { font-family: var(--mono); color: var(--fg-3); font-size: 12px; }
  .fixrow { display: flex; align-items: center; gap: 14px; margin-top: 18px; flex-wrap: wrap; }
  .onbtn { background: transparent; color: inherit; border-color: color-mix(in srgb, currentColor 40%, transparent); margin-left: 2px; }
  .small { font-size: var(--text-sm); }
  .ok { display: inline-flex; align-items: center; gap: 6px; color: var(--ok); font: 500 var(--text-md) / 1 var(--mono); }
  .refs { display: flex; flex-direction: column; gap: 4px; font: 400 var(--text-sm) / 1.5 var(--mono); color: var(--fg-2); word-break: break-all; }
  @media (forced-colors: active) {
    .ln.hl { forced-color-adjust: none; background: Highlight; color: HighlightText; box-shadow: none; }
    .levels button[aria-checked="true"] { forced-color-adjust: none; background: Highlight; color: HighlightText; }
  }
</style>
