// "Ask Lockpick": the page's behavior. Everything is built with DOM nodes and
// textContent (never innerHTML), from the JSON the page embeds; no request
// is made, so what a person pastes stays in this tab.
import { answer, decode, encode, fill, toShared, type Answer, type Group, type Rule } from "../../../../packages/chat-core/chat-core.ts";

interface Data { lang: "en" | "pt"; ui: Record<string, string>; rules: Rule[]; example: string }

const dataEl = document.getElementById("chat-data");
if (dataEl) start(JSON.parse(dataEl.textContent ?? "{}") as Data);

function start({ ui, rules, example }: Data) {
  const byId = new Map(rules.map((r) => [r.id, r]));
  const log = document.getElementById("chat-log") as HTMLOListElement;
  const form = document.getElementById("chat-form") as HTMLFormElement;
  const input = document.getElementById("chat-input") as HTMLTextAreaElement;
  // Screen readers hear a short line per answer, not the whole log.
  const status = document.getElementById("chat-status");
  const calm = window.matchMedia("(prefers-reduced-motion: reduce)");

  const el = <K extends keyof HTMLElementTagNameMap>(tag: K, cls?: string, ...kids: (Node | string | null | undefined | false)[]) => {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    for (const k of kids) if (k) e.append(k);
    return e;
  };
  // Rule texts use `code` spans and nothing else.
  const rich = (tag: "p" | "span", text: string, cls?: string) => {
    const e = el(tag, cls);
    text.split("`").forEach((part, i) => e.append(i % 2 ? el("code", undefined, part) : part));
    return e;
  };
  const link = (href: string, text: string) => {
    const a = el("a", undefined, text);
    a.href = href;
    return a;
  };
  const sevTag = (sev: string) => el("span", `sev sev-${sev}`, rules.find((r) => r.sev === sev)?.sevLabel ?? sev);
  const where = (file?: string, line?: number) => (file ? (line ? `${file}:${line}` : file) : "");

  function codePair(r: Rule) {
    if (!r.bad && !r.good) return null;
    // The code scrolls sideways: focusable, so the keys can scroll it too.
    const scroller = (code: string) => {
      const pre = el("pre", undefined, el("code", undefined, code));
      pre.tabIndex = 0;
      return pre;
    };
    const pane = (label: string, cls: string, c: Rule["bad"]) =>
      c && el("figure", `chat-code ${cls}`, el("figcaption", undefined, el("span", undefined, label), el("code", undefined, c.file)), scroller(c.code));
    return el("div", "chat-pair", pane(ui.vulnerable, "is-bad", r.bad), pane(ui.fixed, "is-good", r.good));
  }

  function ruleCard(r: Rule, extra?: Node | null) {
    const dev = el("details", "chat-dev", el("summary", undefined, ui.dev), rich("p", r.dev));
    const play = codePair(r);
    return el(
      "article", "chat-card",
      el("header", undefined, sevTag(r.sev), el("h3", undefined, r.title), link(r.url, r.id)),
      extra,
      el("h4", undefined, ui.meaning), rich("p", r.plain),
      el("h4", undefined, ui.attack), rich("p", r.attack),
      el("h4", undefined, ui.fix), rich("p", r.fix),
      r.autofix && el("p", "note", ui.autofix),
      dev,
      play && el("details", "chat-dev", el("summary", undefined, ui.playground), play),
    );
  }

  function groupCard(g: Group) {
    const r = byId.get(g.rule);
    const places = g.hits.map((h) => where(h.file, h.line)).filter(Boolean);
    const list = places.length
      ? el("div", "chat-where", el("h4", undefined, ui.where), el("ul", undefined, ...places.slice(0, 5).map((p) => el("li", undefined, el("code", undefined, p)))),
          places.length > 5 ? el("p", "note", fill(ui.more, { n: places.length - 5 })) : null)
      : null;
    const steps = g.hits.find((h) => h.path?.length)?.path;
    const path = steps
      ? el("div", "chat-path", el("h4", undefined, ui.path), el("ol", undefined, ...steps.map((s) => el("li", undefined, s.title, s.file ? el("code", undefined, where(s.file, s.line)) : null))))
      : null;
    const extra = el("div", undefined, list, path);
    if (!r) return el("article", "chat-card", el("header", undefined, sevTag(g.sev), el("h3", undefined, g.title ?? g.rule)), extra, rich("p", fill(ui.unknown, { id: g.rule })));
    return ruleCard(r, extra);
  }

  function render(a: Answer): Node[] {
    switch (a.kind) {
      case "error":
        return [el("p", "chat-error", a.message === "badJson" ? `${ui.badJson}${a.detail ? `: ${a.detail}` : "."}` : ui[a.message])];
      case "rules":
        return a.ids.map((id) => {
          const r = byId.get(id);
          return r ? ruleCard(r) : rich("p", fill(ui.unknown, { id }), "chat-error");
        });
      case "search": {
        const list = el("ul", "chat-related", ...a.ids.map((id) => {
          const r = byId.get(id)!;
          const b = el("button", "btn ghost", sevTag(r.sev), r.title, el("code", undefined, r.id));
          b.type = "button";
          b.addEventListener("click", () => ask(r.id));
          return el("li", undefined, b);
        }));
        return [el("p", undefined, ui.related), list];
      }
      case "report": {
        const r = a.report;
        const head = el("p", "chat-grade");
        if (r.grade) head.append(el("strong", undefined, `${r.shared ? ui.gradeClaimed : ui.grade} ${r.grade}`), r.hiddenCritical ? ` ${hiddenNote(r)}` : "", r.overall != null ? ` · ${r.overall} ${ui.of100}` : "", " · ");
        head.append(r.total === 1 ? ui.findings1 : fill(ui.findingsN, { n: r.total }));
        // A link can carry any numbers: never shown like a real scan.
        const warn = r.shared ? el("p", "chat-unverified", el("strong", undefined, ui.unverifiedHead), " ", ui.unverified) : null;
        return [...(warn ? [warn] : []), head, ...(r.total ? r.groups.map(groupCard) : [el("p", undefined, r.shared ? ui.cleanClaimed : ui.clean)])];
      }
    }
  }

  const hiddenNote = (r: { hiddenCritical: number; hiddenByConfig: boolean }) =>
    fill(r.hiddenByConfig ? (r.hiddenCritical === 1 ? ui.hiddenCfg1 : ui.hiddenCfgN) : r.hiddenCritical === 1 ? ui.hidden1 : ui.hiddenN, { n: r.hiddenCritical });

  // One short line for the live region.
  function summary(a: Answer): string {
    switch (a.kind) {
      case "error":
        return a.message === "badJson" ? ui.badJson : ui[a.message];
      case "rules":
        return a.ids.map((id) => byId.get(id)?.title ?? id).join("; ");
      case "search":
        return `${ui.related} ${a.ids.map((id) => byId.get(id)?.title ?? id).join("; ")}`;
      case "report": {
        const r = a.report;
        const n = r.total === 1 ? ui.findings1 : fill(ui.findingsN, { n: r.total });
        const g = r.grade ? `${r.shared ? ui.gradeClaimed : ui.grade} ${r.grade}${r.hiddenCritical ? ` ${hiddenNote(r)}` : ""}, ` : "";
        return `${r.shared ? `${ui.unverifiedHead} ` : ""}${g}${n}`;
      }
    }
  }

  function shareBox(a: Answer) {
    const box = el("div", "chat-share");
    const btn = el("button", "btn ghost", ui.share);
    btn.type = "button";
    let paths: HTMLInputElement | null = null;
    if (a.kind === "report" && a.report.groups.some((g) => g.hits.some((h) => h.file))) {
      paths = el("input");
      paths.type = "checkbox";
      box.append(el("label", undefined, paths, ` ${ui.sharePaths}`));
    }
    const out = el("input", "chat-link");
    out.readOnly = true;
    out.hidden = true;
    out.setAttribute("aria-label", ui.shareLink);
    const done = el("span", "note");
    done.setAttribute("role", "status");
    btn.addEventListener("click", async () => {
      const s = toShared(a, paths?.checked ?? false);
      if (!s) return;
      const url = `${location.origin}${location.pathname}#s=${await encode(s)}`;
      out.value = url;
      out.hidden = false;
      try {
        await navigator.clipboard.writeText(url);
        done.textContent = ui.copied;
      } catch {
        done.textContent = ui.copyFailed;
        out.select();
      }
    });
    box.prepend(btn);
    box.append(done, out, el("p", "note", ui.shareNote));
    return box;
  }

  function post(question: string | null, a: Answer, note?: string, focus = false) {
    const item = el("li", "chat-turn");
    if (question != null) {
      const q = question.length > 280 ? `${question.slice(0, 280)}…` : question;
      item.append(el("div", "chat-q", el("span", "chat-who", ui.you), el("pre", undefined, q)));
    }
    const reply = el("div", "chat-a", el("span", "chat-who", ui.bot), note ? el("p", "note", note) : null, ...render(a));
    if (a.kind === "report" && a.report.shared) reply.classList.add("is-unverified");
    if (a.kind !== "error") reply.append(shareBox(a));
    reply.tabIndex = -1;
    reply.setAttribute("aria-label", ui.answer);
    item.append(reply);
    log.append(item);
    if (status) status.textContent = `${ui.answer}: ${summary(a)}`;
    item.scrollIntoView({ behavior: calm.matches ? "auto" : "smooth", block: "start" });
    // After "Explain", keyboard and screen reader users land on the answer.
    if (focus) reply.focus({ preventScroll: true });
  }

  function ask(text: string) {
    if (!text.trim()) return;
    post(text.trim(), answer(rules, text), undefined, true);
  }

  form.addEventListener("submit", (e) => {
    e.preventDefault();
    ask(input.value);
    input.value = "";
  });
  input.addEventListener("keydown", (e) => {
    if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) form.requestSubmit();
  });
  document.getElementById("chat-clear")?.addEventListener("click", () => {
    log.replaceChildren();
    if (location.hash) history.replaceState(null, "", location.pathname);
    input.focus();
  });
  for (const b of document.querySelectorAll<HTMLButtonElement>("[data-example]")) {
    b.addEventListener("click", () => ask(b.dataset.example === "report" ? example : b.dataset.example ?? ""));
  }

  // The playground: a rule's flagged and clean code, side by side.
  const pick = document.getElementById("play-rule") as HTMLSelectElement | null;
  const stage = document.getElementById("play-stage");
  if (pick && stage) {
    const show = () => {
      const r = byId.get(pick.value);
      if (!r) return;
      const askBtn = el("button", "btn", ui.playAsk);
      askBtn.type = "button";
      askBtn.addEventListener("click", () => {
        ask(r.id);
      });
      stage.replaceChildren(el("p", undefined, sevTag(r.sev), " ", r.title), codePair(r) ?? "", rich("p", r.fix, "muted"), askBtn);
    };
    pick.addEventListener("change", show);
    show();
  }

  // A shared link: the answer is in the fragment, never sent to the server.
  // Also when a link is pasted into the address bar of an open chat.
  const openShared = () => {
    const m = /^#s=([A-Za-z0-9_-]+)$/.exec(location.hash);
    if (m) decode(m[1]).then((a) => post(null, a ?? { kind: "error", message: "badLink" }, a ? ui.shared : undefined));
  };
  openShared();
  window.addEventListener("hashchange", openShared);
}
