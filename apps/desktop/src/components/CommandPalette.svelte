<script lang="ts">
  // Ctrl/⌘K (D8): every command, the problems of the open report and the
  // projects, behind one search. A modal <dialog>: focus stays inside, Esc closes,
  // and focus goes back where it was.
  import { onMount } from "svelte";
  import { commands, keyLabel, matches, type Command, type Section } from "../lib/commands";
  import { fold, group } from "../lib/groups";
  import { pick, sevLabel } from "../lib/i18n";
  import { app, t, openProject, go } from "../lib/state.svelte";
  import type { Sev } from "../lib/types";
  import { Icon, type IconName } from "./icons";

  type Item =
    | { kind: "cmd"; id: string; c: Command }
    | { kind: "problem"; id: string; rule: string; title: string; sev: Sev; n: number }
    | { kind: "project"; id: string; pid: string; name: string; path: string; grade: string };

  let dialog = $state<HTMLDialogElement | null>(null);
  let input = $state<HTMLInputElement | null>(null);
  let q = $state("");
  let at = $state(0);
  const back = document.activeElement as HTMLElement | null;

  onMount(() => {
    dialog?.showModal();
    input?.focus();
    return () => back?.focus?.();
  });

  const SECTIONS: Section[] = ["go", "report", "project", "view"];
  const icon: Record<string, IconName> = {
    palette: "command",
    // The same icons as the sidebar, so a place looks the same wherever it is named.
    home: "projects",
    overview: "home",
    paths: "path",
    fixall: "fix",
    report: "report",
    history: "history",
    news: "news",
    settings: "settings",
    ask: "chat",
    shortcuts: "command",
    search: "search",
    next: "chevron-down",
    prev: "chevron-right",
    open: "chevron-right",
    fix: "fix",
    explain: "info",
    rescan: "rescan",
    choose: "folder",
    example: "proof",
  };

  const items = $derived.by<Item[]>(() => {
    const out: Item[] = [];
    for (const s of SECTIONS)
      for (const c of commands) if (c.section === s && c.id !== "palette" && c.enabled() && matches(c, q)) out.push({ kind: "cmd", id: "c-" + c.id, c });
    const words = fold(q).split(/\s+/).filter(Boolean);
    const hit = (s: string) => words.every((w) => fold(s).includes(w));
    if (app.report && words.length) {
      for (const g of group(app.report.findings)) {
        const title = pick(app.lang, g.title);
        if (hit(`${title} ${g.rule_id} ${g.findings.map((f) => f.file).join(" ")}`))
          out.push({ kind: "problem", id: "g-" + g.rule_id, rule: g.rule_id, title, sev: g.severity, n: g.findings.length });
      }
    }
    if (words.length) {
      for (const p of app.projects)
        if (hit(`${p.name} ${p.path}`)) out.push({ kind: "project", id: "p-" + p.id, pid: p.id, name: p.name, path: p.path, grade: p.last_grade });
    }
    return out.slice(0, 60);
  });

  $effect(() => {
    void q;
    at = 0;
  });
  $effect(() => {
    document.getElementById(`pal-${items[at]?.id}`)?.scrollIntoView({ block: "nearest" });
  });

  function close() {
    app.palette = false;
  }

  async function run(it: Item | undefined) {
    if (!it) return;
    close();
    if (it.kind === "cmd") await it.c.run();
    else if (it.kind === "problem") {
      app.selected = it.rule;
      app.place = app.report?.findings.find((f) => f.rule_id === it.rule)?.fingerprint ?? null;
      go("report");
    } else {
      const p = app.projects.find((x) => x.id === it.pid);
      if (p) await openProject(p);
    }
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "ArrowDown" || (e.ctrlKey && e.key === "n")) {
      e.preventDefault();
      at = Math.min(items.length - 1, at + 1);
    } else if (e.key === "ArrowUp" || (e.ctrlKey && e.key === "p")) {
      e.preventDefault();
      at = Math.max(0, at - 1);
    } else if (e.key === "Enter") {
      // Handled here, with or without a modifier: the screen behind the
      // palette never sees it (S3: Ctrl+Enter there writes files).
      e.preventDefault();
      e.stopPropagation();
      if (!e.repeat) run(items[at]);
    }
  }

  const head = (it: Item, i: number) => {
    const prev = items[i - 1];
    const sec = (x: Item) => (x.kind === "cmd" ? x.c.section : x.kind);
    return !prev || sec(prev) !== sec(it) ? sec(it) : null;
  };
  const secLabel = (s: string) =>
    s === "problem" ? t("pal.problems") : s === "project" ? t("pal.projects") : t(`pal.${s as Section}`);
</script>

<dialog
  bind:this={dialog}
  class="pal"
  aria-label={t("cmd.palette")}
  oncancel={(e) => {
    e.preventDefault();
    close();
  }}
  onclick={(e) => e.target === dialog && close()}
>
  <div class="box fade-in">
    <div class="field">
      <Icon name="search" />
      <input
        bind:this={input}
        bind:value={q}
        role="combobox"
        aria-expanded="true"
        aria-controls="pal-list"
        aria-activedescendant={items[at] ? `pal-${items[at].id}` : undefined}
        aria-autocomplete="list"
        placeholder={t("pal.placeholder")}
        spellcheck="false"
        autocomplete="off"
        onkeydown={onKey}
      />
      <kbd>Esc</kbd>
    </div>
    <ul id="pal-list" role="listbox" aria-label={t("cmd.palette")}>
      {#each items as it, i (it.id)}
        {@const h = head(it, i)}
        {#if h}<li class="sec eyebrow" role="presentation">{secLabel(h)}</li>{/if}
        <!-- Options are picked from the field (aria-activedescendant); the mouse clicks them. -->
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li
          id="pal-{it.id}"
          role="option"
          aria-selected={i === at}
          class="opt"
          class:on={i === at}
          onpointermove={() => (at = i)}
          onclick={() => run(it)}
        >
          {#if it.kind === "cmd"}
            <span class="ic"><Icon name={icon[it.c.id] ?? "command"} /></span>
            <span class="lb">{t(it.c.label)}</span>
            {#if it.c.keys}<span class="keys">{#each it.c.keys as k (k)}<kbd>{keyLabel(k)}</kbd>{/each}</span>{/if}
          {:else if it.kind === "problem"}
            <span class="ic sev-{it.sev}"><span class="dot" aria-hidden="true"></span></span>
            <span class="lb">{it.title}<span class="sr">, {sevLabel(app.lang, it.sev)}</span></span>
            <span class="meta">{it.n > 1 ? `${it.rule} · ×${it.n}` : it.rule}</span>
          {:else}
            <span class="ic"><Icon name="folder" /></span>
            <span class="lb" title={`${it.name}\n${it.path}`}>{it.name}<span class="meta path">{it.path}</span></span>
            <span class="meta grade-{it.grade.replace('+', 'p')}">{it.grade}</span>
          {/if}
        </li>
      {:else}
        <li class="none" role="presentation">{t("pal.none")}</li>
      {/each}
    </ul>
    <p class="foot"><span><kbd>↑</kbd><kbd>↓</kbd> {t("pal.move")}</span><span><kbd>Enter</kbd> {t("pal.run")}</span></p>
  </div>
</dialog>

<style>
  .pal { padding: 0; border: 0; background: transparent; margin: 12vh auto auto; width: min(620px, calc(100vw - 48px)); max-height: none; overflow: visible; color: var(--fg); }
  .pal::backdrop { background: var(--scrim); }
  .box { background: var(--bg-overlay); border: 1px solid var(--line-2); box-shadow: var(--shadow-lg); border-radius: var(--radius-card); overflow: hidden; display: flex; flex-direction: column; max-height: 66vh; }
  .field { display: flex; align-items: center; gap: 10px; padding: 0 14px; height: 48px; border-bottom: 1px solid var(--line); color: var(--fg-3); }
  input { flex: 1; min-width: 0; height: 100%; border: 0; outline: 0; background: none; color: var(--fg); font: 400 var(--text-xl) / 1 var(--sans); }
  input::placeholder { color: var(--fg-3); }
  ul { overflow: auto; padding: 4px; flex: 1; min-height: 0; }
  .sec { padding: 10px 10px 6px; }
  .opt { display: flex; align-items: center; gap: 10px; min-height: 34px; padding: 6px 10px; cursor: pointer; font-size: var(--text-md); }
  .opt.on { background: var(--bg-3); }
  .ic { width: 16px; display: inline-flex; justify-content: center; color: var(--fg-3); flex: none; }
  .on .ic { color: var(--fg); }
  .lb { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .meta { font: 400 var(--text-xs) / 1 var(--mono); color: var(--fg-3); flex: none; }
  .meta.path { margin-left: 10px; }
  .keys { display: inline-flex; gap: 3px; }
  .none { padding: 18px 12px; color: var(--fg-3); font-size: var(--text-md); }
  .foot { display: flex; gap: 16px; padding: 8px 14px; border-top: 1px solid var(--line); font: var(--text-xs) / 1 var(--sans); color: var(--fg-3); }
  .foot span { display: inline-flex; align-items: center; gap: 4px; }
  @media (forced-colors: active) {
    .opt.on { forced-color-adjust: none; background: Highlight; color: HighlightText; }
  }
</style>
