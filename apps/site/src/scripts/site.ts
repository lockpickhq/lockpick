// Tabs, copy buttons, theme toggle and the terminal replay. No framework; the page works without JS.

const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;

// Tabs (WAI-ARIA pattern: arrows move focus, panels are siblings referenced by aria-controls).
for (const root of document.querySelectorAll<HTMLElement>("[data-tabs]")) {
  const tabs = [...root.querySelectorAll<HTMLButtonElement>(":scope [role=tab]")].filter((b) => b.closest("[data-tabs]") === root);
  const select = (tab: HTMLButtonElement, focus = false) => {
    for (const t of tabs) {
      const on = t === tab;
      t.setAttribute("aria-selected", String(on));
      t.tabIndex = on ? 0 : -1;
      document.getElementById(t.getAttribute("aria-controls")!)!.hidden = !on;
    }
    if (focus) tab.focus();
    root.dispatchEvent(new CustomEvent("tabchange", { detail: tab }));
  };
  tabs.forEach((t, i) => {
    t.addEventListener("click", () => select(t));
    t.addEventListener("keydown", (e) => {
      const d = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
      if (d) select(tabs[(i + d + tabs.length) % tabs.length], true);
    });
  });
}

// Copy buttons.
for (const b of document.querySelectorAll<HTMLButtonElement>("[data-copy]")) {
  const label = b.textContent;
  b.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(b.dataset.copy!);
      b.textContent = b.dataset.done!;
      setTimeout(() => (b.textContent = label), 1400);
    } catch {}
  });
}

// Theme: system by default; the toggle pins the opposite of what is showing.
document.querySelector("[data-theme-toggle]")?.addEventListener("click", () => {
  const root = document.documentElement;
  const dark = root.dataset.theme ? root.dataset.theme === "dark" : matchMedia("(prefers-color-scheme: dark)").matches;
  root.dataset.theme = dark ? "light" : "dark";
  try { localStorage.setItem("theme", root.dataset.theme); } catch {}
});

// Nav: mark the section in view.
const navLinks = new Map([...document.querySelectorAll<HTMLAnchorElement>("[data-nav]")].map((a) => [a.dataset.nav!, a]));
if (navLinks.size) {
  const seen = new IntersectionObserver((es) => {
    for (const e of es) if (e.isIntersecting) for (const [id, a] of navLinks) a.classList.toggle("on", id === e.target.id);
  }, { rootMargin: "-45% 0px -50% 0px" });
  for (const id of navLinks.keys()) { const s = document.getElementById(id); if (s) seen.observe(s); }
}

// Terminal: print the recorded output line by line, like the CLI does, the first time it is seen.
const term = document.querySelector<HTMLElement>("[data-term]");
if (term) {
  let timer = 0;
  const play = (pane: HTMLElement | null) => {
    if (!pane || reduced) return;
    clearTimeout(timer);
    const lines = [...pane.querySelectorAll<HTMLElement>(".ln")];
    const pre = pane.querySelector("pre")!;
    pre.scrollTop = 0;
    lines.forEach((l) => l.classList.add("off"));
    let i = 0;
    const step = () => {
      // the command "types", then output arrives in bursts like a real run
      const n = i === 0 ? 1 : 2 + Math.floor(Math.random() * 3);
      for (let k = 0; k < n && i < lines.length; k++, i++) lines[i].classList.remove("off");
      if (i < lines.length) timer = window.setTimeout(step, i === 1 ? 420 : 28);
    };
    step();
  };
  const visible = () => term.querySelector<HTMLElement>("[role=tabpanel]:not([hidden])");
  term.addEventListener("tabchange", () => play(visible()));
  term.querySelector("[data-replay]")?.addEventListener("click", () => play(visible()));
  const io = new IntersectionObserver((es) => {
    if (es.some((e) => e.isIntersecting)) { io.disconnect(); play(visible()); }
  }, { threshold: 0.25 });
  io.observe(term);
}
