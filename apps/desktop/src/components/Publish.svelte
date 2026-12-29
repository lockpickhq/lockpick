<script lang="ts">
  // N5, "Can I publish?": the engine's short check before a deploy
  // (lockpick_engine::publish), yes or no with what is missing. A view of the report
  // with no rule of its own; each failing item opens its first problem.
  import { pick } from "../lib/i18n";
  import { app, t, showFinding } from "../lib/state.svelte";
  import type { Report } from "../lib/types";
  import { Icon } from "./icons";

  let { report }: { report: Report } = $props();
  const check = $derived(report.publish ?? null);
  const MARK = { pass: "check", fail: "close", "not-applicable": "info" } as const;
  const STATUS = { pass: "pub.pass", fail: "pub.fail", "not-applicable": "pub.na" } as const;
</script>

{#if check}
  <section class="pub" aria-labelledby="pub-h">
    <h2 id="pub-h">{t("pub.title")}</h2>
    <p class="answer" class:yes={check.ready}><Icon name={check.ready ? "verified" : "warning"} />{check.ready ? t("pub.yes") : t("pub.no")}</p>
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
    {#each check.notes ?? [] as n, k (k)}<p class="note">{pick(app.lang, n)}</p>{/each}
  </section>
{/if}

<style>
  .pub { margin-top: var(--space-4); padding: var(--space-5); background: var(--bg-1); border: 1px solid var(--line); border-radius: var(--radius-card); }
  h2 { font: var(--weight-medium) var(--text-md) / 1.3 var(--font-sans); color: var(--fg-2); }
  .answer { display: flex; align-items: center; gap: 8px; margin-top: var(--space-3); font: var(--weight-strong) 17px / 1.3 var(--font-sans); color: var(--sev-high); }
  .answer.yes { color: var(--ok); }
  ul { list-style: none; margin: var(--space-3) 0 0; padding: 0; }
  li { display: grid; grid-template-columns: 20px minmax(0, 1fr) auto; align-items: center; gap: var(--space-3); padding: var(--space-2) 0; }
  .mark { display: grid; place-items: center; color: var(--fg-3); }
  .pass .mark { color: var(--ok); }
  .fail .mark { color: var(--sev-critical); }
  .what b { font-weight: var(--weight-medium); }
  .not-applicable .what b { color: var(--fg-3); font-weight: normal; }
  .what small { display: block; margin-top: 2px; font-size: var(--text-sm); color: var(--fg-3); }
  .note { margin-top: var(--space-2); font-size: var(--text-xs); color: var(--fg-3); }
</style>
