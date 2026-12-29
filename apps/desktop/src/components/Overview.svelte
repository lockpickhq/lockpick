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
  import { group, stacksOf } from "../lib/groups";
  import type { Report, ScanSummary } from "../lib/types";
  import { keyLabel } from "../lib/commands";
  import { Icon } from "./icons";
  import Publish from "./Publish.svelte";
  import Sev from "./v2/Sev.svelte";
  import WatchToggle from "./WatchToggle.svelte";
  import { pathsOf } from "../lib/paths";
  import AttackRoute from "./v2/AttackRoute.svelte";

  let { report }: { report: Report } = $props();

  const card = $derived(scorecardOf(report));
  const list = $derived(todos(report));
  const next = $derived(afterTodos(report, list));
  const after = $derived(afterFixAll(report));
  const fixable = $derived(fixableCount(report));
  const cats = $derived(byScore(card.categories));
  // The verdict counts problems (one per rule, as the findings screen), by the worst severity there is.
  const problems = $derived(group(report.findings));
  const critical = $derived(problems.filter((g) => g.severity === "critical").length);
  const high = $derived(problems.filter((g) => g.severity === "high").length);
  const verdict = $derived(
    critical ? t("ov.verdictCritical", { n: critical }) : high ? t("ov.verdictHigh", { n: high }) : problems.length ? t("ov.verdictOther", { n: problems.length }) : t("ov.verdictClean"),
  );
  // The same problem can sit in several places; other screens count places, so say both.
  const places = $derived(report.findings.filter((f) => f.severity === (critical ? "critical" : "high")).length);
  const stacks = $derived([...new Set(report.findings.flatMap((f) => stacksOf(f)))].map(stackLabel));
  const STACKS = 4;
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

  const handoffKey = { auto: "ov.auto", rotate: "ov.rotate", manual: "ov.manual" } as const;
</script>

<div class="scroll">
  <div class="page2 overview">
    <header class="page2-head">
      <div class="head-l">
        <h1 class="name">{report.project_name}</h1>
        <p class="meta">
          {#if stacks.length}<span class="stacks" title={stacks.join(" · ")}>{stacks.slice(0, STACKS).join(" · ")}{stacks.length > STACKS ? ` +${stacks.length - STACKS}` : ""}</span>{/if}
          <span>{t("ov.scanned", { ago: fmtAgo(app.lang, report.scanned_at), took: fmtMs(app.lang, report.duration_ms) })}</span>
        </p>
      </div>
      <div class="actions">
        <button class="btn ghost" disabled={scanning()} onclick={() => rescan()} title="{t('cmd.rescan')} ({keyLabel('Mod')} R)">
          <Icon name="rescan" />{t("cmd.rescan")}
        </button>
      </div>
    </header>

    <!-- The answer: the grade, what it means, and the one thing to do. -->
    <section class="verdict band-{band}" aria-labelledby="ov-score-h">
      <div class="mark" role="img" aria-label={t("report.gradeLabel", { grade: card.grade ?? "—", score })}>
        <b aria-hidden="true">{card.grade ?? "—"}</b>
        <span aria-hidden="true">{t("ov.of100", { n: card.overall ?? "—" })}</span>
      </div>
      <div class="say">
        <h2 id="ov-score-h">{verdict}</h2>
        {#if (critical || high) && places > (critical || high)}<p class="trendtxt">{t("ov.inPlaces", { n: places })}</p>{/if}
        {#if list.length}
          <p class="why">{t("ov.takesTo", { n: list.length, score: next.score, grade: next.grade })}</p>
        {:else}
          <p class="why">{t("ov.verdictCleanSub")}</p>
        {/if}
        <p class="trendtxt" class:wait={!tr}>{trendText}</p>
      </div>
      <div class="do">
        {#if fixable && !app.historic}
          <button class="btn lg" onclick={() => go("fixall")}><Icon name="fix" />{t("fa.cta", { n: fixable })}</button>
          <small>{t("ov.fixHint")}</small>
        {:else}
          <button class="btn lg" onclick={() => go("report")}><Icon name="report" />{t("ov.seeAll", { n: report.findings.length })}</button>
        {/if}
      </div>
    </section>

    {#if route}
      <section class="path" aria-labelledby="ov-route-h">
        <div class="ch">
          <h2 id="ov-route-h">{t("ov.routeTitle")}</h2>
          <button class="linkish" onclick={() => { app.pathAt = 0; go("paths"); }}>{t("ov.pathAll", { n: paths.length })} →</button>
        </div>
        <AttackRoute path={route} compact />
      </section>
    {/if}

    <div class="cols2">
      <section class="todo" aria-labelledby="ov-now-h">
        <div class="ch">
          <h2 id="ov-now-h">{t("ov.first")}</h2>
          <button class="linkish" onclick={() => go("report")}>{t("ov.seeAllLink", { n: report.findings.length })} →</button>
        </div>
        {#if list.length}
          <ol>
            {#each list as item (item.group.rule_id)}
              <li class="it">
                <div class="what">
                  <b>{pick(app.lang, item.group.title)}</b>
                  <div class="f">
                    <Sev sev={item.group.severity} />
                    <span class="mono" title="{item.first.file}:{item.first.line}">{item.first.file}:{item.first.line}</span>
                    {#if item.group.findings.length > 1}<span>{t("ov.places", { n: item.group.findings.length })}</span>{/if}
                  </div>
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

      <div class="aside">
        <Publish {report} />
        <section class="cats" aria-labelledby="ov-cats-h">
          <div class="ch"><h2 id="ov-cats-h">{t("ov.byArea")}</h2><span>{t("ov.scale")}</span></div>
          <ul>
            {#each cats as c (c.id)}
              {@const a = after.get(c.id) ?? c.score}
              <li class="cat sev-{c.worst ?? 'none'}">
                <span class="cn">{catLabel(app.lang, c.id)}</span>
                <span class="bar" aria-hidden="true"><i style:width="{c.score}%"></i>{#if fixable && a > c.score}<em style:left="calc({a}% - 1px)"></em>{/if}</span>
                <span class="n">{c.score}</span>
                <span class="sr">{c.worst ? `, ${sevLabel(app.lang, c.worst)}` : ""}{a > c.score ? `, ${t("ov.afterSr", { n: a })}` : ""}</span>
              </li>
            {/each}
          </ul>
          {#if fixable}<p class="legend"><i aria-hidden="true"></i>{t("ov.afterMark")}</p>{/if}
        </section>
      </div>
    </div>

    <!-- Only a folder of this computer: a GitHub download lives in a temporary folder. -->
    {#if app.folder && !app.historic && !app.folder.remote && app.folder.project_id === report.project_id}
      <div class="watchcard"><WatchToggle folder={app.folder} card /></div>
    {/if}
  </div>
</div>

<style>
  .scroll { position: relative; height: 100%; overflow: auto; }
  .overview { max-width: 1180px; }
  .page2-head { align-items: center; }
  .head-l { min-width: 0; }
  .name { font: var(--weight-strong) var(--text-2xl) / 1.3 var(--font-sans); overflow-wrap: anywhere; }
  .page2-head .meta { margin-top: 0; }
  .stacks { color: var(--fg-2); }

  .band-ok { --g: var(--ok); }
  .band-c { --g: var(--sev-medium); }
  .band-d { --g: var(--sev-high); }
  .band-f { --g: var(--sev-critical); }
  .band-none { --g: var(--fg-3); }

  .verdict { display: grid; grid-template-columns: auto minmax(0, 1fr) auto; align-items: center; gap: var(--space-5); margin-top: var(--space-4); padding: var(--space-5) 0; border-block: 1px solid var(--line); }
  .mark { width: 112px; display: grid; justify-items: center; gap: var(--space-2); }
  .mark b { display: grid; place-items: center; width: 112px; height: 112px; border: 3px solid var(--g); border-radius: 20px; color: var(--g); font: var(--weight-strong) 68px / 1 var(--font-sans); letter-spacing: -0.03em; }
  .mark span { font-size: var(--text-md); color: var(--fg-2); font-variant-numeric: tabular-nums; }
  .say h2 { font: var(--weight-strong) 28px / 1.2 var(--font-sans); letter-spacing: -0.02em; text-wrap: balance; }
  .why { margin-top: var(--space-2); color: var(--fg-2); font-size: var(--text-lg); text-wrap: pretty; }
  .trendtxt { margin-top: var(--space-1); color: var(--fg-3); font-size: var(--text-sm); }
  .do { display: grid; justify-items: stretch; gap: var(--space-2); text-align: center; }
  .do small { color: var(--fg-3); font-size: var(--text-xs); }

  .ch { display: flex; align-items: baseline; gap: var(--space-3); margin-bottom: var(--space-3); }
  .ch h2 { font: var(--weight-strong) var(--text-lg) / 1.3 var(--font-sans); }
  .ch > span, .ch .linkish { margin-left: auto; font-size: var(--text-sm); color: var(--fg-3); }
  .ch .linkish:hover { color: var(--fg); }

  .path { padding: var(--space-5) 0; border-bottom: 1px solid var(--line); }
  .path .ch { margin-bottom: var(--space-4); }

  .cols2 { display: grid; grid-template-columns: minmax(0, 1fr) 340px; gap: var(--space-6); padding-top: var(--space-5); align-items: start; }
  .todo ol { list-style: none; margin: 0; padding: 0; counter-reset: first; }
  .it { counter-increment: first; display: grid; grid-template-columns: 24px minmax(0, 1fr) auto auto; align-items: center; gap: var(--space-4); padding: var(--space-3) 0; border-top: 1px solid var(--line); }
  .it::before { content: counter(first); font: var(--weight-strong) var(--text-xl) / 1 var(--font-sans); color: var(--fg-3); font-variant-numeric: tabular-nums; }
  .what { min-width: 0; }
  .what > b { display: block; font-weight: var(--weight-medium); overflow-wrap: anywhere; }
  .f { display: flex; flex-wrap: wrap; align-items: center; gap: 0 var(--space-3); margin-top: 2px; font-size: var(--text-sm); color: var(--fg-3); min-width: 0; }
  .f .mono { overflow-wrap: anywhere; }
  .gain { text-align: right; min-width: 64px; }
  .gain b { display: block; font: var(--weight-medium) var(--text-md) / 1.2 var(--font-sans); font-variant-numeric: tabular-nums; color: var(--ok); }
  .gain small { display: block; font-size: var(--text-xs); color: var(--fg-3); }
  .empty { display: flex; align-items: center; gap: var(--space-3); padding: var(--space-3) 0; color: var(--ok); border-top: 1px solid var(--line); }
  .empty p { color: var(--fg-2); }

  .aside { display: grid; gap: var(--space-5); min-width: 0; }
  .cat { display: grid; grid-template-columns: minmax(84px, 112px) 1fr 32px; align-items: center; gap: var(--space-3); height: 28px; }
  .cn { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--fg-2); }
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

  .watchcard { margin-top: var(--space-5); }
  .watchcard :global(.watch) { display: flex; }

  @media (max-width: 1240px) {
    .cols2 { grid-template-columns: minmax(0, 1fr); }
    .aside { grid-template-columns: repeat(2, minmax(0, 1fr)); gap: var(--space-6); padding-top: var(--space-4); border-top: 1px solid var(--line); align-items: start; }
  }
  @media (max-width: 1100px) {
    .verdict { gap: var(--space-4); padding: var(--space-4) 0; }
    .mark, .mark b { width: 88px; }
    .mark b { height: 88px; font-size: 52px; border-radius: 16px; }
    .say h2 { font-size: 22px; }
    .path { padding: var(--space-4) 0; }
  }
  @media (max-width: 720px) {
    .verdict { grid-template-columns: auto minmax(0, 1fr); }
    .do { grid-column: 1 / -1; justify-items: start; text-align: left; }
    .aside { grid-template-columns: minmax(0, 1fr); }
    .it { grid-template-columns: 24px minmax(0, 1fr) auto; }
    .it .gain { display: none; }
  }
  @media (forced-colors: active) {
    .mark b { border-color: CanvasText; color: CanvasText; }
    .bar > i { forced-color-adjust: none; background: CanvasText; }
  }
</style>
