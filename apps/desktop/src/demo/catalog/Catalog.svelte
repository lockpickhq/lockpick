<script lang="ts">
  // Dev-only state catalog. See states.ts for the URL contract.
  import { onMount } from "svelte";
  import Logo from "../../components/Logo.svelte";
  import { Icon, iconNames } from "../../components/icons";
  import StatePanel from "./StatePanel.svelte";
  import { groups, screens, stateById, states, type Group, type Lang } from "./states";

  const params = new URLSearchParams(location.search);
  const lang: Lang = params.get("lang") === "en" ? "en" : "pt";
  const theme = params.get("theme") === "light" ? "light" : "dark";
  const bare = params.has("bare");
  const current = stateById(params.get("state"));
  const missing = params.has("state") && !current;
  const L = (pt: string, en: string) => (lang === "pt" ? pt : en);

  document.documentElement.dataset.theme = theme;
  document.documentElement.lang = lang === "pt" ? "pt-BR" : "en";
  document.title = `${current ? current.title[lang] : L("Catálogo de estados", "State catalog")} · Lockpick`;

  const link = (q: Record<string, string | null>) => {
    const p = new URLSearchParams(location.search);
    for (const [k, v] of Object.entries(q)) v === null ? p.delete(k) : p.set(k, v);
    const s = p.toString();
    return "?" + s;
  };

  // Ready marker for screenshots and axe: fonts loaded, first frame painted.
  let ready = $state(false);
  onMount(() => {
    document.fonts.ready.then(() => requestAnimationFrame(() => (ready = true)));
  });

  // ---- contrast, measured from the live custom properties (what the app really paints)
  function parse(c: string): [number, number, number, number] {
    c = c.trim();
    const hex = /^#([0-9a-f]{6})$/i.exec(c);
    if (hex) {
      const n = parseInt(hex[1], 16);
      return [n >> 16, (n >> 8) & 255, n & 255, 1];
    }
    const fn = /^rgba?\(([^)]+)\)$/.exec(c);
    if (fn) {
      const [r, g, b, a = "1"] = fn[1].split(",").map((s) => s.trim());
      return [+r, +g, +b, +a];
    }
    return [0, 0, 0, 1];
  }
  function lum([r, g, b]: number[]) {
    const f = (v: number) => ((v /= 255) <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
    return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b);
  }
  function ratio(a: string, b: string) {
    const [x, y] = [lum(parse(a)), lum(parse(b))];
    return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
  }
  const css = (name: string) => getComputedStyle(document.documentElement).getPropertyValue(`--${name}`).trim();

  const surfaces = ["bg", "bg-1", "bg-2", "bg-3"];
  const inks = ["fg", "fg-2", "fg-3", "ok", "del", "sev-critical", "sev-high", "sev-medium", "sev-low", "sev-info"];
  const lines = ["line", "line-2", "btn-bg", "btn-fg"];
  const terminal = ["t-fg", "t-dim", "t-r", "t-o", "t-y", "t-b", "t-b2", "t-m", "t-g"];
  const severities = ["critical", "high", "medium", "low", "info"] as const;
  const categories = ["data", "secrets", "auth", "payments", "dependencies", "config", "ai-cost", "privacy", "other"] as const;
  const catName: Record<(typeof categories)[number], [string, string]> = {
    data: ["Banco de dados", "Database"],
    secrets: ["Segredos", "Secrets"],
    auth: ["Rotas e login", "Routes and auth"],
    payments: ["Pagamentos", "Payments"],
    dependencies: ["Dependências", "Dependencies"],
    config: ["Configuração", "Configuration"],
    "ai-cost": ["Custo de IA", "AI cost"],
    privacy: ["Privacidade (LGPD)", "Privacy (LGPD)"],
    other: ["Outros", "Other"],
  };
  const sevName: Record<(typeof severities)[number], [string, string]> = {
    critical: ["crítico", "critical"],
    high: ["alto", "high"],
    medium: ["médio", "medium"],
    low: ["baixo", "low"],
    info: ["info", "info"],
  };

  // ---- motion demos
  let replay = $state(0);
  let grade = $state(41);
  function improve() {
    grade = grade >= 90 ? 41 : grade + 23;
    replay++;
  }
  const letter = (n: number) => (n >= 97 ? "A+" : n >= 90 ? "A" : n >= 75 ? "B" : n >= 60 ? "C" : n >= 40 ? "D" : "F");

  const grouped = (Object.keys(groups) as Group[]).map((g) => ({ g, items: states.filter((s) => s.group === g) }));
</script>

<div class="cat" class:bare data-catalog-ready={ready ? "" : undefined}>
  {#if !bare}
    <header class="bar">
      <a class="home" href={link({ state: null, catalog: "" })} aria-label={L("Catálogo", "Catalog")}><Logo height={15} /></a>
      <span class="crumb mono">
        <a href={link({ state: null, catalog: "" })}>{L("catálogo", "catalog")}</a>
        {#if current}<span class="dim">/</span><span>{current.id}</span>{/if}
      </span>
      <span class="grow"></span>
      <nav class="knobs mono" aria-label={L("Tema e idioma", "Theme and language")}>
        <a href={link({ theme: "dark" })} aria-current={theme === "dark" ? "true" : undefined}>{L("escuro", "dark")}</a>
        <a href={link({ theme: "light" })} aria-current={theme === "light" ? "true" : undefined}>{L("claro", "light")}</a>
        <span class="sepv" aria-hidden="true"></span>
        <a href={link({ lang: "pt" })} aria-current={lang === "pt" ? "true" : undefined}>pt</a>
        <a href={link({ lang: "en" })} aria-current={lang === "en" ? "true" : undefined}>en</a>
      </nav>
    </header>
  {/if}

  <main class="stage" class:index={!current}>
    {#if missing}
      <StatePanel icon="warning" tone="warn" code="?state={params.get('state')}" title={L("Estado desconhecido", "Unknown state")} body={L("Esse id não está em states.ts. Volte ao índice e escolha um.", "That id is not in states.ts. Go back to the index and pick one.")}>
        {#snippet actions()}<a class="btn sm" href={link({ state: null, catalog: "" })}>{L("Ver o índice", "See the index")}</a>{/snippet}
      </StatePanel>
    {:else if !current}
      <div class="intro">
        <p class="eyebrow">{L("modo demo · só em desenvolvimento", "demo mode · development only")}</p>
        <h1>{L("Catálogo de estados", "State catalog")}</h1>
        <p class="lead">{L("Cada estado visual do app num endereço próprio, para revisar, capturar e passar no axe um de cada vez. Os valores vêm de packages/tokens.", "Every visual state of the app on its own address, to review, capture and run axe on one at a time. Values come from packages/tokens.")}</p>
      </div>
      <div class="groups">
        {#each grouped as { g, items } (g)}
          <section aria-labelledby="g-{g}">
            <h2 id="g-{g}" class="eyebrow">{groups[g][lang]}</h2>
            <ul>
              {#each items as s (s.id)}
                <li><a class="row" href={link({ state: s.id, catalog: null })}><span>{s.title[lang]}</span><span class="dim mono">{s.id}</span><Icon name="chevron-right" /></a></li>
              {/each}
            </ul>
          </section>
        {/each}
        <section aria-labelledby="g-screens">
          <h2 id="g-screens" class="eyebrow">{L("Telas reais, com o motor gravado", "Real screens, recorded engine")}</h2>
          <ul>
            {#each screens as s (s.query)}
              <li><a class="row" href={"/" + s.query}><span>{s.title[lang]}</span><span class="dim mono">/{s.query}</span><Icon name="chevron-right" /></a></li>
            {/each}
          </ul>
        </section>
      </div>
    {:else}
      {@const id = current.id}
      {#if !bare}<h1 class="stitle">{current.title[lang]}</h1>{/if}

      {#if id === "color"}
        <div class="matrix" role="table" aria-label={L("Contraste do texto em cada superfície", "Text contrast on each surface")}>
          <div class="mrow head" role="row">
            <span role="columnheader">{L("cor", "color")}</span>
            {#each surfaces as s (s)}<span role="columnheader" class="mono">--{s}</span>{/each}
          </div>
          {#each inks as ink (ink)}
            <div class="mrow" role="row">
              <span role="rowheader" class="mono"><i class="sw" style:background="var(--{ink})"></i>--{ink}</span>
              {#each surfaces as s (s)}
                {@const r = ready ? ratio(css(ink), css(s)) : 0}
                <span role="cell" class="cell" style:background="var(--{s})">
                  <b style:color="var(--{ink})">Aa</b>
                  <span class="mono" class:fail={ready && r < 4.5}>{ready ? r.toFixed(2) : "…"}</span>
                </span>
              {/each}
            </div>
          {/each}
        </div>
        <div class="swatches">
          {#each [...surfaces, ...lines] as n (n)}
            <div class="swatch"><i style:background="var(--{n})"></i><span class="mono">--{n}</span><span class="mono dim">{ready ? css(n) : ""}</span></div>
          {/each}
        </div>
        <div class="term">
          {#each terminal as n (n)}
            {@const r = ready ? ratio(css(n), css("t-bg")) : 0}
            <span class="mono" style:color="var(--{n})">--{n} {ready ? r.toFixed(2) : ""}</span>
          {/each}
        </div>
      {:else if id === "type"}
        <div class="type">
          <p class="t6 mono">{L("Achou. Provou. Corrigiu.", "Found. Proved. Fixed.")}</p>
          <p class="t4 mono">{L("Segredo numa variável pública", "Secret in a public variable")}</p>
          <p class="t3 mono">LP-SEC-009 · src/lib/ai.ts:3</p>
          <p class="t2">{L("Qualquer pessoa que abrir o site lê esta chave no código do navegador e usa a sua conta da OpenAI.", "Anyone who opens the site reads this key in the browser code and uses your OpenAI account.")}</p>
          <p class="tb">{L("Corpo do app, 14 px Geist. Lido por quem não programa: frases curtas, sem jargão.", "App body, 14 px Geist. Read by people who do not code: short sentences, no jargon.")}</p>
          <p class="eyebrow">eyebrow · 12 px Geist Mono · +0.02em</p>
          <table class="scale">
            <tbody>
              {#each ["2xs", "xs", "sm", "md", "base", "lg", "xl", "2xl", "3xl", "4xl"] as s (s)}
                <tr><td class="mono dim">--text-{s}</td><td class="mono dim">{ready ? css(`text-${s}`) : ""}</td><td style:font-size="var(--text-{s})">Lockpick 0123456789</td></tr>
              {/each}
            </tbody>
          </table>
        </div>
      {:else if id === "categories"}
        <div class="two">
          <section>
            <h2 class="eyebrow">--lp-sev-&lt;severity&gt;</h2>
            <ul class="list">
              {#each severities as s (s)}
                <li class="sev sev-{s}"><span class="dot"></span><span class="mono" style:color="var(--lp-sev-{s})">{sevName[s][lang === "pt" ? 0 : 1]}</span><span class="mono dim">{s}</span></li>
              {/each}
            </ul>
          </section>
          <section>
            <h2 class="eyebrow">--lp-cat-&lt;category&gt;</h2>
            <ul class="list">
              {#each categories as c, i (c)}
                <li>
                  <span class="catmark" style:background="var(--lp-cat-{c})"></span>
                  <span>{catName[c][lang === "pt" ? 0 : 1]}</span>
                  <span class="mono dim">{c}</span>
                  <span class="grow"></span>
                  <span class="mono score" style:color="var(--lp-cat-{c})">{[12, 58, 77, 91, 100, 64, 88, 40, 100][i]}</span>
                </li>
              {/each}
            </ul>
            <p class="note dim">{L("A cor da categoria só marca e rotula. Gravidade tem cor própria e nunca é trocada pela da categoria.", "Category color only marks and labels. Severity has its own colors and is never replaced by a category's.")}</p>
          </section>
        </div>
      {:else if id === "space"}
        <div class="space">
          {#each ["1", "2", "3", "4", "5", "6", "7", "8"] as s (s)}
            <div class="sp"><span class="mono dim">--space-{s}</span><i style:width="var(--space-{s})"></i><span class="mono dim">{ready ? css(`space-${s}`) : ""}</span></div>
          {/each}
        </div>
        <dl class="kv mono">
          {#each ["control-sm", "control", "control-lg", "icon-sm", "icon", "icon-stroke", "focus-ring", "scrollbar", "titlebar", "duration-instant", "duration-fast", "duration", "duration-slow", "duration-max", "stagger", "stagger-max", "progress-cycle", "ease", "radius-none"] as k (k)}
            <div><dt class="dim">--{k}</dt><dd>{ready ? css(k) : ""}</dd></div>
          {/each}
        </dl>
      {:else if id === "icons"}
        <ul class="icons">
          {#each iconNames as n (n)}
            <li>
              <span class="pair"><Icon name={n} /><Icon name={n} size={20} /></span>
              <span class="mono dim">{n}</span>
            </li>
          {/each}
        </ul>
        <div class="inline">
          <button class="btn sm"><Icon name="fix" />{L("Corrigir", "Fix")}</button>
          <button class="btn ghost sm"><Icon name="rescan" />{L("Varrer de novo", "Scan again")}</button>
          <button class="btn ghost sm"><Icon name="export" />{L("Exportar", "Export")}<Icon name="chevron-down" /></button>
          <button class="btn ghost sm icon-only" aria-label={L("Copiar", "Copy")}><Icon name="copy" /></button>
          <span class="tag ok"><Icon name="check" />{L("corrigido", "fixed")}</span>
          <span class="tag"><Icon name="lock" />{L("só no seu computador", "only on your computer")}</span>
        </div>
      {:else if id === "buttons"}
        <div class="grid-btn">
          {#each [["", L("Primário", "Primary")], ["ghost", L("Secundário", "Secondary")]] as [kind, name] (kind)}
            <p class="eyebrow">{name}</p>
            {#each ["sm", "", "lg"] as size (size)}
              <div class="inline">
                <button class="btn {kind} {size}">{L("Escolher pasta", "Choose folder")}</button>
                <button class="btn {kind} {size}"><Icon name="folder" />{L("Com ícone", "With icon")}</button>
                <button class="btn {kind} {size}" disabled>{L("Desativado", "Disabled")}</button>
                <button class="btn {kind} {size} icon-only" aria-label={L("Configurações", "Settings")}><Icon name="settings" /></button>
                <button class="btn {kind} {size} focus" tabindex="-1">{L("Com foco", "Focused")}</button>
              </div>
            {/each}
          {/each}
        </div>
      {:else if id === "tags"}
        <div class="stack">
          <div class="inline">
            <span class="tag">LP-SEC-009</span>
            <span class="tag">×4 {L("locais", "places")}</span>
            <span class="tag ok"><Icon name="check" />{L("corrigido", "fixed")}</span>
            <span class="tag"><Icon name="fix" />{L("tem correção", "fixable")}</span>
            <span class="tag"><Icon name="proof" />{L("prova", "proof")}</span>
          </div>
          <div class="inline">
            {#each ["J", "K", "/", "Ctrl", "K", "?", "Enter"] as k, i (i)}<kbd>{k}</kbd>{/each}
          </div>
          <ul class="list">
            {#each severities as s (s)}
              <li class="sev sev-{s}"><span class="dot"></span><span class="mono sev">{sevName[s][lang === "pt" ? 0 : 1]}</span><span class="dim">{L("Segredo guardado numa variável pública", "Secret stored in a public variable")}</span></li>
            {/each}
          </ul>
        </div>
      {:else if id === "titlebar-windows" || id === "titlebar-mac"}
        <div class="window">
          <div class="titlebar" class:mac={id === "titlebar-mac"}>
            {#if id === "titlebar-mac"}<span class="lights" aria-hidden="true"><i></i><i></i><i></i></span>{/if}
            <div class="title"><Logo height={13} /><span class="dim">/</span><span>shop</span><span class="dim">{L("laudo", "report")}</span></div>
            {#if id === "titlebar-windows"}
              <button class="wc" aria-label={L("Minimizar", "Minimize")}><Icon name="minimize" /></button>
              <button class="wc" aria-label={L("Maximizar", "Maximize")}><Icon name="maximize" /></button>
              <button class="wc close" aria-label={L("Fechar", "Close")}><Icon name="close" /></button>
            {/if}
          </div>
          <div class="winbody dim">{L("Sem a cor de destaque do sistema: a barra é do app, no tom da marca. Passe o mouse nos controles; Tab chega neles.", "No system accent color: the bar belongs to the app, in the brand's tone. Hover the controls; Tab reaches them.")}</div>
        </div>
        {#if id === "titlebar-windows"}
          <div class="window">
            <div class="titlebar">
              <div class="title"><Logo height={13} /><span class="dim">/</span><span>shop</span></div>
              <button class="wc" aria-label={L("Minimizar", "Minimize")}><Icon name="minimize" /></button>
              <button class="wc" aria-label={L("Restaurar", "Restore")}><Icon name="restore" /></button>
              <button class="wc close hover" aria-label={L("Fechar", "Close")}><Icon name="close" /></button>
            </div>
            <div class="winbody dim">{L("Maximizada, com o fechar em destaque.", "Maximized, close highlighted.")}</div>
          </div>
        {/if}
      {:else if id === "scrollbar"}
        <!-- A scrollable region must take focus so the keyboard can scroll it (axe: scrollable-region-focusable). -->
        <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
        <div class="scrollbox" tabindex="0" role="region" aria-label={L("Lista longa", "Long list")}>
          {#each Array.from({ length: 40 }, (_, i) => i) as i (i)}
            <p class="mono"><span class="dim">{String(i + 1).padStart(2, "0")}</span> src/app/api/route-{i}.ts</p>
          {/each}
        </div>
      {:else if id === "busy"}
        <div class="stack">
          <p class="mono"><span class="spin"></span> {L("Lendo os arquivos…", "Reading files…")}</p>
          <p class="mono dim"><span class="spin"></span> {L("Aplicando a correção…", "Applying the fix…")}</p>
          <button class="btn sm" disabled><span class="spin"></span>{L("Corrigindo", "Fixing")}</button>
          <div class="ph" aria-busy="true" aria-label={L("Carregando o histórico", "Loading history")}>
            <i class="shimmer" style:width="60%"></i><i class="shimmer" style:width="85%"></i><i class="shimmer" style:width="40%"></i>
          </div>
          <p class="note dim">{L("O shimmer só existe enquanto há trabalho de verdade (eventos de progresso do motor, ADR 0001 § 3).", "The shimmer exists only while real work runs (engine progress events, ADR 0001 § 3).")}</p>
        </div>
      {:else if id === "enter"}
        {#key replay}
          <ul class="list findings">
            {#each Array.from({ length: 10 }, (_, i) => i) as i (i)}
              <li class="enter" style:--i={i}><span class="dot sev-{severities[i % 4]}"></span><span>{L("Achado", "Finding")} {i + 1}</span><span class="mono dim">src/lib/file-{i}.ts</span></li>
            {/each}
          </ul>
        {/key}
        <button class="btn ghost sm" onclick={() => replay++}><Icon name="rescan" />{L("Repetir", "Replay")}</button>
      {:else if id === "verified"}
        <div class="two">
          <div class="verified">
            {#key replay}<span class="draw big-check"><Icon name="check" size={20} /></span>{/key}
            <div>
              <p>{L("Corrigido e verificado", "Fixed and verified")}</p>
              <p class="dim mono">LP-SEC-009 · 4 → 0</p>
            </div>
          </div>
          <div class="grade" aria-live="polite">
            {#key grade}<b class="roll mono grade-{letter(grade).replace('+', 'p')}">{letter(grade)}</b><span class="roll mono">{grade}/100</span>{/key}
          </div>
        </div>
        <button class="btn ghost sm" onclick={improve}><Icon name="fix" />{L("Simular correção", "Simulate a fix")}</button>
      {:else if id === "toast"}
        <div class="stack">
          <div class="toast-demo" role="status">{L("Laudo salvo em", "Report saved to")} C:/Users/ana/Downloads/shop-lockpick.html</div>
          <div class="error-demo" role="alert">
            <Icon name="error" />
            <div>
              <p class="etitle">{L("Algo deu errado", "Something went wrong")}</p>
              <p class="sel">{L("O arquivo mudou desde a prévia. Gere a prévia de novo antes de corrigir.", "The file changed since the preview. Preview again before fixing.")}</p>
            </div>
            <button class="btn ghost sm">{L("Fechar", "Dismiss")}</button>
          </div>
        </div>
      {:else if id === "empty-folder"}
        <StatePanel icon="folder" code="0 {L('arquivos', 'files')}" title={L("Essa pasta está vazia", "This folder is empty")} body={L("Não há nada para varrer aqui. Escolha a pasta onde está o código do seu app, a que tem o package.json.", "There is nothing to scan here. Choose the folder with your app's code, the one with package.json.")} detail="C:/Users/ana/Documentos/novo">
          {#snippet actions()}<button class="btn"><Icon name="folder" />{L("Escolher outra pasta", "Choose another folder")}</button>{/snippet}
        </StatePanel>
      {:else if id === "not-project"}
        <StatePanel icon="info" code='status: "empty"' title={L("Não parece um projeto", "This does not look like a project")} body={L("Não achamos package.json, supabase/, firebase.json, .env nem código que as regras leiam. Sem projeto não há nota: preferimos não dizer que está tudo bem.", "We found no package.json, supabase/, firebase.json, .env or code the rules read. No project, no grade: we would rather not say everything is fine.")} detail="C:/Users/ana/Fotos">
          {#snippet actions()}<button class="btn"><Icon name="folder" />{L("Escolher outra pasta", "Choose another folder")}</button><button class="btn ghost">{L("Ver o app de exemplo", "See the example app")}</button>{/snippet}
        </StatePanel>
      {:else if id === "no-permission"}
        <StatePanel icon="lock" tone="warn" code="unreadable" title={L("Sem permissão para ler esta pasta", "No permission to read this folder")} body={L("O sistema não deixou o Lockpick abrir a pasta. Confira se ela é sua ou escolha uma cópia.", "The system did not let Lockpick open the folder. Check that it is yours, or choose a copy.")} detail="/Volumes/Trabalho/cliente-x">
          {#snippet actions()}<button class="btn"><Icon name="rescan" />{L("Tentar de novo", "Try again")}</button><button class="btn ghost">{L("Escolher outra pasta", "Choose another folder")}</button>{/snippet}
        </StatePanel>
      {:else if id === "not-utf8"}
        <StatePanel icon="warning" tone="warn" code="not-utf8" title={L("Arquivo com codificação diferente", "File with a different encoding")} body={L("Varremos o arquivo, mas ele não está em UTF-8. Para não estragar nada, o Lockpick não corrige este arquivo: a correção fica com você.", "We scanned the file, but it is not UTF-8. So nothing gets damaged, Lockpick will not fix this file: the fix is yours to make.")} detail="src/legacy/config.php">
          {#snippet actions()}<button class="btn ghost"><Icon name="report" />{L("Ver como corrigir à mão", "See how to fix by hand")}</button>{/snippet}
        </StatePanel>
      {:else if id === "skipped"}
        <div class="stack">
          <StatePanel icon="info" code="skipped: 3" title={L("3 arquivos ficaram de fora", "3 files were left out")} body={L("A varredura terminou. Estes arquivos não puderam ser lidos e não entram na nota.", "The scan finished. These files could not be read and do not count toward the grade.")} />
          <ul class="list skipped mono">
            <li><span>public/video.mp4</span><span class="grow"></span><span class="tag">too-large</span></li>
            <li><span>node_modules/.cache/x</span><span class="grow"></span><span class="tag">unreadable</span></li>
            <li><span>docs/…/muito-longo.md</span><span class="grow"></span><span class="tag">path-too-long</span></li>
          </ul>
        </div>
      {:else if id === "huge-project"}
        <StatePanel icon="warning" tone="warn" code="24 318 {L('arquivos', 'files')}" title={L("Projeto grande: pode levar um minuto", "Big project: this may take a minute")} body={L("Passa de 20 mil arquivos. Ignoramos node_modules e builds; você pode cancelar a qualquer momento.", "Over 20 thousand files. We skip node_modules and builds; you can cancel at any time.")}>
          {#snippet actions()}<button class="btn">{L("Varrer mesmo assim", "Scan anyway")}</button><button class="btn ghost">{L("Cancelar", "Cancel")}</button>{/snippet}
        </StatePanel>
      {:else if id === "scan-cancelled"}
        <StatePanel icon="close" code="{L('cancelada em', 'cancelled at')} 41%" title={L("Varredura cancelada", "Scan cancelled")} body={L("Nada foi gravado e nenhuma nota foi dada. Quando quiser, varra de novo.", "Nothing was written and no grade was given. Scan again whenever you like.")}>
          {#snippet actions()}<button class="btn"><Icon name="rescan" />{L("Varrer de novo", "Scan again")}</button>{/snippet}
        </StatePanel>
      {:else if id === "scan-failed"}
        <StatePanel icon="error" tone="error" code="walk-error" title={L("A varredura parou no meio", "The scan stopped midway")} body={L("Uma pasta sumiu enquanto líamos. Seu código não foi alterado.", "A folder disappeared while we were reading. Your code was not changed.")} detail="os error 3: src/generated">
          {#snippet actions()}<button class="btn"><Icon name="rescan" />{L("Tentar de novo", "Try again")}</button><button class="btn ghost"><Icon name="copy" />{L("Copiar detalhes", "Copy details")}</button>{/snippet}
        </StatePanel>
      {:else if id === "clean"}
        <StatePanel icon="verified" tone="ok" code="24 {L('regras', 'rules')} · 0 {L('achados', 'findings')}" title={L("Nenhum problema encontrado", "No problems found")} body={L("As 24 regras rodaram e nada apareceu. Isso não prova que o app é seguro: veja o que as regras não cobrem.", "All 24 rules ran and nothing came up. That does not prove the app is safe: see what the rules do not cover.")}>
          {#snippet actions()}<button class="btn ghost"><Icon name="external" />{L("O que não cobrimos", "What we do not cover")}</button>{/snippet}
        </StatePanel>
      {/if}
    {/if}
  </main>
</div>

<style>
  .cat { height: 100%; overflow: auto; background: var(--bg); color: var(--fg); user-select: text; -webkit-user-select: text; }
  a { color: inherit; text-decoration: none; }
  .bar {
    position: sticky; top: 0; z-index: var(--z-sticky); display: flex; align-items: center; gap: var(--space-4);
    height: 44px; padding: 0 var(--space-4); background: var(--bg-1); border-bottom: 1px solid var(--line);
  }
  .home { display: inline-flex; color: var(--fg); }
  .crumb { display: flex; gap: var(--space-2); font-size: var(--text-sm); color: var(--fg-2); }
  .crumb a:hover { color: var(--fg); }
  .grow { flex: 1; }
  .knobs { display: flex; align-items: center; gap: var(--space-1); font-size: var(--text-sm); }
  .knobs a { padding: 6px 8px; color: var(--fg-3); }
  .knobs a:hover { color: var(--fg); }
  .knobs a[aria-current] { color: var(--fg); background: var(--bg-3); }
  .sepv { width: 1px; height: 16px; background: var(--line-2); margin: 0 var(--space-1); }

  .stage { padding: var(--space-7) var(--space-6) var(--space-8); max-width: 1040px; display: flex; flex-direction: column; gap: var(--space-5); align-items: flex-start; }
  .bare .stage { padding: var(--space-6); }
  .intro h1 { font: 400 var(--text-4xl) / var(--leading-tight) var(--mono); letter-spacing: var(--tracking-title); margin-top: var(--space-3); }
  .lead { margin-top: var(--space-3); color: var(--fg-2); max-width: 64ch; }
  .groups { display: grid; grid-template-columns: repeat(auto-fill, minmax(300px, 1fr)); gap: var(--space-6) var(--space-5); width: 100%; margin-top: var(--space-4); }
  .groups ul { margin-top: var(--space-3); border-top: 1px solid var(--line); }
  .row {
    display: flex; align-items: center; gap: var(--space-3); height: 36px; padding: 0 var(--space-2);
    border-bottom: 1px solid var(--line); font-size: var(--text-base); color: var(--fg-2);
    transition: background-color var(--duration-fast) var(--ease), color var(--duration-fast) var(--ease);
  }
  .row > span:first-child { flex: 1; }
  .row .dim { font-size: var(--text-2xs); }
  .row:hover { background: var(--bg-2); color: var(--fg); }
  .stitle { font: 400 var(--text-3xl) / var(--leading-tight) var(--mono); letter-spacing: var(--tracking-title); }

  .matrix { display: grid; border: 1px solid var(--line); width: 100%; }
  .mrow { display: grid; grid-template-columns: 180px repeat(4, minmax(0, 1fr)); border-top: 1px solid var(--line); }
  .mrow.head { border-top: 0; font-size: var(--text-2xs); color: var(--fg-3); }
  .mrow > span { display: flex; align-items: center; gap: var(--space-2); padding: var(--space-2) var(--space-3); font-size: var(--text-sm); }
  .sw { width: 10px; height: 10px; display: inline-block; flex: none; border: 1px solid var(--line-2); }
  .cell { justify-content: space-between; color: var(--fg-2); }
  .cell b { font: 500 var(--text-lg) / 1 var(--sans); }
  .fail { color: var(--sev-critical); font-weight: 600; }
  .swatches { display: flex; flex-wrap: wrap; gap: var(--space-3); }
  .swatch { display: grid; grid-template-columns: 24px auto; column-gap: var(--space-2); font-size: var(--text-2xs); align-items: center; }
  .swatch i { grid-row: span 2; width: 24px; height: 24px; border: 1px solid var(--line-2); }
  .term { display: flex; flex-wrap: wrap; gap: var(--space-2) var(--space-4); padding: var(--space-3) var(--space-4); background: var(--t-bg); border: 1px solid var(--t-line); font-size: var(--text-sm); }

  .type { display: flex; flex-direction: column; gap: var(--space-4); }
  .t6 { font-size: var(--text-6xl); line-height: 1.06; letter-spacing: var(--tracking-display); }
  .t4 { font-size: var(--text-4xl); line-height: var(--leading-tight); letter-spacing: var(--tracking-title); }
  .t3 { font-size: var(--text-lg); color: var(--fg-2); }
  .t2 { font-size: var(--text-2xl); color: var(--fg-2); max-width: 56ch; line-height: var(--leading-loose); }
  .tb { max-width: 60ch; }
  .scale { border-collapse: collapse; }
  .scale td { padding: 6px var(--space-4) 6px 0; border-bottom: 1px solid var(--line); font-size: var(--text-sm); }

  .two { display: grid; grid-template-columns: repeat(auto-fit, minmax(320px, 1fr)); gap: var(--space-6); width: 100%; }
  .two h2 { margin-bottom: var(--space-3); }
  .list { border-top: 1px solid var(--line); width: 100%; }
  .list li { display: flex; align-items: center; gap: var(--space-3); min-height: 36px; padding: 0 var(--space-2); border-bottom: 1px solid var(--line); font-size: var(--text-base); }
  .catmark { width: 3px; height: 16px; flex: none; }
  .score { font-size: var(--text-base); }
  .note { font-size: var(--text-md); margin-top: var(--space-3); max-width: 60ch; }

  .space { display: flex; flex-direction: column; gap: var(--space-2); }
  .sp { display: grid; grid-template-columns: 90px auto 50px; gap: var(--space-3); align-items: center; font-size: var(--text-2xs); }
  .sp i { height: 12px; background: var(--fg-3); display: block; }
  .kv { display: grid; grid-template-columns: repeat(auto-fill, minmax(280px, 1fr)); gap: 0 var(--space-5); width: 100%; font-size: var(--text-sm); }
  .kv div { display: flex; justify-content: space-between; gap: var(--space-3); padding: 6px 0; border-bottom: 1px solid var(--line); }
  .kv dd { margin: 0; }

  .icons { display: grid; grid-template-columns: repeat(auto-fill, minmax(120px, 1fr)); border-top: 1px solid var(--line); border-left: 1px solid var(--line); width: 100%; }
  .icons li { display: flex; flex-direction: column; gap: var(--space-3); padding: var(--space-4) var(--space-3); border-right: 1px solid var(--line); border-bottom: 1px solid var(--line); color: var(--fg); }
  .icons li:hover { background: var(--bg-1); }
  .pair { display: flex; align-items: center; gap: var(--space-4); }
  .icons .dim { font-size: var(--text-2xs); }
  .inline { display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-3); }
  .stack { display: flex; flex-direction: column; gap: var(--space-4); align-items: flex-start; width: 100%; }
  .grid-btn { display: flex; flex-direction: column; gap: var(--space-3); }
  .grid-btn .eyebrow { margin-top: var(--space-3); }
  .focus { outline: var(--focus-ring) solid var(--fg); outline-offset: 2px; }

  .window { width: 100%; max-width: 760px; border: 1px solid var(--line-2); background: var(--bg); box-shadow: var(--shadow); }
  .lights { position: absolute; display: flex; gap: 8px; margin: 12px 0 0 -62px; }
  .lights i { width: 12px; height: 12px; border-radius: 50%; background: var(--line-2); display: block; }
  .titlebar.mac { position: relative; }
  .wc.hover { background: var(--wc-close); color: var(--wc-close-fg); }
  .winbody { padding: var(--space-5); font-size: var(--text-base); min-height: 120px; }

  .scrollbox { width: 420px; height: 260px; overflow: auto; border: 1px solid var(--line); background: var(--bg-1); padding: var(--space-2) var(--space-3); font-size: var(--text-sm); }
  .scrollbox p { white-space: nowrap; line-height: 1.9; }

  .ph { display: flex; flex-direction: column; gap: var(--space-2); width: 420px; padding: var(--space-4); border: 1px solid var(--line); }
  .ph i { display: block; height: 10px; }

  .findings { max-width: 560px; }
  .findings li { font-size: var(--text-base); }

  .verified { display: flex; align-items: center; gap: var(--space-4); padding: var(--space-4); border: 1px solid color-mix(in srgb, var(--ok) 40%, transparent); background: var(--ok-bg); }
  .big-check { width: 40px; height: 40px; display: inline-flex; align-items: center; justify-content: center; background: var(--ok); color: var(--bg); flex: none; }
  .grade { display: flex; align-items: baseline; gap: var(--space-3); overflow: hidden; }
  .grade b { font-size: var(--text-5xl); font-weight: 500; line-height: 1; }
  .grade span { font-size: var(--text-lg); color: var(--fg-2); }
  :global(.grade-Ap), :global(.grade-A) { color: var(--ok); }
  :global(.grade-B) { color: var(--sev-info); }
  :global(.grade-C) { color: var(--sev-medium); }
  :global(.grade-D) { color: var(--sev-high); }
  :global(.grade-F) { color: var(--sev-critical); }

  .toast-demo { padding: 10px 14px; background: var(--btn-bg); color: var(--btn-fg); font: 400 var(--text-md) / var(--leading-snug) var(--mono); box-shadow: var(--shadow-sm); }
  .error-demo {
    display: flex; gap: var(--space-3); align-items: flex-start; max-width: 460px; padding: 14px 16px;
    background: var(--bg-2); border: 1px solid var(--sev-critical); box-shadow: var(--shadow); color: var(--sev-critical);
  }
  .error-demo > div { flex: 1; }
  .etitle { font: 500 var(--text-base) / var(--leading-snug) var(--sans); margin-bottom: 4px; }
  .error-demo p.sel { font-size: var(--text-base); color: var(--fg-2); }
  .skipped li { font-size: var(--text-sm); }
</style>
