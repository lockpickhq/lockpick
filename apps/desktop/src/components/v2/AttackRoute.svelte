<script lang="ts">
  // An attacker's path drawn as stops joined by the symbol's notch (DK2): the way in,
  // the access, the hole (where a fix breaks the whole path) and the damage. A list
  // for screen readers, each stop a sentence; a stop in a file opens it in the report.
  import { app, t, showFinding } from "../../lib/state.svelte";
  import { breakAt, rolesOf, type AttackPath, type StepRole } from "../../lib/paths";
  import { Icon, type IconName } from "../icons";

  let { path, vertical = false }: { path: AttackPath; vertical?: boolean } = $props();

  const roles = $derived(rolesOf(path.steps));
  const cut = $derived(breakAt(path));
  const ICON: Record<StepRole, IconName | null> = { entry: "globe", access: "terminal", hole: null, damage: "database", step: null };

  const where = (s: AttackPath["steps"][number]) => (s.file ? (s.line ? `${s.file}:${s.line}` : s.file) : null);
  /** A step in a file opens the finding it is, else the path's own finding. */
  function open(i: number) {
    const s = path.steps[i];
    const f = app.report?.findings.find((x) => x.fingerprint === s.finding) ?? path.finding;
    showFinding(f.rule_id, f.fingerprint);
  }
</script>

<ol class="route" class:vertical aria-label={t("ap.eyebrow")}>
  {#each path.steps as s, i (i)}
    {#if i > 0}
      <li class="join" class:hot={i > cut && cut >= 0} aria-hidden="true">
        <svg viewBox="0 0 40 20"><path d="M6 10 H32 M27 5 L32 10 L27 15" /></svg>
      </li>
    {/if}
    <li class="stop" class:fail={i === cut} class:impact={roles[i] === "damage"}>
      <div class="label">
        <span class="role"><span class="pin" aria-hidden="true">{i + 1}</span>{t(`ap.role.${roles[i]}`)}</span>
        {#if i === cut}
          <span class="breakhere"><Icon name="fix" />{t("ap.breakHere")}</span>
        {:else if ICON[roles[i]]}
          <Icon name={ICON[roles[i]]!} />
        {/if}
      </div>
      <b class="sel">{s.text[app.lang]}</b>
      {#if i === cut && path.finding.levels}
        <p>{path.finding.levels.plain[app.lang]}</p>
      {/if}
      {#if where(s)}
        <button class="loc" title={t("ap.openStep", { where: where(s)! })} onclick={() => open(i)}>{where(s)}</button>
      {/if}
    </li>
  {/each}
</ol>

<style>
  .route { display: flex; align-items: stretch; list-style: none; margin: 0; padding: 0; }
  .stop {
    flex: 1 1 0; min-width: 0; display: flex; flex-direction: column; gap: var(--space-3);
    padding: var(--space-4); border: 1px solid var(--line); background: var(--bg-1); border-radius: var(--radius-card);
  }
  .role { display: inline-flex; align-items: center; gap: var(--space-2); font-size: var(--text-sm); color: var(--fg-3); }
  .pin { width: 20px; height: 20px; border-radius: 50%; background: var(--bg-2); display: grid; place-items: center; font: var(--weight-medium) var(--text-2xs) / 1 var(--font-sans); color: var(--fg-2); font-variant-numeric: tabular-nums; }
  .stop.fail .pin { background: var(--sev-critical); color: var(--bg); }
  .stop .label { display: flex; justify-content: space-between; align-items: center; gap: var(--space-2); }
  .stop .label :global(.icon) { color: var(--fg-3); }
  .stop b {
    font: var(--weight-strong) var(--type-body) / 1.4 var(--font-sans); overflow-wrap: anywhere;
    display: -webkit-box; -webkit-line-clamp: 4; line-clamp: 4; -webkit-box-orient: vertical; overflow: hidden;
  }
  .stop p { color: var(--fg-2); display: -webkit-box; -webkit-line-clamp: 4; line-clamp: 4; -webkit-box-orient: vertical; overflow: hidden; }
  .loc {
    margin-top: auto; text-align: left; font: var(--type-label) / 1.5 var(--font-mono); color: var(--fg-2);
    overflow-wrap: anywhere;
  }
  .loc:hover { color: var(--fg); text-decoration: underline; }
  .stop.fail { border-color: color-mix(in srgb, var(--sev-critical) 45%, transparent); background: color-mix(in srgb, var(--sev-critical) 6%, var(--bg-1)); }
  .stop.fail b { color: var(--sev-critical); }
  .breakhere { display: inline-flex; align-items: center; gap: 4px; color: var(--sev-critical); }
  .breakhere :global(.icon) { color: currentColor !important; width: 12px; height: 12px; }
  .join { flex: 0 0 32px; display: flex; align-items: center; justify-content: center; }
  .join svg { width: 28px; height: 14px; }
  .join path { fill: none; stroke: var(--fg-3); stroke-width: 1.5; stroke-linecap: round; stroke-linejoin: round; }
  /* Stacked: in the finding's detail pane (v3), and in any window under 1000 px. */
  .route.vertical { flex-direction: column; }
  .route.vertical .stop { padding: var(--space-3) var(--space-4); gap: var(--space-2); }
  .route.vertical .join { flex-basis: 20px; }
  .route.vertical .join svg { width: 20px; height: 10px; transform: rotate(90deg); }
  @media (max-width: 1000px) {
    .route { flex-direction: column; }
    .join { flex-basis: 20px; }
    .join svg { width: 20px; height: 10px; transform: rotate(90deg); }
  }
</style>
