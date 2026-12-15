<script lang="ts">
  // The example's 3-step tour (D1): see the proof, fix it, see it verified.
  // Each step does the thing when asked (selects the finding, opens the fix),
  // so a new user gets to "fixed and verified" by following one button.
  import { scorecardOf } from "../lib/score";
  import { app, t, endTour } from "../lib/state.svelte";
  import { Icon } from "./icons";

  const step = $derived(app.tour ?? 0);
  const fixed = $derived(app.resolved.length > 0);
  const proofGroup = $derived(app.report?.findings.find((f) => f.evidence && !f.autofix) ?? app.report?.findings.find((f) => f.evidence) ?? null);
  // The example's showcase fixes: one file each, close the finding entirely and
  // need no manual step (rotating a key would). Any other fixable one otherwise.
  const SHOWCASE = ["LP-STRIPE-001", "LP-SUPA-001"];
  const fixGroup = $derived(
    SHOWCASE.map((id) => app.report?.findings.find((f) => f.rule_id === id && f.autofix)).find(Boolean) ??
      app.report?.findings.find((f) => f.autofix) ??
      null,
  );
  const before = $derived(app.baseline ? scorecardOf(app.baseline).overall : null);
  const after = $derived(app.report ? scorecardOf(app.report).overall : null);

  // Fixing moves the tour on by itself.
  $effect(() => {
    if (fixed && app.tour !== null && app.tour < 2) app.tour = 2;
  });

  function showProof() {
    if (!proofGroup) return;
    app.selected = proofGroup.rule_id;
    app.place = proofGroup.fingerprint;
    app.detailOpen = true;
    queueMicrotask(() => document.querySelector(".proof")?.scrollIntoView({ block: "center", behavior: "smooth" }));
    app.tour = 1;
  }

  function fix() {
    if (!fixGroup) return;
    app.selected = fixGroup.rule_id;
    app.place = fixGroup.fingerprint;
    app.fixRequest++;
  }
</script>

{#if app.tour !== null && app.screen === "report"}
  <aside class="tour fade-in" aria-labelledby="tour-t" aria-live="polite">
    <div class="steps" aria-hidden="true">
      {#each [0, 1, 2] as i (i)}<span class:on={i <= step}></span>{/each}
    </div>
    <p class="eyebrow">{t("tour.step", { n: step + 1, total: 3 })}</p>
    {#if step === 0}
      <h2 id="tour-t">{t("tour.proofTitle")}</h2>
      <p>{t("tour.proofBody")}</p>
      <div class="acts">
        <button class="btn sm" onclick={showProof} disabled={!proofGroup}><Icon name="proof" />{t("tour.proofCta")}</button>
        <button class="btn ghost sm" onclick={endTour}>{t("tour.skip")}</button>
      </div>
    {:else if step === 1}
      <h2 id="tour-t">{t("tour.fixTitle")}</h2>
      <p>{t("tour.fixBody")}</p>
      <div class="acts">
        <button class="btn sm" onclick={fix} disabled={!fixGroup}><Icon name="fix" />{t("tour.fixCta")}</button>
        <button class="btn ghost sm" onclick={endTour}>{t("tour.skip")}</button>
      </div>
    {:else}
      <h2 id="tour-t" class="ok"><span class="draw"><Icon name="verified" size={20} /></span>{t("tour.doneTitle")}</h2>
      <p>{before !== null && after !== null ? t("tour.doneBody", { before, after }) : t("tour.doneBodyPlain")}</p>
      <div class="acts">
        <button class="btn sm" onclick={endTour}><Icon name="check" />{t("tour.finish")}</button>
      </div>
    {/if}
  </aside>
{/if}

<style>
  .tour {
    position: absolute; right: 20px; bottom: 44px; z-index: var(--z-toast); width: 320px;
    padding: 14px 16px 16px; background: var(--bg-overlay); border: 1px solid var(--line-2); box-shadow: var(--shadow-lg);
  }
  .steps { display: flex; gap: 4px; margin-bottom: 12px; }
  .steps span { flex: 1; height: 2px; background: var(--line-2); transition: background-color var(--duration) var(--ease); }
  .steps span.on { background: var(--fg); }
  h2 { margin-top: 8px; font: var(--weight-medium) var(--text-lg) / 1.3 var(--sans); display: flex; align-items: center; gap: 8px; }
  h2.ok { color: var(--ok); }
  p:not(.eyebrow) { margin-top: 6px; font-size: var(--text-md); color: var(--fg-2); }
  .acts { display: flex; gap: 8px; margin-top: 14px; }
</style>
