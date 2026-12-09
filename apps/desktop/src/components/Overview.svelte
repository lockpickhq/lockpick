<script lang="ts">
  // The project overview (DK1): the grade and where it is going, the score of each
  // area with where "Fix all" would take it, and the 3 things to do now. Every
  // prediction is the engine's formula on the findings that would be left
  // (lib/overview.ts), never a guess.
  import { api } from "../lib/api";
  import { fmtAgo, fmtMs, pick } from "../lib/i18n";
  import { catLabel, stackLabel } from "../lib/labels";
  import { afterFixAll, afterTodos, byScore, fixableCount, sparkPath, todos, trend } from "../lib/overview";
  import { scorecardOf } from "../lib/score";
  import { app, t, go, rescan, scanning, showFinding } from "../lib/state.svelte";
  import { clock } from "../lib/clock";
  import { stacksOf } from "../lib/groups";
  import type { Report, ScanSummary } from "../lib/types";
  import { keyLabel } from "../lib/commands";
  import { Icon } from "./icons";
  import GradeTile from "./v2/GradeTile.svelte";
  import Sev from "./v2/Sev.svelte";
  import { breakAt, pathsOf, rolesOf } from "../lib/paths";

  let { report }: { report: Report } = $props();

  const card = $derived(scorecardOf(report));
  const list = $derived(todos(report));
  const next = $derived(afterTodos(report, list));
  const after = $derived(afterFixAll(report));
  const fixable = $derived(fixableCount(report));
  const cats = $derived(byScore(card.categories));
  const stacks = $derived([...new Set(report.findings.flatMap((f) => stacksOf(f)))].map(stackLabel));
  const worst = $derived(list[0] ?? null);
  const paths = $derived(pathsOf(report));
  const route = $derived(paths[0] ?? null);

  let history = $state<ScanSummary[]>([]);
  $effect(() => {
    const pid = report.project_id;
    void report.scan_id;
    api.history(pid).then(
      (h) => {
        if (app.report?.project_id === pid) history = h;
      },
      () => (history = []),
    );
  });
  const tr = $derived(trend(history, clock.now()));
  const spark = $derived(tr ? sparkPath(tr.points, 120, 36) : "");
  const sparkEnd = $derived.by(() => {
    if (!tr) return null;
    const v = tr.points[tr.points.length - 1];
    return { x: 116, y: 2 + 32 * (1 - v / 100) - 2 };
  });

  const handoffKey = { auto: "ov.auto", rotate: "ov.rotate", manual: "ov.manual" } as const;
</script>

<div class="scroll">
  <div class="page2 overview">
    <header class="page2-head">
      <div class="head-l">
        <p class="label">{t("ov.eyebrow")}</p>
        <h1 class="title name">{report.project_name}</h1>
        <p class="meta">
          {#if stacks.length}<span>{stacks.join(" · ")}</span>{/if}
          <span class="sepdot">{t("ov.scanned", { ago: fmtAgo(app.lang, report.scanned_at), took: fmtMs(app.lang, report.duration_ms) })}</span>
        </p>
      </div>
      <div class="actions">
        <button class="btn ghost" disabled={scanning()} onclick={() => rescan()}>
          <Icon name="rescan" />{t("cmd.rescan")}<span class="k">{keyLabel("Mod")} R</span>
        </button>
        <button class="btn" onclick={() => go("report")}>
          <Icon name="report" />{t("ov.seeAll", { n: report.findings.length })}
        </button>
      </div>
    </header>

    <div class="cols top">
      <section class="score panel2" aria-labelledby="ov-score-h">
        <h2 class="sr" id="ov-score-h">{t("ov.score")}</h2>
        <GradeTile grade={card.grade} size="lg" label={t("report.gradeLabel", { grade: card.grade ?? "—", score: card.overall ?? 0 })} />
        <div>
          <div class="big"><span class="display">{card.overall ?? "—"}</span><span class="dim mono">/100</span></div>
          {#if tr}
            <p class="mono trend">
              {#if tr.delta > 0}<span class="delta-up">▲ {tr.delta}</span>{:else if tr.delta < 0}<span class="delta-down">▼ {-tr.delta}</span>{:else}<span class="dim">= 0</span>{/if}
              <span class="dim">{t("ov.in30")}</span>
            </p>
            <svg class="spark" viewBox="0 0 120 36" preserveAspectRatio="none" aria-hidden="true">
              <path d={spark} />
              {#if sparkEnd}<rect x={sparkEnd.x} y={sparkEnd.y} width="4" height="4" />{/if}
            </svg>
          {:else}
            <p class="mono trend dim">{t("ov.firstScan")}</p>
          {/if}
        </div>
        {#if worst}
          <p class="why">
            {t("ov.worst")} <b>{pick(app.lang, worst.group.title)}</b>.
            {t("ov.fixingTakes", { n: list.length })} <b>{next.grade} {next.score}</b>.
          </p>
        {:else}
          <p class="why">{t("ov.clean")}</p>
        {/if}
      </section>

      <section class="cats panel2" aria-labelledby="ov-cats-h">
        <div class="section-head"><h2 class="label" id="ov-cats-h">{t("ov.byArea")}</h2><span class="label">0–100</span></div>
        <ul>
          {#each cats as c (c.id)}
            {@const a = after.get(c.id) ?? c.score}
            <li class="cat" class:worst={c.worst === "critical"}>
              <span class="name">{catLabel(app.lang, c.id)}</span>
              <span class="bar" aria-hidden="true"><i style:width="{c.score}%"></i>{#if fixable}<i class="after" style:width="{a}%"></i>{/if}</span>
              <span class="n">{c.score}</span>
              {#if c.worst}<Sev sev={c.worst} />{:else}<span class="ok">{t("ov.ok")}</span>{/if}
              <span class="sr">{a > c.score ? t("ov.afterSr", { n: a }) : ""}</span>
            </li>
          {/each}
        </ul>
        {#if fixable}<p class="legend"><i aria-hidden="true"></i>{t("ov.afterFixAll")}</p>{/if}
      </section>
    </div>

    <div class="cols top">
      <section class="now" class:split={!!route} aria-labelledby="ov-now-h">
        <div class="section-head">
          <h2 class="label strong" id="ov-now-h">{t("ov.now", { n: list.length })}</h2>
          <button class="label linkish" onclick={() => go("report")}>{t("ov.seeAllLink", { n: report.findings.length })}</button>
        </div>
        {#if list.length}
          <ol class="todo">
            {#each list as item, i (item.group.rule_id)}
              <li>
                <span class="ix" aria-hidden="true">{String(i + 1).padStart(2, "0")}</span>
                <div class="what">
                  <Sev sev={item.group.severity} />
                  <b>{pick(app.lang, item.group.title)}</b>
                  <span class="path" title="{item.first.file}:{item.first.line}">{item.first.file}:{item.first.line} · {item.group.rule_id}{#if item.group.findings.length > 1}{` · ${t("ov.places", { n: item.group.findings.length })}`}{/if}</span>
                </div>
                <div class="gain">
                  {catLabel(app.lang, item.category)} {item.before} → <span class="to">{item.after}</span>
                  <small class:handoff={item.handoff === "rotate"}>{t(handoffKey[item.handoff])}</small>
                </div>
                <button class="btn ghost" onclick={() => showFinding(item.group.rule_id, item.first.fingerprint)} aria-label="{t('ov.view')}: {pick(app.lang, item.group.title)}">{t("ov.view")}</button>
              </li>
            {/each}
          </ol>
          {#if fixable && !app.historic}
            <div class="cta"><button class="btn" onclick={() => go("fixall")}><Icon name="fix" />{t("fa.cta", { n: fixable })}</button></div>
          {/if}
        {:else}
          <div class="todo empty"><Icon name="verified" size={20} /><p>{t("ov.nothing")}</p></div>
        {/if}
      </section>
      {#if route}
        {@const cut = breakAt(route)}
        {@const roles = rolesOf(route.steps)}
        <section class="side-route" aria-labelledby="ov-route-h">
          <div class="section-head">
            <h2 class="label strong" id="ov-route-h">{t("ap.eyebrow")}</h2>
            <span class="label">1 / {paths.length}</span>
          </div>
          <div class="panel2 rpanel">
            <ol class="hops">
              {#each route.steps as s, i (i)}
                <li class="hop" class:fail={i === cut} class:impact={roles[i] === "damage"}>
                  <span class="pin" aria-hidden="true"></span>
                  <div><b>{s.text[app.lang]}</b><small>{i === cut ? t("ap.breakHere") : t(`ap.role.${roles[i]}`)}</small></div>
                </li>
              {/each}
            </ol>
            <div class="rfoot">
              <Sev sev={route.finding.severity} />
              <button class="full" onclick={() => { app.pathAt = 0; go("paths"); }}>{t("ap.full")}<Icon name="arrow" /></button>
            </div>
          </div>
        </section>
      {/if}
    </div>
  </div>
</div>

<style>
  .scroll { height: 100%; overflow: auto; }
  .name { margin-top: 6px; overflow-wrap: anywhere; }
  .meta { flex-wrap: nowrap; white-space: nowrap; }
  .meta .sepdot::before { content: "·"; margin-right: var(--space-4); color: var(--fg-3); }
  .meta > :first-child.sepdot::before { content: none; }
  .head-l { min-width: 0; }
  .top { margin-top: var(--space-5); }
  .strong { color: var(--fg); }

  .score { grid-column: span 5; display: grid; grid-template-columns: auto 1fr; gap: var(--space-4) var(--space-5); align-content: start; padding: var(--space-5); }
  .big { display: flex; align-items: baseline; gap: var(--space-2); }
  .trend { margin-top: 6px; }
  .why { grid-column: 1 / -1; color: var(--fg-2); max-width: 46ch; }
  .why b { color: var(--fg); font-weight: var(--weight-medium); }
  .spark { display: block; width: 100%; height: 36px; margin-top: var(--space-2); }
  .spark path { fill: none; stroke: var(--fg-2); stroke-width: 1.5; vector-effect: non-scaling-stroke; }
  .spark rect { fill: var(--key); }

  .cats { grid-column: span 7; padding: var(--space-4) var(--space-5); }
  .cat { display: grid; grid-template-columns: 112px 1fr 28px 92px; align-items: center; gap: var(--space-3); height: 24px; }
  .cat .name { color: var(--fg-2); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .cat .n { text-align: right; font-family: var(--font-mono); }
  .cat.worst .name { color: var(--fg); }
  .bar { position: relative; height: 6px; background: var(--bg-3); }
  .bar > i { position: absolute; inset: 0 auto 0 0; background: var(--fg-2); }
  .cat.worst .bar > i:not(.after) { background: var(--sev-critical); }
  .bar > i.after { background: transparent; top: -3px; bottom: -3px; border-right: 2px solid var(--key); }
  .ok { font: var(--weight-medium) var(--type-label) / 1 var(--font-mono); letter-spacing: var(--tracking-label); text-transform: uppercase; color: var(--ok); }
  .legend { display: flex; align-items: center; gap: 6px; margin-top: var(--space-2); font: var(--type-label) / 1 var(--font-mono); color: var(--fg-3); }
  .legend i { display: inline-block; width: 2px; height: 10px; background: var(--key); }

  .now { grid-column: 1 / -1; }
  .cta { display: flex; align-items: center; gap: var(--space-3); margin-top: var(--space-4); }
  .now.split { grid-column: span 8; }
  .side-route { grid-column: span 4; min-width: 0; }
  .hops { list-style: none; margin: 0; padding: 0; }
  .rpanel { padding: var(--space-4); }
  .hop { position: relative; display: grid; grid-template-columns: 20px 1fr; gap: var(--space-3); padding-bottom: var(--space-4); }
  .hop:last-of-type { padding-bottom: 0; }
  .hop .pin { width: 10px; height: 10px; margin: 4px 5px 0; background: var(--bg-1); border: 1.5px solid var(--fg-3); }
  .hop::after { content: ""; position: absolute; left: 9.25px; top: 18px; bottom: 0; width: 1.5px; background: var(--line-2); }
  .hop:last-of-type::after { display: none; }
  .hop.fail .pin { border-color: var(--sev-critical); background: var(--sev-critical); }
  .hop.impact .pin { border-color: var(--sev-critical); }
  .hop b { font-weight: var(--weight-medium); overflow-wrap: anywhere; display: -webkit-box; -webkit-line-clamp: 3; line-clamp: 3; -webkit-box-orient: vertical; overflow: hidden; }
  .hop small { display: block; font: var(--type-label) / 1.5 var(--font-mono); color: var(--fg-3); }
  .hop.fail b, .hop.fail small { color: var(--sev-critical); }
  .rfoot { display: flex; justify-content: space-between; align-items: center; margin-top: var(--space-4); padding-top: var(--space-3); border-top: 1px solid var(--line); }
  .full { color: var(--key); display: inline-flex; align-items: center; gap: 6px; font-family: var(--font-mono); }
  .full:hover { text-decoration: underline; }
  @media (max-width: 1100px) {
    .now.split, .side-route { grid-column: 1 / -1; }
  }
  .todo { border: 1px solid var(--line); background: var(--bg-1); margin: 0; padding: 0; list-style: none; border-radius: var(--radius-card); overflow: hidden; }
  .todo li { display: grid; grid-template-columns: 32px minmax(0, 1fr) 176px auto; gap: var(--space-4); align-items: start; padding: var(--space-3) var(--space-4); border-top: 1px solid var(--line); }
  .todo li:first-child { border-top: 0; }
  .ix { font: var(--weight-medium) var(--type-title) / 1 var(--font-mono); color: var(--fg-3); letter-spacing: var(--tracking-title); }
  .what { min-width: 0; }
  .what b { display: block; font-weight: var(--weight-medium); margin: 6px 0 2px; }
  .what .path { display: block; font: var(--type-label) / 1.5 var(--font-mono); color: var(--fg-2); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .gain { font: var(--type-body) / 1.4 var(--font-mono); color: var(--fg-2); padding-top: 2px; }
  .gain .to { color: var(--key); }
  .gain small { display: block; font-size: var(--type-label); color: var(--fg-3); margin-top: 2px; }
  .gain small.handoff { color: var(--sev-high); }
  .todo.empty { display: flex; align-items: center; gap: var(--space-3); padding: var(--space-5); color: var(--ok); }
  .todo.empty p { color: var(--fg-2); }

  @media (max-width: 1100px) {
    .score, .cats { grid-column: 1 / -1; }
  }
</style>
