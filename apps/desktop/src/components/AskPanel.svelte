<script lang="ts">
  // "Ask Lockpick" in the window (0.3.1): the site's local chat (chat-core.ts, the
  // same file the /chat page runs) over the rules built into this copy, sent by
  // Rust (`chat_rules`). Pure code in the page: no request, nothing leaves the
  // computer. Chips ask about the open project's worst findings.
  import { answer, type Answer, type Rule } from "../../../../packages/chat-core/chat-core";
  import { api } from "../lib/api";
  import { rulesCache } from "../lib/ask";
  import { sevLabel, type Lang } from "../lib/i18n";
  import { catLabel } from "../lib/labels";
  import { categoryOf } from "../lib/score";
  import { app, t, showFinding } from "../lib/state.svelte";
  import type { Sev } from "../lib/types";
  import { Icon } from "./icons";

  type Msg = { id: number; who: "you" | "bot"; text?: string; a?: Answer };

  let rules = $state<Rule[]>([]);
  let input = $state("");
  let msgs = $state<Msg[]>([]);
  let seq = 0;
  let log = $state<HTMLElement | null>(null);
  let field = $state<HTMLTextAreaElement | null>(null);

  const RANK: Record<string, number> = { critical: 0, high: 1, medium: 2, low: 3, info: 4 };

  // The rules in the page's language, loaded once per language. A failed load
  // (Rust refused or is gone) says so and can be tried again.
  const load = rulesCache((lang) => api.chatRules(lang as Lang));
  let failed = $state(false);
  let attempt = $state(0);
  $effect(() => {
    const lang = app.lang;
    void attempt;
    failed = false;
    load(lang)
      .then((raw) => {
        if (app.lang !== lang) return;
        rules = raw.map((r) => ({
          ...r,
          sevLabel: sevLabel(lang, r.sev as Sev),
          cat: catLabel(lang, categoryOf(r.cat, r.id)),
          url: "",
        }));
      })
      .catch(() => {
        if (app.lang === lang) failed = true;
      });
  });
  $effect(() => {
    if (app.ask) queueMicrotask(() => field?.focus());
  });

  /** The open project's rules, worst first: what the chips ask about. */
  const chips = $derived.by(() => {
    const f = app.report?.status === "empty" ? [] : (app.report?.findings ?? []);
    const seen = new Set<string>();
    return [...f]
      .sort((a, b) => RANK[a.severity] - RANK[b.severity])
      .filter((x) => !seen.has(x.rule_id) && seen.add(x.rule_id))
      .slice(0, 4)
      .map((x) => x.rule_id);
  });
  const inReport = (id: string) => app.report?.findings.find((f) => f.rule_id === id) ?? null;
  const byId = (id: string) => rules.find((r) => r.id === id) ?? null;

  function ask(text: string) {
    const q = text.trim();
    if (!q || !rules.length) return;
    msgs.push({ id: ++seq, who: "you", text: q.length > 240 ? `${q.slice(0, 240)}…` : q });
    msgs.push({ id: ++seq, who: "bot", a: answer(rules, q) });
    input = "";
    queueMicrotask(() => log?.scrollTo({ top: log.scrollHeight }));
  }
  function onKey(e: KeyboardEvent) {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      ask(input);
    } else if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      app.ask = false;
    }
  }
  function see(id: string) {
    const f = inReport(id);
    if (f) showFinding(f.rule_id, f.fingerprint);
  }
  const errText = (a: Extract<Answer, { kind: "error" }>) =>
    a.message === "badJson" ? `${t("ask.badJson")}${a.detail ? `: ${a.detail}` : "."}` : t(`ask.${a.message}`);
</script>

{#snippet rule(id: string, full: boolean)}
  {@const r = byId(id)}
  {#if r}
    <article class="card">
      <p class="meta"><span class="sev sev-{r.sev}"><span class="dot" aria-hidden="true"></span>{r.sevLabel}</span><span class="mono">{r.id}</span><span>{r.cat}</span></p>
      <h3>{r.title}</h3>
      {#if full}
        <h4>{t("ask.meaning")}</h4>
        <p>{r.plain}</p>
        <h4>{t("ask.attack")}</h4>
        <p>{r.attack}</p>
        <h4>{t("ask.fix")}</h4>
        <p>{r.fix}</p>
        {#if r.autofix}<p class="note"><Icon name="fix" />{t("ask.autofix")}</p>{/if}
      {/if}
      {#if inReport(r.id)}
        <button class="btn ghost sm" onclick={() => see(r.id)}><Icon name="report" />{t("ask.see")}</button>
      {/if}
    </article>
  {:else}
    <p class="err">{t("ask.unknown", { id })}</p>
  {/if}
{/snippet}

<aside class="ask fade-in" aria-labelledby="ask-h">
  <header>
    <div>
      <h2 id="ask-h">{t("ask.title")}</h2>
      <p class="local"><Icon name="lock" />{t("ask.local")}</p>
    </div>
    <button class="x" onclick={() => (app.ask = false)} title={t("ask.close")}><Icon name="close" /><span class="sr">{t("ask.close")}</span></button>
  </header>

  <div class="log" bind:this={log} role="log" aria-live="polite">
    {#if !msgs.length}
      <p class="hello">{t("ask.hello")}</p>
    {/if}
    {#if failed}
      <p class="err" role="alert">{t("ask.loadFailed")} <button class="btn ghost sm" onclick={() => attempt++}>{t("ask.retry")}</button></p>
    {/if}
    {#each msgs as m (m.id)}
      {#if m.who === "you"}
        <p class="msg you"><span class="sr">{t("ask.you")}: </span>{m.text}</p>
      {:else if m.a}
        <div class="msg bot">
          <span class="sr">{t("ask.bot")}: </span>
          {#if m.a.kind === "error"}
            <p class="err">{errText(m.a)}</p>
          {:else if m.a.kind === "rules"}
            {#each m.a.ids as id (id)}{@render rule(id, true)}{/each}
          {:else if m.a.kind === "search"}
            {@render rule(m.a.ids[0], true)}
            {#if m.a.ids.length > 1}
              <p class="rel">{t("ask.related")}</p>
              {#each m.a.ids.slice(1) as id (id)}<button class="chip" onclick={() => ask(id)}>{id} · {byId(id)?.title}</button>{/each}
            {/if}
          {:else}
            {@const rep = m.a.report}
            <p class="rep"><b>{t("ask.report")}</b>{#if rep.grade} · {t("ask.grade", { g: rep.grade, n: rep.overall ?? 0 })}{/if} · {t("ask.findings", { n: rep.total })}</p>
            {#if !rep.groups.length}<p>{t("ask.clean")}</p>{/if}
            {#each rep.groups.slice(0, 6) as g (g.rule)}
              <button class="chip" onclick={() => ask(g.rule)}><span class="dot sev-{g.sev}" aria-hidden="true"></span>{g.rule} · {byId(g.rule)?.title ?? g.title ?? ""} ({g.hits.length})</button>
            {/each}
          {/if}
        </div>
      {/if}
    {/each}
  </div>

  <footer>
    {#if chips.length}
      <p class="label">{t("ask.chips")}</p>
      <div class="chips">{#each chips as id (id)}<button class="chip" disabled={!rules.length} onclick={() => ask(id)}>{id}</button>{/each}</div>
    {:else}
      <p class="label">{t("ask.examples")}</p>
      <div class="chips">
        <button class="chip" disabled={!rules.length} onclick={() => ask("LP-SUPA-001")}>LP-SUPA-001</button>
        <button class="chip" disabled={!rules.length} onclick={() => ask(t("ask.exWords"))}>{t("ask.exWords")}</button>
        <button class="chip" disabled={!rules.length} onclick={() => ask(t("ask.exAi"))}>{t("ask.exAi")}</button>
      </div>
    {/if}
    <form class="in" onsubmit={(e) => (e.preventDefault(), ask(input))}>
      <label class="sr" for="ask-in">{t("ask.label")}</label>
      <textarea id="ask-in" bind:this={field} bind:value={input} rows="2" placeholder={t("ask.placeholder")} onkeydown={onKey} spellcheck="false"></textarea>
      <button class="btn" type="submit" disabled={!input.trim() || !rules.length}>{t("ask.send")}</button>
    </form>
  </footer>
</aside>

<style>
  /* 0.3.2: the 0.3.0 look. A panel docked on the right of the window, square,
     the same surfaces and lines as the palette; mono for headings and data. */
  .ask {
    position: absolute; top: 0; right: 0; bottom: 0; z-index: var(--z-overlay);
    width: min(440px, 100%); display: flex; flex-direction: column;
    background: var(--bg-1); border-left: 1px solid var(--line-2); box-shadow: var(--shadow);
    user-select: text; -webkit-user-select: text;
  }
  header { display: flex; align-items: flex-start; justify-content: space-between; gap: var(--space-3); padding: var(--space-4) var(--space-4) var(--space-3); border-bottom: 1px solid var(--line); }
  h2 { font: var(--weight-medium) var(--text-xl) / 1.3 var(--font-mono); letter-spacing: var(--tracking-title); }
  .local { display: flex; gap: 6px; align-items: flex-start; margin-top: var(--space-1); font: var(--type-label) / 1.45 var(--font-mono); color: var(--fg-3); }
  .local :global(.icon) { width: 12px; height: 12px; flex: none; margin-top: 2px; color: var(--ok); }
  .x { display: grid; place-items: center; width: var(--control-sm); height: var(--control-sm); color: var(--fg-2); flex: none; transition: background-color var(--duration-fast) var(--ease), color var(--duration-fast) var(--ease); }
  .x:hover { background: var(--bg-3); color: var(--fg); }
  .x:active { background: var(--line); }
  .log { flex: 1; min-height: 0; overflow: auto; padding: var(--space-4); display: flex; flex-direction: column; gap: var(--space-3); }
  .hello { color: var(--fg-2); font-size: var(--text-base); line-height: 1.55; }
  .msg { max-width: 100%; font-size: var(--text-base); line-height: 1.55; }
  .you { align-self: flex-end; max-width: 85%; padding: var(--space-2) var(--space-3); background: var(--bg-3); border: 1px solid var(--line-2); border-right: 2px solid var(--key); color: var(--fg); overflow-wrap: anywhere; white-space: pre-wrap; }
  .bot { display: grid; gap: var(--space-2); }
  .card { display: grid; gap: 6px; padding: var(--space-3) var(--space-4); background: var(--bg); border: 1px solid var(--line); }
  .card .meta { display: flex; flex-wrap: wrap; gap: var(--space-2); align-items: center; font: var(--type-label) / 1 var(--font-mono); color: var(--fg-3); }
  .card .sev { display: inline-flex; align-items: center; gap: 6px; font-weight: var(--weight-medium); text-transform: uppercase; letter-spacing: 0.04em; color: var(--c); }
  h3 { font: var(--weight-medium) var(--text-lg) / 1.35 var(--font-mono); letter-spacing: -0.01em; }
  h4 { margin: 6px 0 0; font: var(--weight-medium) var(--type-label) / 1.2 var(--font-mono); color: var(--fg-3); text-transform: uppercase; letter-spacing: var(--tracking-label); }
  .card p { color: var(--fg-2); }
  .card .btn { justify-self: start; margin-top: var(--space-1); }
  .note { display: flex; gap: 6px; align-items: flex-start; color: var(--ok) !important; }
  .note :global(.icon) { width: 14px; height: 14px; flex: none; margin-top: 3px; }
  .err { color: var(--sev-high); display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-2); }
  .rel { color: var(--fg-3); font-size: var(--type-label); margin-top: var(--space-1); }
  .rep b { color: var(--fg); }
  footer { padding: var(--space-3) var(--space-4) var(--space-4); border-top: 1px solid var(--line); display: grid; gap: var(--space-2); }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; }
  .chip {
    display: inline-flex; align-items: center; gap: 6px; max-width: 100%; min-height: 24px; padding: 4px 8px; text-align: left;
    border: 1px solid var(--line-2); background: var(--bg); color: var(--fg-2);
    font: var(--type-label) / 1.3 var(--font-mono); overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
    transition: border-color var(--duration-fast) var(--ease), color var(--duration-fast) var(--ease), background-color var(--duration-fast) var(--ease);
  }
  .chip:hover:not(:disabled) { border-color: var(--key); color: var(--fg); }
  .chip:active:not(:disabled) { background: var(--bg-3); }
  .chip:disabled { opacity: 0.45; }
  .in { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: var(--space-2); align-items: end; }
  textarea {
    resize: none; min-height: 44px; max-height: 160px; padding: 10px 12px; font: var(--text-base) / 1.45 var(--font-mono); color: var(--fg);
    background: var(--bg); border: 1px solid var(--line-2); border-radius: 0;
  }
  textarea:hover { border-color: var(--fg-3); }
  textarea:focus-visible { outline: 2px solid var(--key); outline-offset: -1px; }
  textarea::placeholder { color: var(--fg-3); }
</style>
