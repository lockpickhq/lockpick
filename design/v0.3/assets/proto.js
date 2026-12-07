// Lockpick v0.3 prototypes: language, theme and navigation, from the URL.
//   ?lang=pt|en      default pt
//   ?theme=dark|light default dark
//   ?shot            hides the prototype bar (used by scripts/shoot.mjs)
// Runs in <head> before paint, so a capture never shows the wrong language or theme.
(function () {
  const q = new URLSearchParams(location.search);
  const lang = q.get("lang") === "en" ? "en" : "pt";
  const theme = q.get("theme") === "light" ? "light" : "dark";
  const root = document.documentElement;
  root.lang = lang === "en" ? "en" : "pt-BR";
  root.dataset.theme = theme;
  if (q.has("shot")) root.classList.add("shot");

  const keep = (href, over = {}) => {
    const u = new URL(href, location.href);
    if (u.origin !== location.origin && u.protocol !== "file:") return href;
    if (!/\.html$/.test(u.pathname)) return href;
    const p = new URLSearchParams({ lang, theme, ...over });
    if (q.has("shot")) p.set("shot", "");
    u.search = p.toString();
    return u.href;
  };

  document.addEventListener("DOMContentLoaded", () => {
    for (const a of document.querySelectorAll("a[href]")) {
      const h = a.getAttribute("href");
      if (h && !h.startsWith("#") && !/^[a-z]+:/i.test(h)) a.href = keep(h);
    }
    window.LP_ICONS && window.LP_ICONS.fill(document);

    const bar = document.createElement("nav");
    bar.className = "proto-bar";
    bar.setAttribute("aria-label", "Prototype");
    const here = location.pathname.split("/").pop();
    const link = (text, over, pressed) => {
      const a = document.createElement("a");
      a.textContent = text;
      a.href = keep(here, over);
      if (pressed !== undefined) a.setAttribute("aria-pressed", String(pressed));
      return a;
    };
    const index = document.createElement("a");
    index.textContent = lang === "en" ? "All screens" : "Todas as telas";
    index.href = keep(new URL(document.querySelector('meta[name="lp-index"]')?.content || "index.html", location.href).href);
    bar.append(
      index,
      link("PT", { lang: "pt" }, lang === "pt"),
      link("EN", { lang: "en" }, lang === "en"),
      link(lang === "en" ? "Dark" : "Escuro", { theme: "dark" }, theme === "dark"),
      link(lang === "en" ? "Light" : "Claro", { theme: "light" }, theme === "light"),
    );
    document.body.append(bar);
  });
})();
