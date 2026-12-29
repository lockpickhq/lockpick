<script lang="ts">
  // The attacker's path, the app's signature (DK2, same drawing as the site): numbered
  // squares on one line, from the way in to the damage. The line turns red at the hole,
  // where a fix breaks the whole path. A list for screen readers, each stop a sentence;
  // a stop in a file opens it in the report.
  import { app, t, showFinding } from "../../lib/state.svelte";
  import { chunks } from "../../lib/rich";
  import { breakAt, rolesOf, type AttackPath } from "../../lib/paths";

  let {
    path,
    vertical = false,
    compact = false,
    still = false,
  }: { path: AttackPath; vertical?: boolean; compact?: boolean; still?: boolean } = $props();

  const roles = $derived(rolesOf(path.steps));
  const cut = $derived(breakAt(path));

  const where = (s: AttackPath["steps"][number]) => (s.file ? (s.line ? `${s.file}:${s.line}` : s.file) : null);
  /** A step in a file opens the finding it is, else the path's own finding. */
  function open(i: number) {
    const s = path.steps[i];
    const f = app.report?.findings.find((x) => x.fingerprint === s.finding) ?? path.finding;
    showFinding(f.rule_id, f.fingerprint);
  }
</script>

<div class="rw">
  <ol class="route" class:vertical class:compact aria-label={t("ap.eyebrow")} style:--n={path.steps.length}>
    {#each path.steps as s, i (i)}
      <li class="stop" class:fail={i === cut} class:hot={cut >= 0 && i >= cut} class:impact={roles[i] === "damage"}>
        <span class="pin" aria-hidden="true">{i + 1}</span>
        <div class="txt">
          <span class="role">
            {t(`ap.role.${roles[i]}`)}
            {#if i === cut}<span class="breakhere">· {t("ap.breakHere")}</span>{/if}
          </span>
          <b class="sel">{#each chunks(s.text[app.lang]) as c, k (k)}{#if c.code}<code>{c.s}</code>{:else}{c.s}{/if}{/each}</b>
          {#if !compact && i === cut && path.finding.levels}
            <p>{path.finding.levels.plain[app.lang]}</p>
          {/if}
          {#if where(s)}
            {#if still}
              <span class="loc">{where(s)}</span>
            {:else}
              <button class="loc" title={t("ap.openStep", { where: where(s)! })} onclick={() => open(i)}>{where(s)}</button>
            {/if}
          {/if}
        </div>
      </li>
    {/each}
  </ol>
</div>

<style>
  .rw { container-type: inline-size; min-width: 0; }
  .route { display: grid; grid-template-columns: repeat(var(--n), minmax(0, 1fr)); list-style: none; margin: 0; padding: 0; }
  .stop { position: relative; min-width: 0; padding-right: var(--space-4); display: flex; flex-direction: column; gap: var(--space-3); }
  .stop:last-child { padding-right: 0; }
  /* The line between two squares takes the color of the stretch it starts. */
  .stop:not(:last-child)::after { content: ""; position: absolute; top: 12px; left: 32px; right: 8px; height: 2px; background: var(--line-2); }
  .stop.hot::after { background: var(--sev-critical) !important; }
  .pin {
    width: 26px; height: 26px; flex: none; display: grid; place-items: center; border-radius: 6px; border: 1.5px solid var(--line-input);
    font: var(--weight-strong) var(--text-md) / 1 var(--font-sans); color: var(--fg-2); font-variant-numeric: tabular-nums;
  }
  .stop.hot .pin { border-color: var(--sev-critical); color: var(--sev-critical); }
  .stop.fail .pin { background: var(--sev-critical); color: var(--bg); }
  .txt { min-width: 0; display: flex; flex-direction: column; align-items: flex-start; gap: 6px; }
  .role { font-size: var(--text-sm); color: var(--fg-3); }
  .breakhere { color: var(--sev-critical); font-weight: var(--weight-medium); }
  b { font: var(--weight-medium) var(--type-body) / 1.45 var(--font-sans); color: var(--fg); overflow-wrap: anywhere; text-wrap: pretty; }
  b code { font-size: 0.9em; }
  p { font-size: var(--text-md); line-height: 1.5; color: var(--fg-2); }
  .loc { text-align: left; max-width: 100%; font: var(--text-sm) / 1.5 var(--font-mono); color: var(--fg-3); overflow-wrap: anywhere; }
  button.loc:hover { color: var(--fg); text-decoration: underline; text-underline-offset: 3px; }

  /* Stacked: in the finding's detail pane, and wherever four columns do not fit. */
  .route.vertical { grid-template-columns: minmax(0, 1fr); }
  .route.vertical .stop { flex-direction: row; gap: var(--space-3); padding: 0 0 var(--space-4); }
  .route.vertical .stop:last-child { padding-bottom: 0; }
  .route.vertical .stop:not(:last-child)::after { top: 30px; bottom: 4px; left: 12px; right: auto; width: 2px; height: auto; }
  .route.vertical .txt { gap: 2px; padding-top: 3px; }
  @container (max-width: 620px) {
    .route { grid-template-columns: minmax(0, 1fr); }
    .stop { flex-direction: row; gap: var(--space-3); padding: 0 0 var(--space-4); }
    .stop:last-child { padding-bottom: 0; }
    .stop:not(:last-child)::after { top: 30px; bottom: 4px; left: 12px; right: auto; width: 2px; height: auto; }
    .txt { gap: 2px; padding-top: 3px; }
  }
  @media (forced-colors: active) {
    .stop::after { forced-color-adjust: none; background: CanvasText !important; }
    .stop.fail .pin { forced-color-adjust: none; background: Highlight; color: HighlightText; border-color: Highlight; }
  }
</style>
