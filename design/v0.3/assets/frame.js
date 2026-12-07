// The desktop frame (title bar + sidebar), shared by every desktop prototype.
// <body data-nav="panel" data-project="on"> picks the active item and whether a project
// is open. The page's own content goes in <main class="main">.
(function () {
  const S = (pt, en) => `<span lang="pt-BR">${pt}</span><span lang="en">${en}</span>`;
  const symbol = `<svg class="symbol" viewBox="0 0 24 24" aria-hidden="true"><path fill="currentColor" fill-rule="evenodd" d="M1 0H23V24H1Z M7 4H13V11H17V20H11V13H7Z"/></svg>`;
  const item = (id, href, icon, label, count, hot) =>
    `<a href="${href}" data-id="${id}"><svg data-i="${icon}"></svg>${label}${count ? `<span class="count${hot ? " hot" : ""}">${count}</span>` : ""}</a>`;

  document.addEventListener("DOMContentLoaded", () => {
    const b = document.body;
    const project = b.dataset.project === "on";
    const crumbs = project
      ? `<b>meu-saas</b><span class="sep">/</span><span>github.com/ana/meu-saas</span><span class="sep">·</span><span>main a1b2c3d</span>`
      : `<b>Lockpick</b><span class="sep">/</span>${b.dataset.crumb || S("Início", "Home")}`;

    const titlebar = `
      <header class="titlebar">
        <div class="brand">${symbol}<b>Lockpick</b><span class="tag" style="margin-left:auto">0.3.0</span></div>
        <div class="crumbs">${crumbs}</div>
        <div class="right">
          <span class="palette-hint"><svg data-i="search"></svg>${S("Buscar ou comandar", "Search or run")}<span class="kbd">Ctrl K</span></span>
          <span class="wc"><svg data-i="minimize"></svg></span><span class="wc"><svg data-i="maximize"></svg></span><span class="wc"><svg data-i="close"></svg></span>
        </div>
      </header>`;

    const switcher = project
      ? `<div class="switcher"><span class="grade grade-c md">C</span><div class="who"><b>meu-saas</b><span>~/code/meu-saas</span></div><svg data-i="chevron-down"></svg></div>`
      : `<div class="switcher"><span class="grade md" style="--g:var(--fg-3)">–</span><div class="who"><b>${S("Nenhum projeto", "No project")}</b><span>${S("escolha uma pasta ou repositório", "pick a folder or a repository")}</span></div><svg data-i="chevron-down"></svg></div>`;

    const projectNav = project
      ? `<div class="label">${S("Projeto", "Project")}</div>
         ${item("panel", "project.html", "home", S("Painel", "Overview"))}
         ${item("path", "attack-path.html", "path", S("Caminhos do invasor", "Attack paths"), "3", true)}
         ${item("fix", "fix-all.html", "fix", S("Corrigir tudo", "Fix all"), "7")}
         ${item("findings", "project.html", "report", S("Achados", "Findings"), "24")}
         ${item("history", "project.html", "history", S("Histórico", "History"))}`
      : "";

    const sidebar = `
      <aside class="side" aria-label="${document.documentElement.lang === "en" ? "Navigation" : "Navegação"}">
        ${switcher}
        <nav class="nav">
          ${projectNav}
          <div class="label">Lockpick</div>
          ${item("projects", "home.html", "projects", S("Projetos", "Projects"))}
          ${item("github", "github.html", "repo", "GitHub")}
          ${item("watch", "home.html", "eye", S("Vigiando", "Watching"), "2")}
          ${item("reports", "home.html", "export", S("Laudos", "Reports"))}
          ${item("news", "whats-new.html", "news", S("Novidades", "What's new"))}
          ${item("settings", "home.html", "settings", S("Configurações", "Settings"))}
        </nav>
        <div class="side-foot">
          <div class="row"><span>${S("Plano", "Plan")}</span><b>Free</b></div>
          <div class="row"><span>${S("Base OSV", "OSV base")}</span><span><b>05/12</b> · <a href="#">${S("atualizar", "update")}</a></span></div>
          <div class="row"><span class="netdot">${S("Rede", "Network")}</span><b>${b.dataset.net === "github" ? S("só GitHub", "GitHub only") : S("desligada", "off")}</b></div>
        </div>
      </aside>`;

    const main = document.querySelector("main.main");
    const win = document.createElement("div");
    win.className = "win";
    win.innerHTML = titlebar + `<div class="shell">${sidebar}</div>`;
    win.querySelector(".shell").append(main);
    b.prepend(win);
    const active = win.querySelector(`.nav a[data-id="${b.dataset.nav}"]`);
    if (active) active.setAttribute("aria-current", "page");
  });
})();
