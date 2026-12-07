export type Lang = "en" | "pt";

export const GITHUB = "https://github.com/lockpickhq/lockpick";
export const DOCS = `${GITHUB}#readme`;
export const CONTACT = "hello@getlockpick.com";
export const SITE = "https://getlockpick.com";

// Pages that exist in both languages. The site is built with format "preserve"
// (download.astro -> download.html), and the Worker serves it at /download.
export const paths = {
  home: { en: "/", pt: "/pt/" },
  download: { en: "/download", pt: "/pt/download" },
  waitlist: { en: "/waitlist", pt: "/pt/lista" },
  contact: { en: "/contact", pt: "/pt/contato" },
  privacy: { en: "/privacy", pt: "/privacidade" },
  terms: { en: "/terms", pt: "/termos" },
  refund: { en: "/refunds", pt: "/reembolso" },
} as const;

// Desktop installers. The Release workflow publishes them under these fixed
// names, so /dl/latest/download/<file> (public/_redirects) always works.
export const desktop = {
  windows: [
    { file: "lockpick-desktop-windows-x64-setup.exe", kind: "exe" },
    { file: "lockpick-desktop-windows-x64.msi", kind: "msi" },
  ],
  macos: [{ file: "lockpick-desktop-macos-universal.dmg", kind: "dmg" }],
  linux: [
    { file: "lockpick-desktop-linux-x86_64.AppImage", kind: "appimage" },
    { file: "lockpick-desktop-linux-amd64.deb", kind: "deb" },
    { file: "lockpick-desktop-linux-x86_64.rpm", kind: "rpm" },
  ],
} as const;
export type Os = keyof typeof desktop;
export const dl = (file: string) => `/dl/latest/download/${file}`;

export const install = [
  { id: "npx", label: "npx", cmd: "npx @lockpickhq/cli scan" },
  { id: "curl", label: "macOS / Linux", cmd: "curl -fsSL https://getlockpick.com/install | sh" },
  { id: "ps", label: "Windows", cmd: "irm https://getlockpick.com/install.ps1 | iex" },
  { id: "cargo", label: "cargo", cmd: "cargo install lockpick-cli" },
];

export const categoryOrder = ["supabase", "secrets", "firebase", "payments", "nextjs", "config", "dependencies"] as const;
export type Category = (typeof categoryOrder)[number];


const en = {
  title: "Lockpick: open source security scanner for AI-built apps",
  description:
    "Lockpick finds the holes AI-built apps ship with (leaked keys, Supabase tables without RLS, open Firebase rules, unsigned Stripe webhooks), shows the proof, writes the fix and re-checks it. Runs locally.",
  nav: {
    how: "How it works", rules: "Rules", demo: "Demo", who: "Who it's for", pricing: "Pricing", faq: "FAQ", docs: "Docs", download: "Download",
    other: "PT", otherHref: "/pt/", otherLabel: "Português", theme: "Toggle theme", menu: "Sections",
  },
  skip: "Skip to content",
  hero: {
    eyebrow: "Open source · CLI and desktop app · runs on your machine",
    h1: "The security scanner for apps built with AI",
    sub: "Lockpick reads your project the way an attacker would, shows what someone could actually do with each hole, writes the fix and checks that it closed.",
    copy: "Copy",
    copied: "Copied",
    docs: "Read the docs",
    desktop: "Download the desktop app",
    source: "GitHub",
    status: "v0.2.0 · pre-release · AGPL-3.0",
    quick: "Start in three steps",
    steps: [
      { t: "Install", d: "One binary, or the desktop app. No account, no API key.", cmd: "npx @lockpickhq/cli --version" },
      { t: "Scan your app", d: "Point it at the project folder.", cmd: "lockpick scan ./my-app" },
      { t: "Fix and re-check", d: "Preview the patch, then write it.", cmd: "lockpick fix ./my-app --dry-run" },
    ],
  },
  problem: {
    eyebrow: "01 · The problem",
    h2: "AI writes the app. Nobody checks the doors.",
    lead: "Lovable, Bolt, Cursor and Claude Code ship a working app in an afternoon, often with the database open, the admin key in the browser and payments anyone can fake. These are real files from the example app in the repository, next to what Lockpick reports.",
    code: "Your code",
    report: "Lockpick report",
    cases: [
      { id: "supa", tab: "Supabase table without RLS", file: "supabase/migrations/…_init.sql" },
      { id: "stripe", tab: "Unsigned Stripe webhook", file: "app/api/webhooks/stripe/route.ts" },
      { id: "fb", tab: "Firestore open to everyone", file: "firestore.rules" },
      { id: "jwt", tab: "JWT secret in the code", file: "lib/auth.ts" },
    ],
  },
  how: {
    eyebrow: "02 · How it works",
    h2: "Find, prove, fix, re-check.",
    lead: "Two commands, four steps. Pick a step to see the exact output it produces.",
    steps: [
      { t: "Find", d: "Reads env files, SQL migrations, security rules, route handlers, the built bundle and the lockfile. Nothing is uploaded." },
      { t: "Prove", d: "Shows what an attacker could do with each finding, such as the request to send and the columns it exposes. Never row data." },
      { t: "Fix", d: "lockpick fix writes the patch: an RLS migration, a signed webhook, keys moved to server-only variables." },
      { t: "Re-check", d: "Scans again with the patch applied and shows each finding go to zero. What's still on you is listed in plain words." },
    ],
  },
  rules: {
    eyebrow: "03 · What it finds",
    h2: "24 checks for the stacks AI tools reach for.",
    lead: "Every check is a rule in the repository: a YAML file with a query or a built-in check, plus test cases that must pass. Open one to see what it catches and how to fix it.",
    count: "{n} rules",
    count1: "1 rule",
    autofix: "auto-fix",
    autofixTitle: "lockpick fix can patch this and re-check it",
    why: "What it catches",
    fix: "How to fix",
    before: "Before / after, from lockpick fix",
    sev: { critical: "Critical", high: "High", medium: "Medium", low: "Low" },
    cats: {
      supabase: { name: "Supabase", d: "Tables without Row Level Security, policies that allow everyone, admin keys used in the browser." },
      secrets: { name: "Secrets", d: "API keys, service keys and signing secrets that end up in code, in git or in the browser bundle." },
      firebase: { name: "Firebase", d: "Firestore, Storage and Realtime Database rules left open to anyone." },
      payments: { name: "Payments", d: "Stripe webhooks that accept forged events." },
      nextjs: { name: "API routes", d: "Next.js route handlers and Server Actions that never check who is calling." },
      config: { name: "Deploy config", d: "Files and settings that leak through the deployed site." },
      dependencies: { name: "Dependencies", d: "Packages with known vulnerabilities, checked against OSV advisories." },
    },
  },
  demo: {
    eyebrow: "04 · Demo",
    h2: "One command, the whole report.",
    lead: "A full run on the vulnerable example app, then the fix in dry-run, then the safe version of the same app.",
    tabs: { scan: "lockpick scan", fix: "lockpick fix --dry-run", safe: "after: safe example" },
    caption:
      "Recorded output of lockpick {v} on the example apps in the repository (examples/), captured {d}. The CLI masks keys itself, and proof lists only counts and column names.",
    replay: "Replay",
  },
  who: {
    eyebrow: "05 · Who it's for",
    h2: "For whoever shipped the app.",
    soon: "Coming",
    groups: [
      { t: "Developers", d: "A single binary for your terminal and your CI.", items: [
        { t: "No account, no setup: point it at a folder", s: "" },
        { t: "JSON and SARIF output, --fail-on to gate merges", s: "" },
        { t: "// lockpick-ignore for routes that are public on purpose", s: "" },
      ] },
      { t: "People who don't code", d: "Built for apps made with Lovable, Bolt or v0.", items: [
        { t: "Every finding in plain language: what's wrong and what to do", s: "" },
        { t: "lockpick fix writes the patch and lists what's left for you", s: "" },
        { t: "Desktop app: drop a folder, read the report, fix in one click", s: "" },
      ] },
      { t: "Agencies", d: "Check every client app the same way.", items: [
        { t: "The same rules in every repository's CI", s: "" },
        { t: "Team plan: 20 projects and 5 people", s: "soon" },
        { t: "Reports with your brand", s: "soon" },
      ] },
    ],
  },
  oss: {
    eyebrow: "06 · Open source and privacy",
    h2: "Read every line that touches your code.",
    ossT: "Open source",
    p1: "The engine, the CLI and every rule are AGPL-3.0. SDKs and the CI action are MIT. Anyone who sells Lockpick as a service has to publish their changes too.",
    p2: "Rules are YAML with tree-sitter queries and test cases, so adding one for your stack is a pull request.",
    star: "Star on GitHub",
    contribute: "Contribute a rule",
    privT: "Private by design",
    priv: [
      "Runs on your machine. Your code, findings and reports never leave it.",
      "No telemetry, no account, no network calls during a scan.",
      "Keys are masked in every report: eyJhbGciOi…lYWw.",
      "Proof shows counts and column names, never the data in your rows.",
      "The cloud (Pro) is opt-in, for watching deploys and keeping the history.",
    ],
    ruleFile: "crates/engine/rules/LP-SEC-008.yaml",
  },
  agents: {
    eyebrow: "07 · For agents and CI",
    h2: "Make “done” mean “checked”.",
    lead: "Run Lockpick in CI, or let your coding agent call it before it says the work is finished.",
    items: [
      { t: "GitHub code scanning", d: "SARIF 2.1.0 goes straight into code scanning. --fail-on sets which severity breaks the build.", status: "" },
      { t: "JSON for any tool", d: "Findings, evidence and fixes in a stable shape that scripts and agents can parse.", status: "" },
      { t: "MCP server", d: "Claude Code, Cursor and other MCP clients run the scan and read the report themselves.", status: "In development" },
    ],
  },
  pricing: {
    eyebrow: "08 · Pricing",
    h2: "The scanner is free. The cloud is optional.",
    lead: "Paid plans add watching every deploy, opening fixes as pull requests and a public trust page.",
    note: "Paid plans open after launch. Join the waitlist and we'll send one email when they do. Prices exclude taxes.",
    privacy: "How we handle your data",
    plans: [
      { name: "Free", price: "$0", alt: "", per: "", cta: "Install", href: paths.download.en, items: ["CLI and desktop app", "Unlimited local scans", "All open source rules", "lockpick fix with re-check", "JSON and SARIF output"] },
      { name: "Pro", price: "$19", alt: "R$ 59 in Brazil", per: "/mo", cta: "Join the waitlist", href: `${paths.waitlist.en}?plan=pro`, items: ["Everything in Free", "Scan on every deploy", "Fixes opened as pull requests and re-attacked", "Leaked-key assistant", "Public “Verified by Lockpick” page", "Coming soon: tests against your live site, with proof of ownership"] },
      { name: "Team", price: "$79", alt: "R$ 249 in Brazil", per: "/mo", cta: "Join the waitlist", href: `${paths.waitlist.en}?plan=team`, items: ["Everything in Pro", "20 projects, 5 people", "Reports with your brand", "Shared dashboard and history", "Yearly: 2 months free"] },
      { name: "Enterprise", price: "Custom", alt: "", per: "", cta: "Contact us", href: paths.contact.en, items: ["Self-hosted", "Commercial license", "SSO and audit log", "Support with an SLA"] },
    ],
  },
  faq: {
    eyebrow: "09 · FAQ",
    h2: "Questions.",
    items: [
      { q: "Is it free?", a: "Yes. The CLI, the desktop app and every rule are free and open source, with unlimited local scans. Only the optional cloud features (Pro, Team) are paid." },
      { q: "How do I get the desktop app?", a: "Download the installer for Windows, macOS or Linux from getlockpick.com/download. It's the same engine as the CLI, in a window: drop a folder, read the report, fix and re-check. No terminal needed." },
      { q: "Does my code leave my machine?", a: "No. A scan reads files on disk and prints a report. There's no account, no telemetry and no upload. The cloud features are opt-in and come later." },
      { q: "Which stacks does it understand?", a: "Today: Next.js, Vite, Supabase, Firebase, Stripe, the common AI and cloud API keys, and npm, pnpm, yarn and bun lockfiles. Each check is a rule you can read in crates/engine/rules." },
      { q: "Does a clean report mean my app is secure?", a: "No. Lockpick is an automated check for common holes. It catches the mistakes that cause most leaks in AI-built apps, but it doesn't prove that an app is secure." },
      { q: "Will lockpick fix change my code without asking?", a: "No. It shows the diff and the re-scan result first and asks before writing (outside a terminal it needs --yes). The original files are saved in .lockpick/backups/, and lockpick fix --undo puts them back. With --dry-run it writes nothing. It never rotates keys or touches your live database for you, and it tells you which of those steps are still yours." },
      { q: "How is it different from gitleaks or Semgrep?", a: "Those are excellent general tools. Lockpick is narrower: it targets the mistakes AI app builders make (RLS, open rules, browser-exposed keys, unsigned webhooks), shows the proof in plain language and writes verified fixes." },
      { q: "Why AGPL?", a: "It keeps the scanner open for everyone and stops a closed clone from running it as a service. SDKs and the CI action are MIT so you can embed them anywhere." },
    ],
  },
  footer: {
    product: "Product", oss: "Open source", security: "Security policy", company: "Lockpick", brand: "Brand", contact: "Contact", privacy: "Privacy", terms: "Terms", refund: "Refunds",
    disclaimer: "Lockpick is an automated check of common holes. It does not prove that an app is secure.",
  },
};

type Dict = typeof en;

const pt: Dict = {
  title: "Lockpick: scanner de segurança open source para apps feitos com IA",
  description:
    "O Lockpick acha as falhas com que apps feitos com IA vão ao ar (chaves vazadas, tabelas do Supabase sem RLS, regras do Firebase abertas, webhooks do Stripe sem assinatura), mostra a prova, escreve a correção e confere de novo. Roda na sua máquina.",
  nav: {
    how: "Como funciona", rules: "Regras", demo: "Demo", who: "Para quem", pricing: "Preços", faq: "Dúvidas", docs: "Docs", download: "Baixar",
    other: "EN", otherHref: "/", otherLabel: "English", theme: "Alternar tema", menu: "Seções",
  },
  skip: "Pular para o conteúdo",
  hero: {
    eyebrow: "Open source · CLI e app desktop · roda na sua máquina",
    h1: "O scanner de segurança para apps feitos com IA",
    sub: "O Lockpick lê o seu projeto como um invasor leria, mostra o que alguém conseguiria fazer com cada falha, escreve a correção e confere que ela fechou.",
    copy: "Copiar",
    copied: "Copiado",
    docs: "Ler a documentação",
    desktop: "Baixar o app desktop",
    source: "GitHub",
    status: "v0.2.0 · pré-lançamento · AGPL-3.0",
    quick: "Comece em três passos",
    steps: [
      { t: "Instale", d: "Um binário só, ou o app desktop. Sem conta, sem chave de API.", cmd: "npx @lockpickhq/cli --version" },
      { t: "Varra o seu app", d: "Aponte para a pasta do projeto.", cmd: "lockpick scan ./meu-app" },
      { t: "Corrija e confira", d: "Veja o patch antes e depois grave.", cmd: "lockpick fix ./meu-app --dry-run" },
    ],
  },
  problem: {
    eyebrow: "01 · O problema",
    h2: "A IA escreve o app. Ninguém confere as portas.",
    lead: "Lovable, Bolt, Cursor e Claude Code entregam um app funcionando numa tarde, muitas vezes com o banco aberto, a chave de admin no navegador e pagamentos que qualquer um consegue forjar. Estes são arquivos reais do app de exemplo do repositório, ao lado do que o Lockpick diz deles.",
    code: "Seu código",
    report: "Laudo do Lockpick",
    cases: [
      { id: "supa", tab: "Tabela do Supabase sem RLS", file: "supabase/migrations/…_init.sql" },
      { id: "stripe", tab: "Webhook do Stripe sem assinatura", file: "app/api/webhooks/stripe/route.ts" },
      { id: "fb", tab: "Firestore aberto para todos", file: "firestore.rules" },
      { id: "jwt", tab: "Segredo de JWT no código", file: "lib/auth.ts" },
    ],
  },
  how: {
    eyebrow: "02 · Como funciona",
    h2: "Acha, prova, corrige, reconfere.",
    lead: "Dois comandos, quatro passos. Escolha um passo para ver a saída exata que ele gera.",
    steps: [
      { t: "Acha", d: "Lê arquivos .env, migrações SQL, regras de segurança, rotas, o bundle gerado e o lockfile. Nada é enviado." },
      { t: "Prova", d: "Mostra o que um invasor faria com cada achado, como a requisição a enviar e as colunas expostas. Nunca os dados." },
      { t: "Corrige", d: "O lockpick fix escreve o patch: migração com RLS, webhook assinado, chaves movidas para variáveis só do servidor." },
      { t: "Reconfere", d: "Varre de novo com o patch aplicado e mostra cada achado indo a zero. O que ainda é com você vem em linguagem simples." },
    ],
  },
  rules: {
    eyebrow: "03 · O que ele encontra",
    h2: "24 checagens para as stacks que as ferramentas de IA usam.",
    lead: "Cada checagem é uma regra no repositório: um arquivo YAML com uma consulta ou uma checagem embutida, mais casos de teste que precisam passar. Abra uma para ver o que ela pega e como corrigir.",
    count: "{n} regras",
    count1: "1 regra",
    autofix: "corrige sozinho",
    autofixTitle: "o lockpick fix corrige e confere de novo",
    why: "O que ela pega",
    fix: "Como corrigir",
    before: "Antes / depois, pelo lockpick fix",
    sev: { critical: "Crítica", high: "Alta", medium: "Média", low: "Baixa" },
    cats: {
      supabase: { name: "Supabase", d: "Tabelas sem Row Level Security, policies que liberam geral, chave de admin usada no navegador." },
      secrets: { name: "Segredos", d: "Chaves de API, chaves de serviço e segredos de assinatura que vão parar no código, no git ou no bundle do navegador." },
      firebase: { name: "Firebase", d: "Regras do Firestore, do Storage e do Realtime Database abertas para qualquer um." },
      payments: { name: "Pagamentos", d: "Webhooks do Stripe que aceitam eventos forjados." },
      nextjs: { name: "Rotas de API", d: "Rotas e Server Actions do Next.js que nunca conferem quem está chamando." },
      config: { name: "Config. do deploy", d: "Arquivos e configurações que vazam pelo site publicado." },
      dependencies: { name: "Dependências", d: "Pacotes com vulnerabilidades conhecidas, checados contra os alertas do OSV." },
    },
  },
  demo: {
    eyebrow: "04 · Demo",
    h2: "Um comando, o laudo inteiro.",
    lead: "Uma execução completa no app de exemplo vulnerável, depois a correção em modo de teste, depois a versão segura do mesmo app.",
    tabs: { scan: "lockpick scan", fix: "lockpick fix --dry-run", safe: "depois: exemplo seguro" },
    caption:
      "Saída gravada do lockpick {v} nos apps de exemplo do repositório (examples/), capturada em {d}. A própria CLI mascara as chaves, e a prova mostra só contagens e nomes de colunas.",
    replay: "Repetir",
  },
  who: {
    eyebrow: "05 · Para quem",
    h2: "Para quem colocou o app no ar.",
    soon: "Em breve",
    groups: [
      { t: "Devs", d: "Um binário para o seu terminal e a sua CI.", items: [
        { t: "Sem conta e sem configuração: aponte para uma pasta", s: "" },
        { t: "Saída JSON e SARIF, --fail-on para barrar o merge", s: "" },
        { t: "// lockpick-ignore para rotas públicas de propósito", s: "" },
      ] },
      { t: "Quem não programa", d: "Feito para apps criados no Lovable, Bolt ou v0.", items: [
        { t: "Cada achado em linguagem simples: o que está errado e o que fazer", s: "" },
        { t: "O lockpick fix escreve o patch e lista o que falta você fazer", s: "" },
        { t: "App desktop: arraste a pasta, leia o laudo, corrija em um clique", s: "" },
      ] },
      { t: "Agências", d: "Confira todo app de cliente do mesmo jeito.", items: [
        { t: "As mesmas regras na CI de todos os repositórios", s: "" },
        { t: "Plano Team: 20 projetos e 5 pessoas", s: "soon" },
        { t: "Laudos com a sua marca", s: "soon" },
      ] },
    ],
  },
  oss: {
    eyebrow: "06 · Open source e privacidade",
    h2: "Leia cada linha que toca o seu código.",
    ossT: "Open source",
    p1: "O motor, a CLI e todas as regras são AGPL-3.0. SDKs e a ação de CI são MIT. Quem vender o Lockpick como serviço também precisa publicar as mudanças.",
    p2: "As regras são YAML com consultas tree-sitter e casos de teste. Criar uma para a sua stack é um pull request.",
    star: "Estrela no GitHub",
    contribute: "Contribuir com uma regra",
    privT: "Privado desde o início",
    priv: [
      "Roda na sua máquina. Código, achados e laudos nunca saem dela.",
      "Sem telemetria, sem conta e sem acesso à rede durante a varredura.",
      "As chaves aparecem mascaradas em todo laudo: eyJhbGciOi…lYWw.",
      "A prova mostra contagens e nomes de colunas, nunca os dados das linhas.",
      "A nuvem (Pro) é opcional, para vigiar deploys e guardar o histórico.",
    ],
    ruleFile: "crates/engine/rules/LP-SEC-008.yaml",
  },
  agents: {
    eyebrow: "07 · Para agentes e CI",
    h2: "Faça “pronto” significar “conferido”.",
    lead: "Rode o Lockpick na CI, ou deixe o seu agente de código chamá-lo antes de dizer que terminou.",
    items: [
      { t: "Code scanning do GitHub", d: "O SARIF 2.1.0 vai direto para o code scanning. O --fail-on define a partir de qual gravidade o build quebra.", status: "" },
      { t: "JSON para qualquer ferramenta", d: "Achados, provas e correções num formato estável, fácil de ler por scripts e agentes.", status: "" },
      { t: "Servidor MCP", d: "Claude Code, Cursor e outros clientes MCP rodam a varredura e leem o laudo sozinhos.", status: "Em desenvolvimento" },
    ],
  },
  pricing: {
    eyebrow: "08 · Preços",
    h2: "O scanner é grátis. A nuvem é opcional.",
    lead: "Os planos pagos acrescentam vigiar cada deploy, abrir as correções como pull request e uma página pública de confiança.",
    note: "Os planos pagos abrem depois do lançamento. Entre na lista e mandamos um único e-mail quando abrir. Preços sem impostos.",
    privacy: "Como tratamos os seus dados",
    plans: [
      { name: "Free", price: "R$ 0", alt: "", per: "", cta: "Instalar", href: paths.download.pt, items: ["CLI e app desktop", "Varreduras locais ilimitadas", "Todas as regras open source", "lockpick fix com reconferência", "Saída JSON e SARIF"] },
      { name: "Pro", price: "R$ 59", alt: "US$ 19 fora do Brasil", per: "/mês", cta: "Entrar na lista", href: `${paths.waitlist.pt}?plan=pro`, items: ["Tudo do Free", "Varredura a cada deploy", "Correções em pull request, reatacadas", "Assistente de chave vazada", "Página pública “Verified by Lockpick”", "Em breve: testes no site no ar, com prova de posse"] },
      { name: "Team", price: "R$ 249", alt: "US$ 79 fora do Brasil", per: "/mês", cta: "Entrar na lista", href: `${paths.waitlist.pt}?plan=team`, items: ["Tudo do Pro", "20 projetos, 5 pessoas", "Laudo com a sua marca", "Painel e histórico compartilhados", "Anual: 2 meses grátis"] },
      { name: "Enterprise", price: "Sob consulta", alt: "", per: "", cta: "Falar com a gente", href: paths.contact.pt, items: ["Instalado na sua infraestrutura", "Licença comercial", "SSO e log de auditoria", "Suporte com SLA"] },
    ],
  },
  faq: {
    eyebrow: "09 · Dúvidas",
    h2: "Perguntas.",
    items: [
      { q: "É grátis?", a: "Sim. A CLI, o app desktop e todas as regras são grátis e open source, com varreduras locais ilimitadas. Só os recursos opcionais de nuvem (Pro, Team) são pagos." },
      { q: "Como eu consigo o app desktop?", a: "Baixe o instalador para Windows, macOS ou Linux em getlockpick.com/pt/download. É o mesmo motor da CLI, numa janela: arraste a pasta, leia o laudo, corrija e confira de novo. Não precisa de terminal." },
      { q: "O meu código sai da minha máquina?", a: "Não. A varredura lê arquivos do disco e imprime um laudo. Não tem conta, telemetria nem upload. Os recursos de nuvem são opcionais e vêm depois." },
      { q: "Quais stacks ele entende?", a: "Hoje: Next.js, Vite, Supabase, Firebase, Stripe, as chaves de API de IA e de nuvem mais comuns, e lockfiles de npm, pnpm, yarn e bun. Cada checagem é uma regra que você pode ler em crates/engine/rules." },
      { q: "Laudo limpo quer dizer que o app é seguro?", a: "Não. O Lockpick é uma checagem automática das falhas comuns. Ele pega os erros por trás da maioria dos vazamentos em apps feitos com IA, mas não prova que um app é seguro." },
      { q: "O lockpick fix muda o meu código sem perguntar?", a: "Não. Ele mostra antes o diff e o resultado da nova varredura e pergunta antes de gravar (fora de um terminal, exige --yes). Os arquivos originais ficam em .lockpick/backups/, e lockpick fix --undo os coloca de volta. Com --dry-run ele não grava nada. Ele nunca troca chaves nem mexe no seu banco no ar por você, e avisa quais desses passos ainda são seus." },
      { q: "Qual a diferença para o gitleaks ou o Semgrep?", a: "São ótimas ferramentas gerais. O Lockpick é mais focado: mira nos erros de quem cria apps com IA (RLS, regras abertas, chaves expostas no navegador, webhooks sem assinatura), mostra a prova em linguagem simples e escreve correções verificadas." },
      { q: "Por que AGPL?", a: "Ela mantém o scanner aberto para todo mundo e impede que um clone fechado o ofereça como serviço. SDKs e a ação de CI são MIT, para você embutir onde quiser." },
    ],
  },
  footer: {
    product: "Produto", oss: "Open source", security: "Política de segurança", company: "Lockpick", brand: "Marca", contact: "Contato", privacy: "Privacidade", terms: "Termos", refund: "Reembolso",
    disclaimer: "O Lockpick é uma checagem automática das falhas comuns. Ele não prova que um app é seguro.",
  },
};

export const dict = { en, pt };
