<script lang="ts">
  // The detail of one problem, in the order a person asks: what is it, how someone
  // would use it, where it is, how to fix it; then why, the proof and the references.
  // Technical names (rule id, confidence) close the page.
  import type { Group } from "../lib/groups";
  import { pick } from "../lib/i18n";
  import { catLabel } from "../lib/labels";
  import { categoryOf } from "../lib/score";
  import { app, t, type Resolved } from "../lib/state.svelte";
  import type { Finding } from "../lib/types";
  import { Icon } from "./icons";
  import { inApp } from "../lib/rich";
  import AskAi from "./AskAi.svelte";
  import LeakAssistant from "./LeakAssistant.svelte";
  import AttackRoute from "./v2/AttackRoute.svelte";
  import Sev from "./v2/Sev.svelte";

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
        <Sev sev={f.severity} />
      {/if}
      {#if f.client_exposed}<span class="tag warn">{t("report.browser")}</span>{/if}
    </div>
    <h2 id="ftitle" class:struck={resolved}>{pick(app.lang, f.title)}</h2>
    {#if f.message}<p class="msg sel">{@render rich(pick(app.lang, f.message))}</p>{/if}
  </header>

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

  <section>
    <h3>{t("f.where")}</h3>
    <figure class="code sev-{f.severity}">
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
    <h3>{t("f.fix")}</h3>
    {#if steps(inApp(pick(app.lang, f.fix), app.lang)).length > 1}
      <ol class="steps sel">
        {#each steps(inApp(pick(app.lang, f.fix), app.lang)) as s, i (i)}<li>{@render rich(s)}</li>{/each}
      </ol>
    {:else}
      <p class="body sel">{@render rich(inApp(pick(app.lang, f.fix), app.lang))}</p>
    {/if}
    <div class="fixrow">
      {#if resolved}
        <span class="ok draw"><Icon name="verified" />{t("report.fixed")}</span>
      {:else if f.autofix}
        <button class="btn ghost" onclick={() => onfix(f)}><Icon name="fix" />{t("f.autofix")}<kbd class="onbtn">F</kbd></button>
        <span class="dim small">{group && group.findings.length > 1 ? t("f.fixAll", { n: group.findings.length }) : t("fix.backup")}</span>
      {:else}
        <span class="dim small">{t("f.manual")}</span>
      {/if}
    </div>
  </section>

  {#if f.ai_prompt && !resolved}<AskAi finding={f} />{/if}

  {#if f.leak && app.folder}
    <!-- A key someone may have copied stays dangerous after the file is fixed: always shown. -->
    <LeakAssistant finding={f} path={app.folder.path} />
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

  {#if f.evidence}
    <section>
      <h3>{t("f.proof")}</h3>
      <pre class="proof sel">{pick(app.lang, f.evidence)}</pre>
      <p class="note">{t("f.proofNote")}</p>
    </section>
  {/if}

  {#if f.references.length}
    <section>
      <h3>{t("f.refs")}</h3>
      <ul class="refs sel">{#each f.references as r (r)}<li>{r}</li>{/each}</ul>
    </section>
  {/if}
  <p class="tech sel">
    <span class="mono">{f.rule_id}</span>
    <span>{catLabel(app.lang, categoryOf(f.category, f.rule_id))}</span>
    <span>{t("f.confidence", { c: confidence })}</span>
  </p>
</article>

<style>
  .d { padding: var(--space-5) var(--space-7) var(--space-9); max-width: 860px; }
  .meta { display: flex; flex-wrap: wrap; align-items: center; gap: 6px 8px; font-size: var(--text-sm); color: var(--fg-3); }
  .tech { display: flex; flex-wrap: wrap; gap: 4px var(--space-4); margin-top: var(--space-6); padding-top: var(--space-3); border-top: 1px solid var(--line); font-size: var(--text-xs); color: var(--fg-3); }
  .warn { color: var(--sev-high); background: var(--sev-high-bg); }
  h2 { font: var(--weight-strong) 20px / 1.3 var(--sans); letter-spacing: -0.01em; margin-top: 10px; text-wrap: balance; }
  h2.struck { text-decoration: line-through; text-decoration-color: var(--fg-3); color: var(--fg-2); }
  .msg { margin-top: 6px; color: var(--fg-2); font-size: var(--text-lg); max-width: 70ch; }
  section { margin-top: var(--space-5); }
  h3 { font: var(--weight-medium) var(--text-md) / 1 var(--sans); color: var(--fg-2); margin-bottom: 8px; }
  .h3row { display: flex; align-items: center; justify-content: space-between; gap: var(--space-3); margin-bottom: 8px; }
  .h3row h3 { margin: 0; }
  .levels { display: inline-flex; align-items: center; gap: 2px; padding: 2px; background: var(--bg-1); border: 1px solid var(--line); border-radius: var(--radius-control); }
  .levels button { min-height: 22px; padding: 0 8px; border-radius: 6px; font: var(--text-xs) / 1 var(--sans); color: var(--fg-2); }
  .levels button:hover { color: var(--fg); }
  .levels button[aria-checked="true"] { background: var(--bg-3); color: var(--fg); }
  .levels kbd { margin: 0 4px 0 4px; }
  .std { margin-top: 8px; font-size: var(--text-xs); color: var(--fg-2); }
  .body { font-size: var(--type-body); line-height: 1.6; max-width: 70ch; color: var(--fg-2); text-wrap: pretty; }
  :global(.d code) { font-size: 0.88em; background: var(--bg-2); padding: 1px 5px; border-radius: 5px; color: var(--fg); }

  .places { background: var(--bg-1); border: 1px solid var(--line); max-height: 220px; overflow: auto; border-radius: 10px; padding: 4px; }
  .places button { width: 100%; min-height: 30px; display: flex; align-items: baseline; gap: 0; padding: 6px 8px; border-radius: 6px; font: var(--text-sm) / 1.4 var(--mono); color: var(--fg-2); }
  .places button:hover { background: var(--hover); color: var(--fg); }
  .places button.on { background: var(--bg-2); color: var(--fg); }
  .pf { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; }
  .pl { color: var(--fg-3); flex: none; }
  .pm { margin-left: auto; padding-left: 12px; color: var(--fg-3); font-family: var(--sans); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; max-width: 50%; }

  .code { --c: var(--fg-3); border: 1px solid var(--line); background: var(--bg-1); border-radius: 10px; overflow: hidden; }
  .code.sev-critical { --c: var(--sev-critical); }
  .code.sev-high { --c: var(--sev-high); }
  .code.sev-medium { --c: var(--sev-medium); }
  .code figcaption { display: flex; justify-content: space-between; align-items: center; gap: 12px; padding: 6px 8px 6px 12px; border-bottom: 1px solid var(--line); font: var(--text-sm) / 1.4 var(--mono); color: var(--fg-3); }
  .copy { display: inline-flex; align-items: center; gap: 6px; min-height: 24px; padding: 0 8px; border-radius: 6px; font: var(--text-xs) / 1 var(--sans); color: var(--fg-2); }
  .copy:hover { color: var(--fg); background: var(--hover); }
  .code pre { padding: 8px 0; overflow: auto; font: 12.5px / 1.7 var(--mono); color: var(--fg); }
  .code pre code { background: none; padding: 0; font-size: inherit; display: block; min-width: max-content; }
  .ln { display: block; white-space: pre; padding-right: 16px; }
  .ln.hl { background: var(--bg-2); box-shadow: inset 2px 0 0 var(--c); }
  .no { display: inline-block; width: 44px; padding-right: 14px; text-align: right; color: var(--fg-3); user-select: none; }
  .ln.hl .no { color: var(--c); }

  .proof { padding: 10px 14px; background: var(--bg-1); border: 1px solid var(--line); font: 12.5px / 1.6 var(--mono); white-space: pre-wrap; border-radius: 10px; word-break: break-word; }
  .note { margin-top: 8px; font: var(--text-xs) / 1.4 var(--sans); color: var(--fg-3); }
  .route-wrap { margin-top: var(--space-4); display: grid; gap: var(--space-2); max-width: 70ch; }
  .steps { padding-left: 20px; display: flex; flex-direction: column; gap: 6px; font-size: var(--type-body); line-height: 1.6; max-width: 70ch; color: var(--fg-2); }
  .steps li::marker { font-family: var(--font-sans); color: var(--fg-3); font-size: 12px; font-variant-numeric: tabular-nums; }
  .fixrow { display: flex; align-items: center; gap: 14px; margin-top: 16px; flex-wrap: wrap; }
  .onbtn { background: transparent; color: inherit; border-color: color-mix(in srgb, currentColor 40%, transparent); margin-left: 2px; }
  .small { font-size: var(--text-sm); }
  .ok { display: inline-flex; align-items: center; gap: 6px; color: var(--ok); font: var(--weight-medium) var(--text-md) / 1 var(--sans); }
  .refs { display: flex; flex-direction: column; gap: 4px; font: var(--text-sm) / 1.5 var(--mono); color: var(--fg-2); word-break: break-all; }
  @media (max-width: 1099px) {
    .d { padding: var(--space-4) var(--space-5) var(--space-8); }
  }
  @media (forced-colors: active) {
    .ln.hl { forced-color-adjust: none; background: Highlight; color: HighlightText; box-shadow: none; }
    .levels button[aria-checked="true"] { forced-color-adjust: none; background: Highlight; color: HighlightText; }
  }
  @media (min-width: 1600px) and (min-height: 860px) {
    .d { max-width: 1080px; }
  }
</style>
