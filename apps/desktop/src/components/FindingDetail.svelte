<script lang="ts">
  import { pick, sevLabel } from "../lib/i18n";
  import { app, t } from "../lib/state.svelte";
  import type { Resolved } from "../lib/state.svelte";
  import type { Finding } from "../lib/types";

  let { finding: f, resolved, onfix }: { finding: Finding; resolved: Resolved | null; onfix: (f: Finding) => void } = $props();
  let copied = $state(false);

  const confidence = $derived(
    app.lang === "pt" ? { high: "alta", medium: "média", low: "baixa" }[f.confidence] : f.confidence,
  );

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

<article class="d" aria-labelledby="ftitle">
  <header>
    <div class="meta">
      {#if resolved}
        <span class="tag ok">✓ {t("report.fixed")}</span>
      {:else}
        <span class="sevtag sev-{f.severity}"><span class="dot" aria-hidden="true"></span>{sevLabel(app.lang, f.severity)}</span>
      {/if}
      <span class="tag">{f.rule_id}</span>
      <span class="tag">{f.category}</span>
      {#if f.client_exposed}<span class="tag warn">{t("report.browser")}</span>{/if}
      <span class="conf">{t("f.confidence", { c: confidence })}</span>
    </div>
    <h2 id="ftitle" class:struck={resolved}>{pick(app.lang, f.title)}</h2>
    {#if f.message}<p class="msg sel">{@render rich(pick(app.lang, f.message))}</p>{/if}
  </header>

  <section>
    <h3>{t("f.what")}</h3>
    <p class="body sel">{@render rich(pick(app.lang, f.explain))}</p>
  </section>

  <section>
    <h3>{t("f.where")}</h3>
    <figure class="code">
      <figcaption>
        <span class="path sel">{f.file}:{f.line}</span>
        <button class="copy" onclick={() => copy(`${f.file}:${f.line}`)}>{copied ? t("f.copied") : t("f.copy")}</button>
      </figcaption>
      <pre class="sel"><code>{#each f.snippet as l (l.line)}<span class="ln" class:hl={l.highlight}><span class="no">{l.line}</span>{l.text || " "}</span>{/each}</code></pre>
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
  </section>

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
        <span class="ok">✓ {t("report.fixed")}</span>
      {:else if f.autofix}
        <button class="btn" onclick={() => onfix(f)}>{t("f.autofix")}</button>
        <span class="dim small">{t("fix.backup")}</span>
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
  .d { padding: 24px 28px 48px; max-width: 860px; }
  .meta { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; }
  .sevtag { display: inline-flex; align-items: center; gap: 7px; font: 500 11.5px/1 var(--mono); color: var(--c); border: 1px solid color-mix(in srgb, var(--c) 50%, transparent); padding: 4px 7px; text-transform: uppercase; letter-spacing: 0.04em; }
  .warn { color: var(--sev-high); border-color: color-mix(in srgb, var(--sev-high) 45%, transparent); }
  .conf { font: 400 11px/1 var(--mono); color: var(--fg-3); margin-left: 4px; }
  h2 { font: 400 22px/1.25 var(--mono); letter-spacing: -0.025em; margin-top: 14px; text-wrap: balance; }
  h2.struck { text-decoration: line-through; text-decoration-color: var(--fg-3); color: var(--fg-2); }
  .msg { margin-top: 8px; color: var(--fg-2); font-size: 14px; }
  section { margin-top: 26px; }
  h3 { font: 400 12px/1 var(--mono); color: var(--fg-3); letter-spacing: 0.02em; margin-bottom: 10px; }
  .body { font-size: 14.5px; line-height: 1.65; max-width: 70ch; }
  :global(.d code) { font-size: 0.88em; background: var(--bg-2); border: 1px solid var(--line); padding: 1px 5px; }

  .code { border: 1px solid var(--t-line); background: var(--t-bg); }
  .code figcaption { display: flex; justify-content: space-between; gap: 12px; padding: 8px 12px; border-bottom: 1px solid var(--t-line); background: #141414; font: 400 12px/1.4 var(--mono); color: #9a9a9a; }
  .copy { font: 400 11px/1 var(--mono); color: #9a9a9a; border: 1px solid #333; padding: 4px 7px; }
  .copy:hover { color: #fff; }
  .code pre { padding: 10px 0; overflow: auto; font: 400 12.5px/1.6 var(--mono); color: var(--t-fg); }
  .code pre code { background: none; border: 0; padding: 0; font-size: inherit; display: block; min-width: max-content; }
  .ln { display: block; white-space: pre; padding-right: 16px; }
  .ln.hl { background: rgba(255, 95, 95, 0.12); box-shadow: inset 2px 0 0 #ff5f5f; }
  .no { display: inline-block; width: 44px; padding-right: 14px; text-align: right; color: #5c5c5c; user-select: none; }
  .ln.hl .no { color: #ff8a8a; }

  .proof { padding: 12px 14px; border: 1px solid var(--line); border-left: 2px solid var(--sev-critical); background: var(--bg-1); font: 400 12.5px/1.6 var(--mono); white-space: pre-wrap; word-break: break-word; }
  .note { margin-top: 8px; font: 400 11.5px/1.4 var(--mono); color: var(--fg-3); }
  .attack .body { border-left: 2px solid var(--sev-high); padding-left: 14px; }
  .steps { padding-left: 20px; display: flex; flex-direction: column; gap: 6px; font-size: 14.5px; line-height: 1.6; max-width: 70ch; }
  .steps li::marker { font-family: var(--mono); color: var(--fg-3); font-size: 12px; }
  .fixrow { display: flex; align-items: center; gap: 14px; margin-top: 18px; flex-wrap: wrap; }
  .small { font-size: 12.5px; }
  .ok { color: var(--ok); font: 500 13px/1 var(--mono); }
  .refs { display: flex; flex-direction: column; gap: 4px; font: 400 12px/1.5 var(--mono); color: var(--fg-2); word-break: break-all; }
</style>
