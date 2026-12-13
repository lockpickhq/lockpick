// Copy of the landing page (v0.3 look, redesigned after the site audit of 2026-12-12).
// {rules}, {recall}, {tp}, {precision}, {fp}, {apps} are filled from src/lib/facts.ts.
// One example on the whole page: the app in examples/next-supabase-vulnerable, the
// one the desktop picture, the attack path and the terminal all come from.
import type { Lang } from "./i18n";

const en = {
  title: "Lockpick: find the way in before someone else does",
  description:
    "Lockpick reads your code, your database rules and your keys, shows how someone would get in, and fixes it with a re-check. Free and open source, on your machine.",
  soon: "coming soon",
  copy: "Copy",
  hero: {
    h1a: "Find the way in ", em: "before", h1b: " someone else does.",
    lead: "Lockpick reads the code, the database and the keys of the app you built with AI, shows how someone would get in and fixes it with a re-check. Free, on your machine.",
    cta: "Download the free app",
    ctaFor: "Download for {os}",
    os: { windows: "Windows", macos: "macOS", linux: "Linux" },
    avail: "Windows · macOS · Linux · open source",
    fine: "No account. Nothing leaves your computer during a scan.",
    others: "Other systems and the CLI",
    shotAlt: "The Lockpick desktop app on the example app: grade F, 28 of 100, the score of each area, the three things to fix first and the attack path",
  },
  how: {
    h2: "Find it, prove it, fix it. Then keep watch.",
    verbs: [
      { b: "Find", p: "{rules} open rules for Supabase, Firebase, Stripe, keys and AI routes.", code: "lockpick scan" },
      { b: "Prove", p: "The attack path, step by step, with the file and line of each one. Like the one on the right." },
      { b: "Fix", p: "The patch, a new scan with it applied, and only then the write. Or a pull request.", code: "lockpick fix" },
      { b: "Watch", p: "Re-checks on every save, including what your agent writes.", code: "lockpick watch" },
      { b: "Certify", p: "A verifiable badge to show the people who buy from you.", soon: true },
    ],
  },
  path: {
    aria: "Attack path in the example app",
    head: "Attack path · example app",
    sev: "critical",
    stops: [
      { b: "Any visitor copies your site's key", s: "The Supabase anon key ships to the browser. That part is normal.", code: "lib/supabase.ts:5" },
      { b: "With it, they ask the database for the orders", s: "Straight to the Supabase API, no sign-in.", code: "GET /rest/v1/orders" },
      { b: "The database answers: the table has no access rule", s: "orders has no Row Level Security. Break the path here: Lockpick writes the SQL.", code: "supabase/migrations/…_init.sql:11" },
      { b: "They read every order", s: "Each customer's address and order total.", code: "personal data · LGPD" },
    ],
    closed: "After lockpick fix: the path is closed, re-checked.",
  },
  ways: {
    h2: "The same engine in a window, a terminal and your agent.",
    desktop: { b: "Desktop", p: "For people who'd rather not open a terminal. Pick a folder or a GitHub repository and fix in one click.", cta: "Download", alt: "The attack path panel of the Lockpick desktop app" },
    cli: { b: "CLI", p: "One binary. Run lockpick scan in the folder and see what to fix first.", cta: "Copy the command" },
    cliCaption: "Real output of lockpick {version} on the example app (one finding of 16).",
    agent: { b: "Agent and CI", p: "Claude Code, Cursor and others call Lockpick over MCP before they say “done”. In CI, SARIF into code scanning.", cta: "Read the docs", soon: true },
  },
  proof: {
    h2: "Don't take our word for it: run the benchmark.",
    items: [
      { n: "{rules}", p: "open rules, each with test cases" },
      { n: "{recall}%", p: "recall on the synthetic benchmark ({tp} of {tp})" },
      { n: "{precision}%", p: "precision: {fp} false positives, all listed" },
      { n: "0", p: "network connections during a scan" },
    ],
    source: "Source: bench/baseline.json, {apps} public synthetic apps in the repository. It's our own benchmark, built for AI apps, so read it before trusting it; the one on real apps ships before 0.4.",
    sourceCta: "Open bench/ on GitHub",
    vsHead: ["What you already have", "What it does", "Where Lockpick adds"],
    vs: [
      ["Supabase Security Advisor", "Looks at the database: RLS and functions. Free, in the dashboard.", "Code, database, keys, webhooks and AI routes together, with the path and a checked fix."],
      ["Your builder's scan (e.g. Lovable)", "Works inside that platform.", "Any repository: in a terminal, on the desktop, in your agent and in CI."],
      ["Snyk · Semgrep · Aikido · GitGuardian", "Excellent and general, built for security teams.", "Plain language, rules for the stacks AI builders use, LGPD, indie pricing, open and local."],
    ],
  },
  pricing: {
    h2: "The scanner is free. The cloud is optional.",
    free: {
      name: "Free", price: "$0", alt: "forever", h: "It's free. Download it.", cta: "Download",
      items: ["CLI, desktop and every rule", "Fix all and the attack path", "GitHub on the desktop: scan and open PRs", "Leaked-key assistant"],
    },
    waitlist: "Waitlist",
    waitlistP: "The paid plans open after launch. One email when they do.",
    per: "/mo",
    plans: [
      { name: "Pro", price: "$19", alt: "R$ 59 in Brazil", href: "waitlist-pro",
        items: ["A scan on every push, with history and alerts", "Fixes as pull requests, re-attacked", "Public “Verified by Lockpick” page"] },
      { name: "Team", price: "$79", alt: "R$ 249 in Brazil", href: "waitlist-team",
        items: ["Everything in Pro, 20 projects, 5 people", "Reports with your brand, per client", "Shared dashboard and history"] },
    ],
    join: "Join the waitlist",
    enterprise: "Self-hosted, a commercial license or an SLA?",
    enterpriseCta: "Talk to us",
  },
  final: { h2: "It takes a minute to know the way in." },
};

type Landing = typeof en;

const pt: Landing = {
  title: "Lockpick: ache o caminho antes do invasor",
  description:
    "O Lockpick lê o seu código, o banco e as chaves, mostra por onde alguém entraria e corrige com conferência. Grátis e de código aberto, na sua máquina.",
  soon: "em breve",
  copy: "Copiar",
  hero: {
    h1a: "Ache o caminho ", em: "antes", h1b: " do invasor.",
    lead: "O Lockpick lê o código, o banco e as chaves do seu app feito com IA, mostra por onde alguém entraria e corrige com conferência. Grátis, na sua máquina.",
    cta: "Baixar o app grátis",
    ctaFor: "Baixar para {os}",
    os: { windows: "Windows", macos: "macOS", linux: "Linux" },
    avail: "Windows · macOS · Linux · código aberto",
    fine: "Sem conta. Nada sai do computador durante a varredura.",
    others: "Outros sistemas e a CLI",
    shotAlt: "O app desktop do Lockpick no app de exemplo: nota F, 28 de 100, a nota de cada área, as três coisas para corrigir primeiro e o caminho do invasor",
  },
  how: {
    h2: "Acha, prova, corrige. Depois vigia.",
    verbs: [
      { b: "Acha", p: "{rules} regras abertas para Supabase, Firebase, Stripe, chaves e rotas de IA.", code: "lockpick scan" },
      { b: "Prova", p: "O caminho do invasor, passo a passo, com o arquivo e a linha de cada um. Como o do lado." },
      { b: "Corrige", p: "O patch, uma nova varredura com ele aplicado e só então a gravação. Ou um pull request.", code: "lockpick fix" },
      { b: "Vigia", p: "Confere a cada arquivo salvo, inclusive o que o seu agente escreve.", code: "lockpick watch" },
      { b: "Certifica", p: "Um selo verificável para mostrar a quem compra de você.", soon: true },
    ],
  },
  path: {
    aria: "Caminho do invasor no app de exemplo",
    head: "Caminho do invasor · app de exemplo",
    sev: "crítico",
    stops: [
      { b: "Qualquer visitante copia a chave do seu site", s: "A chave anon do Supabase vai para o navegador. Até aqui, é normal.", code: "lib/supabase.ts:5" },
      { b: "Com ela, pede ao banco a lista de pedidos", s: "Direto na API do Supabase, sem login.", code: "GET /rest/v1/orders" },
      { b: "O banco entrega: a tabela não tem regra de acesso", s: "Falta o Row Level Security na tabela orders. Quebre o caminho aqui: o Lockpick escreve o SQL.", code: "supabase/migrations/…_init.sql:11" },
      { b: "Lê todos os pedidos", s: "O endereço e o valor do pedido de cada cliente.", code: "dados pessoais · LGPD" },
    ],
    closed: "Depois do lockpick fix: o caminho fechou, reconferido.",
  },
  ways: {
    h2: "O mesmo motor na janela, no terminal e no seu agente.",
    desktop: { b: "Desktop", p: "Para quem prefere não abrir o terminal. Escolha a pasta ou o repositório do GitHub e corrija com um clique.", cta: "Baixar", alt: "O painel do caminho do invasor no app desktop do Lockpick" },
    cli: { b: "CLI", p: "Um binário. Rode lockpick scan na pasta e veja o que corrigir primeiro.", cta: "Copiar o comando" },
    cliCaption: "Saída real do lockpick {version} no app de exemplo (um achado de 16).",
    agent: { b: "Agente e CI", p: "Claude Code, Cursor e outros chamam o Lockpick por MCP antes de dizer “pronto”. Na CI, SARIF no code scanning.", cta: "Ler a doc", soon: true },
  },
  proof: {
    h2: "Não precisa acreditar: rode o benchmark.",
    items: [
      { n: "{rules}", p: "regras abertas, cada uma com casos de teste" },
      { n: "{recall}%", p: "de recall no benchmark sintético ({tp} de {tp})" },
      { n: "{precision}%", p: "de precisão: {fp} falsos positivos, todos listados" },
      { n: "0", p: "conexões de rede durante a varredura" },
    ],
    source: "Fonte: bench/baseline.json, {apps} apps sintéticos públicos no repositório. É um benchmark nosso, feito para apps de IA, então leia antes de confiar; o de apps reais sai antes da 0.4.",
    sourceCta: "Abrir bench/ no GitHub",
    vsHead: ["O que você já tem", "O que faz", "Onde o Lockpick soma"],
    vs: [
      ["Supabase Security Advisor", "Olha o banco: RLS e funções. Grátis, no painel.", "Código, banco, chaves, webhooks e rotas de IA juntos, com o caminho e a correção conferida."],
      ["Scan do construtor (ex.: Lovable)", "Funciona dentro daquela plataforma.", "Qualquer repositório: no terminal, no desktop, no agente e na CI."],
      ["Snyk · Semgrep · Aikido · GitGuardian", "Ótimos e gerais, feitos para times de segurança.", "Linguagem simples, regras da stack de quem faz com IA, LGPD, preço de indie, aberto e local."],
    ],
  },
  pricing: {
    h2: "O scanner é grátis. A nuvem é opcional.",
    free: {
      name: "Free", price: "R$ 0", alt: "para sempre", h: "É grátis. Baixe.", cta: "Baixar",
      items: ["CLI, desktop e todas as regras", "Corrigir tudo e o caminho do invasor", "GitHub no desktop: varrer e abrir PR", "Assistente de chave vazada"],
    },
    waitlist: "Lista de espera",
    waitlistP: "Os planos pagos abrem depois do lançamento. Mandamos um único e-mail quando abrir.",
    per: "/mês",
    plans: [
      { name: "Pro", price: "R$ 59", alt: "US$ 19 fora do Brasil", href: "waitlist-pro",
        items: ["Varredura a cada push, com histórico e alertas", "Correções em pull request, reatacadas", "Página pública “Verified by Lockpick”"] },
      { name: "Time", price: "R$ 249", alt: "US$ 79 fora do Brasil", href: "waitlist-team",
        items: ["Tudo do Pro, 20 projetos, 5 pessoas", "Laudo com a sua marca, por cliente", "Painel e histórico compartilhados"] },
    ],
    join: "Entrar na lista",
    enterprise: "Instalado na sua infraestrutura, licença comercial ou SLA?",
    enterpriseCta: "Fale com a gente",
  },
  final: { h2: "Leva um minuto para saber por onde entrariam." },
};

export const landing: Record<Lang, Landing> = { en, pt };
