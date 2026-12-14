<script lang="ts">
  // The project overview (DK1, 0.5 layout): the grade on a ring with one sentence on
  // what is wrong and where fixing takes it, the score of each area with where the
  // automatic fixes take it, the 3 things to start with and the worst attack path.
  // One main action: fix what can be fixed. Every prediction is the engine's formula
  // on the findings that would be left (lib/overview.ts), never a guess.
  import { api } from "../lib/api";
  import { fmtAgo, fmtMs, pick, sevLabel } from "../lib/i18n";
  import { catLabel, stackLabel } from "../lib/labels";
  import { afterFixAll, afterTodos, byScore, fixableCount, todos, trend } from "../lib/overview";
  import { scorecardOf } from "../lib/score";
  import { app, t, go, rescan, scanning, showFinding } from "../lib/state.svelte";
  import { clock } from "../lib/clock";
  import { stacksOf } from "../lib/groups";
  import type { Report, ScanSummary } from "../lib/types";
  import { keyLabel } from "../lib/commands";
  import { Icon } from "./icons";
  import Publish from "./Publish.svelte";
  import Sev from "./v2/Sev.svelte";
  import WatchToggle from "./WatchToggle.svelte";
  import { breakAt, pathsOf, rolesOf } from "../lib/paths";

  let { report }: { report: Report } = $props();

  const card = $derived(scorecardOf(report));
  const list = $derived(todos(report));
  const next = $derived(afterTodos(report, list));
  const after = $derived(afterFixAll(report));
  const fixable = $derived(fixableCount(report));
  const cats = $derived(byScore(card.categories));
  const critical = $derived(cats.filter((c) => c.worst === "critical").length);
  const stacks = $derived([...new Set(report.findings.flatMap((f) => stacksOf(f)))].map(stackLabel));
  const worst = $derived(list[0] ?? null);
  const paths = $derived(pathsOf(report));
  const route = $derived(paths[0] ?? null);
  const score = $derived(card.overall ?? 0);
  const band = $derived(!card.grade ? "none" : card.grade.startsWith("A") || card.grade === "B" ? "ok" : card.grade === "C" ? "c" : card.grade === "D" ? "d" : "f");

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
  const trendText = $derived(
    !tr ? t("ov.firstScan") : tr.delta > 0 ? t("ov.trendUp", { n: tr.delta }) : tr.delta < 0 ? t("ov.trendDown", { n: -tr.delta }) : t("ov.trendSame"),
  );

  // The ring: r = 58 on a 132 px box.
  const C = 2 * Math.PI * 58;
  const handoffKey = { auto: "ov.auto", rotate: "ov.rotate", manual: "ov.manual" } as const;
</script>

<div class="scroll">
  <div class="page2 overview">
    <header class="page2-head">
      <div class="head-l">
        <h1 class="title name">{report.project_name}</h1>
        <p class="meta">
          {#if stacks.length}<span class="stacks">{stacks.join(" · ")}</span>{/if}
          <span class="sepdot">{t("ov.scanned", { ago: fmtAgo(app.lang, report.scanned_at), took: fmtMs(app.lang, report.duration_ms) })}</span>
        </p>
      </div>
      <div class="actions">
        <button class="btn ghost" disabled={scanning()} onclick={() => rescan()} title="{t('cmd.rescan')} ({keyLabel('Mod')} R)">
          <Icon name="rescan" />{t("cmd.rescan")}
        </button>
        {#if fixable && !app.historic}
          <button class="btn" onclick={() => go("fixall")}><Icon name="fix" />{t("fa.cta", { n: fixable })}</button>
        {:else}
          <button class="btn" onclick={() => go("report")}><Icon name="report" />{t("ov.seeAll", { n: report.findings.length })}</button>
        {/if}
      </div>
    </header>

    <div class="grid top">
      <section class="score card" aria-labelledby="ov-score-h">
        <h2 class="sr" id="ov-score-h">{t("ov.score")}</h2>
        <div class="ring band-{band}" role="img" aria-label={t("report.gradeLabel", { grade: card.grade ?? "—", score })}>
          <svg viewBox="0 0 132 132" aria-hidden="true">
            <circle class="track" cx="66" cy="66" r="58" />
            <circle class="val" cx="66" cy="66" r="58" stroke-dasharray="{(score / 100) * C} {C}" />
          </svg>
          <div class="v" aria-hidden="true"><b>{card.overall ?? "—"}</b><small>{t("ov.gradeOf", { grade: card.grade ?? "—" })}</small></div>
        </div>
        <div class="say">
          {#if worst}
            {#if critical}<Sev sev="critical" text={t("ov.critAreas", { n: critical })} />{:else}<Sev sev={worst.group.severity} />{/if}
            <p class="lead-k">{t("ov.worstLead")}</p>
            <h3 class="headline">{pick(app.lang, worst.group.title)}</h3>
            <p class="why">{t("ov.takesTo", { n: list.length, score: next.score, grade: next.grade })} <span class="trendtxt" class:wait={!tr}>{trendText}</span></p>
            <div class="proj-bar" aria-hidden="true"><i class="to" style:width="{next.score}%"></i><i class="now band-{band}" style:width="{score}%"></i></div>
            <div class="proj-lab" aria-hidden="true"><span>{t("ov.barNow", { n: score })}</span><span class="gain">{t("ov.barAfter", { n: next.score })}</span><span>100</span></div>
          {:else}
            <h3 class="headline">{t("ov.clean")}</h3>
            <p class="why"><span class="trendtxt" class:wait={!tr}>{trendText}</span></p>
          {/if}
        </div>
      </section>

      <section class="cats card" aria-labelledby="ov-cats-h">
        <div class="ch"><h2 id="ov-cats-h">{t("ov.byArea")}</h2><span>{t("ov.scale")}</span></div>
        <ul>
          {#each cats as c (c.id)}
            {@const a = after.get(c.id) ?? c.score}
            <li class="cat sev-{c.worst ?? 'none'}">
              <span class="name">{catLabel(app.lang, c.id)}</span>
              <span class="bar" aria-hidden="true"><i style:width="{c.score}%"></i>{#if fixable && a > c.score}<em style:left="calc({a}% - 1px)"></em>{/if}</span>
              <span class="n">{c.score}</span>
              <span class="sr">{c.worst ? `, ${sevLabel(app.lang, c.worst)}` : ""}{a > c.score ? `, ${t("ov.afterSr", { n: a })}` : ""}</span>
            </li>
          {/each}
        </ul>
        {#if fixable}<p class="legend"><i aria-hidden="true"></i>{t("ov.afterMark")}</p>{/if}
      </section>
    </div>

    <div class="grid row2" class:solo={!route}>
      <section class="todo card" aria-labelledby="ov-now-h">
        <div class="ch">
          <h2 id="ov-now-h">{t("ov.start")}</h2>
          <button class="linkish" onclick={() => go("report")}>{t("ov.seeAllLink", { n: report.findings.length })} →</button>
        </div>
        {#if list.length}
          <ol>
            {#each list as item (item.group.rule_id)}
              <li class="it">
                <div class="what">
                  <div class="t"><Sev sev={item.group.severity} /><b>{pick(app.lang, item.group.title)}</b></div>
                  <span class="f mono" title="{item.first.file}:{item.first.line}">{item.first.file}:{item.first.line}{#if item.group.findings.length > 1}<span class="places">{` · ${t("ov.places", { n: item.group.findings.length })}`}</span>{/if}</span>
                </div>
                <div class="gain" title={t(handoffKey[item.handoff])}>
                  {#if item.after > item.before}<b aria-hidden="true">+{item.after - item.before}</b><span class="sr">{t("ov.gainSr", { area: catLabel(app.lang, item.category), n: item.after - item.before })}</span>{/if}
                  <small aria-hidden={item.after > item.before ? "true" : undefined}>{catLabel(app.lang, item.category)}</small>
                </div>
                <button class="btn ghost sm" onclick={() => showFinding(item.group.rule_id, item.first.fingerprint)} aria-label="{t('ov.view')}: {pick(app.lang, item.group.title)}">{t("ov.view")}</button>
              </li>
            {/each}
          </ol>
        {:else}
          <div class="empty"><Icon name="verified" size={20} /><p>{t("ov.nothing")}</p></div>
        {/if}
      </section>
      {#if route}
        {@const cut = breakAt(route)}
        {@const roles = rolesOf(route.steps)}
        <section class="path card" aria-labelledby="ov-route-h">
          <div class="ch">
            <h2 id="ov-route-h">{t("ap.eyebrow")}</h2>
            <button class="linkish" onclick={() => { app.pathAt = 0; go("paths"); }}>{t("ov.pathOf", { n: paths.length })} →</button>
          </div>
          <ol class="hops">
            {#each route.steps as s, i (i)}
              <li class="hop" class:fail={i === cut}>
                <span class="pin" aria-hidden="true">{i + 1}</span>
                <div><b>{s.text[app.lang]}</b><small>{i === cut ? t("ov.cutHere") : t(`ap.role.${roles[i]}`)}</small></div>
              </li>
            {/each}
          </ol>
        </section>
      {/if}
    </div>

    <Publish {report} />

    <!-- Only a folder of this computer: a GitHub download lives in a temporary folder. -->
    {#if app.folder && !app.historic && !app.folder.remote && app.folder.project_id === report.project_id}
      <div class="watchcard"><WatchToggle folder={app.folder} card /></div>
    {/if}
  </div>
</div>

<style>
  .scroll { height: 100%; overflow: auto; }
  .name { overflow-wrap: anywhere; }
  .meta .sepdot::before { content: "·"; margin-right: var(--space-3); }
  .meta > :first-child.sepdot::before { content: none; }
  .stacks { color: var(--fg-2); }
  .head-l { min-width: 0; }
  .card { background: var(--bg-1); border: 1px solid var(--line); border-radius: var(--radius-card); min-width: 0; }
  .grid { display: grid; gap: var(--space-4); }
  .top { grid-template-columns: minmax(0, 1.25fr) minmax(0, 1fr); margin-top: var(--space-5); }
  .row2 { grid-template-columns: minmax(0, 1.6fr) minmax(0, 1fr); margin-top: var(--space-4); }
  .row2.solo { grid-template-columns: minmax(0, 1fr); }
  .ch { display: flex; align-items: baseline; gap: var(--space-3); margin-bottom: var(--space-3); }
  .ch h2 { font: var(--weight-medium) var(--text-md) / 1.3 var(--font-sans); color: var(--fg-2); }
  .ch > span, .ch .linkish { margin-left: auto; font-size: var(--text-sm); color: var(--fg-3); }
  .ch .linkish:hover { color: var(--fg); }

  /* The grade */
  .score { display: flex; gap: var(--space-6); align-items: center; padding: var(--space-5); }
  .ring { --g: var(--fg-3); position: relative; width: 132px; height: 132px; flex: none; }
  .ring svg { width: 132px; height: 132px; transform: rotate(-90deg); }
  .ring circle { fill: none; stroke-width: 8; }
  .ring .track { stroke: var(--bg-3); }
  .ring .val { stroke: var(--g); stroke-linecap: round; }
  .ring .v { position: absolute; inset: 0; display: grid; place-content: center; text-align: center; }
  .ring .v b { font: var(--weight-strong) 40px / 1 var(--font-sans); letter-spacing: -0.02em; font-variant-numeric: tabular-nums; }
  .ring .v small { color: var(--fg-3); font-size: var(--text-sm); margin-top: 4px; }
  .band-ok { --g: var(--ok); }
  .band-c { --g: var(--sev-medium); }
  .band-d { --g: var(--sev-high); }
  .band-f { --g: var(--sev-critical); }
  .say { min-width: 0; flex: 1; }
  .lead-k { margin-top: var(--space-3); font-size: var(--text-sm); color: var(--fg-3); }
  .headline { font: var(--weight-strong) 17px / 1.3 var(--font-sans); letter-spacing: -0.01em; margin: 2px 0 6px; overflow-wrap: anywhere; }
  .why { color: var(--fg-2); max-width: 46ch; text-wrap: pretty; }
  .proj-bar { position: relative; height: 6px; border-radius: 3px; background: var(--bg-3); margin-top: var(--space-4); max-width: 320px; }
  .proj-bar i { position: absolute; left: 0; top: 0; bottom: 0; border-radius: 3px; }
  .proj-bar .to { background: color-mix(in srgb, var(--ok) 40%, transparent); }
  .proj-bar .now { background: var(--fg-2); }
  .proj-lab { display: flex; justify-content: space-between; gap: var(--space-2); max-width: 320px; margin-top: 6px; font-size: var(--text-xs); color: var(--fg-3); }
  .proj-lab .gain { color: var(--ok); }

  /* By area */
  .cats { padding: var(--space-5); }
  .cat { display: grid; grid-template-columns: minmax(84px, 112px) 1fr 32px; align-items: center; gap: var(--space-3); height: 28px; }
  .cat .name { color: var(--fg); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .cat .n { text-align: right; font: var(--weight-medium) var(--text-md) / 1 var(--font-sans); font-variant-numeric: tabular-nums; color: var(--fg-2); }
  .bar { position: relative; height: 4px; border-radius: 2px; background: var(--bg-3); }
  .bar > i { position: absolute; inset: 0 auto 0 0; border-radius: 2px; background: var(--fg-3); }
  .bar > em { position: absolute; top: -3px; width: 2px; height: 10px; border-radius: 1px; background: var(--fg); opacity: 0.5; }
  /* The bars stay neutral: the number carries the severity color, so a report full of
     critical areas is not a wall of red. */
  .sev-critical .n { color: var(--sev-critical); }
  .sev-high .n { color: var(--sev-high); }
  .sev-medium .n { color: var(--sev-medium); }
  .sev-none .bar > i { background: var(--ok); }
  .legend { display: flex; align-items: center; gap: 8px; margin-top: var(--space-3); font-size: var(--text-xs); color: var(--fg-3); }
  .legend i { display: inline-block; width: 2px; height: 10px; background: var(--fg); opacity: 0.5; border-radius: 1px; }

  /* Start here */
  .todo { padding: var(--space-5) var(--space-2) var(--space-2); }
  .todo .ch { padding: 0 var(--space-4); }
  .todo ol { list-style: none; margin: 0; padding: 0; }
  .it { display: grid; grid-template-columns: minmax(0, 1fr) auto auto; align-items: center; gap: var(--space-4); padding: var(--space-3) var(--space-4); border-radius: 10px; }
  .it:hover { background: var(--bg-2); }
  .it .t { display: flex; align-items: center; gap: var(--space-2); min-width: 0; }
  .it .t b { font-weight: var(--weight-medium); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .it .f { display: block; margin-top: 4px; font-size: var(--text-sm); color: var(--fg-3); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .it .places { font-family: var(--font-sans); }
  .gain { text-align: right; min-width: 72px; }
  .gain b { display: block; font: var(--weight-medium) var(--text-md) / 1.2 var(--font-sans); font-variant-numeric: tabular-nums; color: var(--ok); }
  .gain small { display: block; font-size: var(--text-xs); color: var(--fg-3); }
  .empty { display: flex; align-items: center; gap: var(--space-3); padding: var(--space-3) var(--space-4) var(--space-4); color: var(--ok); }
  .empty p { color: var(--fg-2); }

  /* Attack path */
  .path { padding: var(--space-5); }
  .hops { list-style: none; margin: 0; padding: 0; }
  .hop { position: relative; display: grid; grid-template-columns: 20px 1fr; gap: 10px; padding-bottom: var(--space-4); }
  .hop:last-child { padding-bottom: 0; }
  .hop::before { content: ""; position: absolute; left: 9px; top: 22px; bottom: 2px; width: 2px; border-radius: 1px; background: var(--bg-3); }
  .hop:last-child::before { display: none; }
  .pin { width: 20px; height: 20px; border-radius: 50%; background: var(--bg-2); display: grid; place-items: center; font: var(--weight-medium) var(--text-2xs) / 1 var(--font-sans); color: var(--fg-2); }
  .hop b { font-weight: var(--weight-medium); overflow-wrap: anywhere; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
  .hop small { display: block; color: var(--fg-3); font-size: var(--text-sm); }
  .hop.fail .pin { background: var(--sev-critical); color: var(--bg); }
  .hop.fail b { color: var(--sev-critical); }

  .watchcard { margin-top: var(--space-4); }
  .watchcard :global(.watch) { display: flex; }

  @media (max-width: 1100px) {
    .top, .row2 { grid-template-columns: minmax(0, 1fr); }
  }
  @media (max-width: 640px) {
    .meta .sepdot::before { content: none; }
    .score { flex-direction: column; align-items: flex-start; gap: var(--space-4); padding: var(--space-4); }
    .cats, .path { padding: var(--space-4); }
    .it { grid-template-columns: minmax(0, 1fr) auto; }
    .it .gain { display: none; }
    .it .t { flex-wrap: wrap; }
    .it .t b { white-space: normal; }
  }
  @media (forced-colors: active) {
    .ring .val { forced-color-adjust: none; stroke: CanvasText; }
    .bar > i, .proj-bar .now { forced-color-adjust: none; background: CanvasText; }
  }
</style>
