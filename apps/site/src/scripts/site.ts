// Tabs, copy buttons and the theme toggle. No framework; the page works without JS.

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

// The install command shown and copied is the visitor's: PowerShell on Windows.
if (/windows|win32|win64/i.test(navigator.userAgent)) {
  for (const e of document.querySelectorAll<HTMLElement>("[data-win]")) e.dataset.copy = e.dataset.win;
  for (const e of document.querySelectorAll<HTMLElement>("[data-win-text]")) e.textContent = e.dataset.winText!;
}

// Copy buttons.
for (const b of document.querySelectorAll<HTMLButtonElement>("[data-copy]")) {
  const label = b.innerHTML;
  b.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(b.dataset.copy!);
      b.textContent = b.dataset.done!;
      setTimeout(() => (b.innerHTML = label), 1400);
    } catch {}
  });
}

// Theme: system by default; the toggle pins the opposite of what is showing.
// The choice is kept under Starlight's key ("starlight-theme"), so the site
// and the docs share one preference (Base.astro reads it before paint).
const themeKey = "starlight-theme";
const toggle = document.querySelector<HTMLButtonElement>("[data-theme-toggle]");
const system = matchMedia("(prefers-color-scheme: dark)");
const isDark = () => {
  const t = document.documentElement.dataset.theme;
  return t ? t === "dark" : system.matches;
};
// A toggle button: pressed while the dark theme shows (its label says "Dark theme").
const showState = () => toggle?.setAttribute("aria-pressed", String(isDark()));
showState();
system.addEventListener("change", showState);
toggle?.addEventListener("click", () => {
  const root = document.documentElement;
  root.dataset.theme = isDark() ? "light" : "dark";
  try { localStorage.setItem(themeKey, root.dataset.theme); } catch {}
  showState();
});

// The small-screen menu (<details>): Esc, a click outside it or Tab out of it
// closes it, like any other menu. Esc puts the focus back on its button.
const menu = document.querySelector<HTMLDetailsElement>("details.menu");
if (menu) {
  const summary = menu.querySelector("summary");
  const close = (refocus: boolean) => {
    if (!menu.open) return;
    menu.open = false;
    if (refocus) summary?.focus();
  };
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape") close(menu.contains(document.activeElement));
  });
  document.addEventListener("click", (e) => {
    if (!menu.contains(e.target as Node)) close(false);
  });
  // Only when the focus lands outside: a click on the panel's own padding moves
  // it nowhere (relatedTarget null) and is handled above.
  menu.addEventListener("focusout", (e) => {
    const to = e.relatedTarget as Node | null;
    if (to && !menu.contains(to)) close(false);
  });
}

// Landing: the download buttons (the hero and the last call) download the
// installer for the visitor's system. Phones and unknown systems keep the link
// to the download page.
const osButtons = document.querySelectorAll<HTMLAnchorElement>("[data-os-dl]");
if (osButtons.length) {
  const ua = navigator.userAgent || navigator.platform;
  const os = /android|iphone|ipad|ipod/i.test(ua) ? null
    : /windows|win32|win64/i.test(ua) ? "windows"
    : /mac/i.test(ua) ? "macos"
    : /linux|x11|cros/i.test(ua) ? "linux" : null;
  if (os) {
    for (const b of osButtons) {
      const files = JSON.parse(b.dataset.osDl!) as Record<string, string>;
      const names = JSON.parse(b.dataset.osNames!) as Record<string, string>;
      b.href = files[os];
      b.querySelector("span")!.textContent = b.dataset.osLabel!.replace("{os}", names[os]);
    }
  }
}
