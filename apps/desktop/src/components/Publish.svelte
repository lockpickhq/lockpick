<script lang="ts">
  // N5, "Can I publish?": the engine's short check before a deploy
  // (lockpick_engine::publish), with what is missing. A view of the report with no
  // rule of its own; each failing item opens its first problem. It never says the
  // app is safe: it says what was checked and what was not.
  import { pick } from "../lib/i18n";
  import { app, t, showFinding } from "../lib/state.svelte";
  import type { Report } from "../lib/types";
  import { Icon } from "./icons";

  let { report }: { report: Report } = $props();
  const check = $derived(report.publish ?? null);
  const applicable = $derived(check?.items.filter((i) => i.status !== "not-applicable").length ?? 0);
  const failing = $derived(check?.items.filter((i) => i.status === "fail").length ?? 0);
  const MARK = { pass: "check", fail: "close", "not-applicable": "info" } as const;
  const STATUS = { pass: "pub.pass", fail: "pub.fail", "not-applicable": "pub.na" } as const;
</script>

{#if check}
  <section class="pub" aria-labelledby="pub-h">
    <h2 id="pub-h">{t("pub.title")}</h2>
    <p class="answer" class:yes={check.ready}>
      {#if check.ready}{t("pub.yes", { n: applicable })}
      {:else if failing}{t("pub.no", { n: failing, total: applicable })}
      {:else}{t("pub.unknown")}{/if}
    </p>
    <details>
      <summary>{t("pub.show", { n: check.items.length })}</summary>
    <ul>
      {#each check.items as i (i.id)}
        {@const f = report.findings.find((x) => x.fingerprint === i.findings?.[0])}
        <li class={i.status}>
          <span class="mark"><Icon name={MARK[i.status]} /></span>
          <div class="what">
            <b>{pick(app.lang, i.title)}</b><span class="sr">, {t(STATUS[i.status])}</span>
            {#if i.missing}<small>{pick(app.lang, i.missing)}</small>{:else if i.status === "not-applicable"}<small>{t("pub.na")}</small>{/if}
          </div>
          {#if f}<button class="btn ghost sm" onclick={() => showFinding(f.rule_id, f.fingerprint)} aria-label="{t('pub.see')}: {pick(app.lang, i.title)}">{t("pub.see")}</button>{/if}
        </li>
      {/each}
    </ul>
    </details>
    {#each check.notes ?? [] as n, k (k)}<p class="note warn">{pick(app.lang, n)}</p>{/each}
    <p class="note">{t("pub.limits")}</p>
  </section>
{/if}

<style>
  .pub { min-width: 0; }
  h2 { font: var(--weight-strong) var(--text-lg) / 1.3 var(--font-sans); }
  .answer { margin-top: var(--space-1); color: var(--sev-high); font-weight: var(--weight-medium); }
  .answer.yes { color: var(--fg); }
  details { margin-top: var(--space-2); }
  summary { cursor: pointer; font-size: var(--text-sm); color: var(--link); }
  ul { list-style: none; margin: var(--space-3) 0 0; padding: 0; }
  li { position: relative; display: grid; grid-template-columns: 16px minmax(0, 1fr) auto; align-items: center; gap: var(--space-3); padding: var(--space-2) 0; border-top: 1px solid var(--line); }
  .mark { display: grid; place-items: center; color: var(--fg-3); }
  .pass .mark { color: var(--ok); }
  .fail .mark { color: var(--sev-critical); }
  .what { min-width: 0; }
  .what b { font-weight: var(--weight-medium); font-size: var(--text-base); }
  .not-applicable .what b { color: var(--fg-3); font-weight: normal; }
  .what small { display: block; margin-top: 2px; font-size: var(--text-sm); color: var(--fg-3); }
  .note { margin-top: var(--space-2); font-size: var(--text-xs); line-height: 1.5; color: var(--fg-3); }
  .warn { color: var(--sev-medium); }
</style>
