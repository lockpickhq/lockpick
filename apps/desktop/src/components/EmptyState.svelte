<script lang="ts">
  // Empty, error and edge states (D7): one mark, one line of code-like context, a
  // title that says what happened, a sentence that says what to do, and at most two
  // actions. Drawn first in the state catalog (phase 1), used by every screen now.
  import type { Snippet } from "svelte";
  import { Icon, type IconName } from "./icons";

  let {
    icon,
    tone = "neutral",
    code,
    title,
    body,
    detail,
    actions,
    live = false,
  }: {
    icon: IconName;
    tone?: "neutral" | "warn" | "error" | "ok";
    code: string;
    title: string;
    body: string;
    detail?: string;
    actions?: Snippet;
    /** Announce it when it appears (an error that replaces a running scan). */
    live?: boolean;
  } = $props();
  const id = $props.id();
</script>

<section class="panel tone-{tone} enter" aria-labelledby="{id}-t" role={live ? (tone === "error" ? "alert" : "status") : undefined}>
  <span class="mark"><Icon name={icon} size={20} /></span>
  <h2 id="{id}-t">{title}</h2>
  <p class="body">{body}</p>
  <p class="code mono">{code}</p>
  {#if detail}<p class="detail mono sel">{detail}</p>{/if}
  {#if actions}<div class="actions">{@render actions()}</div>{/if}
</section>

<style>
  .panel { max-width: 460px; display: flex; flex-direction: column; align-items: flex-start; }
  .mark {
    width: 40px; height: 40px; display: inline-flex; align-items: center; justify-content: center;
    border-radius: 12px; background: var(--bg-2); color: var(--fg-2); margin-bottom: var(--space-4);
  }
  .tone-warn .mark { color: var(--sev-medium); background: var(--sev-medium-bg); }
  .tone-error .mark { color: var(--danger); background: var(--danger-bg); }
  .tone-ok .mark { color: var(--ok); background: var(--ok-bg); }
  .code { order: 9; margin-top: var(--space-4); font-size: var(--text-xs); color: var(--fg-3); }
  h2 {
    font: var(--weight-strong) var(--text-3xl) / var(--leading-tight) var(--sans); letter-spacing: -0.015em;
    text-wrap: balance;
  }
  .body { margin-top: var(--space-3); color: var(--fg-2); font-size: var(--text-lg); max-width: 52ch; }
  .detail {
    margin-top: var(--space-4); padding: var(--space-2) var(--space-3); width: 100%;
    font-size: var(--text-sm); color: var(--fg-2); background: var(--bg-1); border: 1px solid var(--line); border-radius: var(--radius-control);
    word-break: break-all; white-space: pre-wrap;
  }
  .actions { display: flex; flex-wrap: wrap; gap: var(--space-3); margin-top: var(--space-5); }
</style>
