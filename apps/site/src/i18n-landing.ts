// Copy of the landing page (v0.3, design/v0.3/site/landing.html, approved by the owner).
// {rules}, {recall}, {tp}, {precision}, {fp}, {apps} are filled from src/lib/facts.ts.
// Items marked `v03: true` get an "in 0.3" tag until the recorded CLI is 0.3 or newer.
import type { Lang } from "./i18n";

const en = {
  title: "Lockpick: find the way in before someone else does",
  description:
    "Lockpick reads your code, your database rules and your keys, shows how someone would get in, and fixes it with a re-check. Free and open source, on your machine.",
  in03: "in 0.3",
  soon: "coming soon",
  copy: "Copy",
  copied: "Copied",
  hero: {
    label: "Security scanner for apps built with AI",
    h1a: "Find the way in ", em: "before", h1b: " someone else does.",
    lead: "Lockpick reads your code, your database rules and your keys, shows how someone would get in, and fixes it with a re-check. Free, on your machine.",
    cta: "Download the free app",
    ctaFor: "Download for {os}",
    os: { windows: "Windows", macos: "macOS", linux: "Linux" },
    avail: "Available for Windows · macOS · Linux",
    others: "other systems and the CLI",
    fine: "Open source (AGPL-3.0) · no account and no network during a scan",
  },
  path: {
    aria: "Attack path in the example app",
    head: "examples/next-supabase-vulnerable · attack path",
    sev: "critical",
    stops: [
      { b: "The anon key is in the bundle", s: "Public by design. Any visitor can copy it.", code: "lib/supabase.ts:5" },
      { b: "GET /rest/v1/orders", s: "Straight to the Supabase API, no sign-in.", code: "supabase.co" },
      { b: "orders has no RLS", s: "Break it here and the whole path is gone:", code: "…_init.sql:11" },
      { b: "Reads every order", s: "Every customer's address and order total.", code: "LGPD" },
    ],
    after: "after lockpick fix, re-checked",
  },
  how: {
    ix: "01", label: "How it works",
    h2: "Find it, prove it, fix it. Then keep watch.",
    verbs: [
      { b: "find", p: "{rules} open rules for Supabase, Firebase, Stripe, keys and AI routes." },
      { b: "prove", p: "The attack path, with the file and line of every step.", v03: true },
      { b: "fix", p: "The patch, the re-scan, and only then the write. Or a pull request." },
      { b: "watch", p: "lockpick watch re-checks on every save, including what your agent writes." },
      { b: "certify", p: "A verifiable badge to show the people who buy from you.", soon: "coming · Pro" },
    ],
  },
  ways: {
    ix: "02", label: "Three ways to use it",
    h2: "The same engine in a window, a terminal and your agent.",
    shotAlt: "The Lockpick desktop app, project dashboard: the grade, the score by area, the three things to do now and the attack path",
    desktop: { b: "Desktop", p: "For people who'd rather not open a terminal. Pick a folder or a GitHub repository and fix in one click.", v03: true },
    cli: { b: "CLI", p: "One binary. Run lockpick in the folder and see the grade and what to fix first." },
    cliCaption: "Real output of lockpick {version} on the example app in the repository.",
    agent: { b: "Agent and CI", p: "Claude Code, Cursor and others call Lockpick over MCP before they say “done”. In CI, SARIF into code scanning.", soon: true },
  },
  proof: {
    ix: "03", label: "Numbers you can check",
    h2: "Measured in public, nothing made up.",
    items: [
      { n: "{rules}", p: "open rules, each with test cases" },
      { n: "{recall}%", p: "recall on the synthetic benchmark ({tp} of {tp})" },
      { n: "{precision}%", p: "precision: {fp} false positives, all listed" },
      { n: "0", p: "network connections during a scan" },
    ],
    source: "Source: bench/baseline.json, {apps} public synthetic apps in the repository. It's our own benchmark, built for AI apps; the one on real apps ships before 0.4.",
    vsHead: ["What you already have", "What it does", "Where Lockpick adds"],
    vs: [
      ["Supabase Security Advisor", "Looks at the database: RLS and functions. Free, in the dashboard.", "Code, database, keys, webhooks and AI routes together, with the path and a checked fix."],
      ["Your builder's scan (e.g. Lovable)", "Works inside that platform.", "Any repository: in a terminal, on the desktop, in your agent and in CI."],
      ["Snyk · Semgrep · Aikido · GitGuardian", "Excellent and general, built for security teams.", "Plain language, rules for the stacks AI builders use, LGPD, indie pricing, open and local."],
    ],
  },
  pricing: {
    ix: "04", label: "Pricing",
    h2: "The scanner is free. The cloud is optional.",
    per: "/mo",
    plans: [
      { name: "Free", price: "$0", alt: "forever", cta: "Download", key: false, href: "download",
        items: [{ t: "CLI, desktop and every rule" }, { t: "Fix all, attack paths", v03: true }, { t: "GitHub on desktop: scan and open PRs", v03: true }, { t: "Leaked-key assistant", v03: true }] },
      { name: "Pro", price: "$19", alt: "R$ 59 in Brazil", cta: "Join the waitlist", key: true, href: "waitlist-pro",
        items: [{ t: "A scan on every push, with history and alerts" }, { t: "Fixes as pull requests, re-attacked" }, { t: "Public “Verified by Lockpick” page" }, { t: "Live-site tests", soon: true }] },
      { name: "Team", price: "$79", alt: "R$ 249 in Brazil", cta: "Join the waitlist", key: false, href: "waitlist-team",
        items: [{ t: "Everything in Pro, 20 projects, 5 people" }, { t: "Reports with your brand, per client" }, { t: "Shared dashboard and history" }] },
    ],
    enterprise: "Self-hosted, a commercial license or an SLA?",
    enterpriseCta: "Talk to us",
  },
  final: { h2: "It takes a minute to know the way in.", cta: "Download free" },
};

type Landing = typeof en;

const pt: Landing = {
  title: "Lockpick: ache o caminho antes do invasor",
  description:
    "O Lockpick lê o seu código, o banco e as chaves, mostra por onde alguém entraria e corrige com conferência. Grátis e de código aberto, na sua máquina.",
  in03: "na 0.3",
  soon: "em breve",
  copy: "Copiar",
  copied: "Copiado",
  hero: {
    label: "Scanner de segurança para apps feitos com IA",
    h1a: "Ache o caminho ", em: "antes", h1b: " do invasor.",
    lead: "O Lockpick lê o seu código, o banco e as chaves, mostra por onde alguém entraria e corrige com conferência. De graça, na sua máquina.",
    cta: "Baixar o app grátis",
    ctaFor: "Baixar para {os}",
    os: { windows: "Windows", macos: "macOS", linux: "Linux" },
    avail: "Disponível para Windows · macOS · Linux",
    others: "outros sistemas e a CLI",
    fine: "Código aberto (AGPL-3.0) · sem conta e sem rede durante a varredura",
  },
  path: {
    aria: "Caminho do invasor no app de exemplo",
    head: "examples/next-supabase-vulnerable · caminho do invasor",
    sev: "crítico",
    stops: [
      { b: "A chave anon está no bundle", s: "Pública por design. Qualquer visitante copia.", code: "lib/supabase.ts:5" },
      { b: "GET /rest/v1/orders", s: "Direto na API do Supabase, sem login.", code: "supabase.co" },
      { b: "orders não tem RLS", s: "Quebre aqui e o caminho inteiro some:", code: "…_init.sql:11" },
      { b: "Lê todos os pedidos", s: "Endereço e valor do pedido de cada cliente.", code: "LGPD" },
    ],
    after: "depois do lockpick fix, reconferido",
  },
  how: {
    ix: "01", label: "Como funciona",
    h2: "Acha, prova, corrige. Depois vigia.",
    verbs: [
      { b: "acha", p: "{rules} regras abertas para Supabase, Firebase, Stripe, chaves e rotas de IA." },
      { b: "prova", p: "O caminho do invasor, com o arquivo e a linha de cada passo.", v03: true },
      { b: "corrige", p: "O patch, a nova varredura e só então a gravação. Ou um pull request." },
      { b: "vigia", p: "lockpick watch confere a cada arquivo salvo, inclusive o que o seu agente escreve." },
      { b: "certifica", p: "Um selo verificável para mostrar a quem compra de você.", soon: "em breve · Pro" },
    ],
  },
  ways: {
    ix: "02", label: "Três jeitos de usar",
    h2: "O mesmo motor na janela, no terminal e no seu agente.",
    shotAlt: "O app desktop do Lockpick, painel do projeto: a nota, a nota por área, as três coisas para fazer agora e o caminho do invasor",
    desktop: { b: "Desktop", p: "Para quem prefere não abrir o terminal. Escolha a pasta ou o repositório do GitHub e corrija com um clique.", v03: true },
    cli: { b: "CLI", p: "Um binário. Rode lockpick na pasta e veja a nota e o que corrigir primeiro." },
    cliCaption: "Saída real do lockpick {version} no app de exemplo do repositório.",
    agent: { b: "Agente e CI", p: "Claude Code, Cursor e outros chamam o Lockpick por MCP antes de dizer “pronto”. Na CI, SARIF no code scanning.", soon: true },
  },
  proof: {
    ix: "03", label: "Números que dá para conferir",
    h2: "Medido em público, sem inventar.",
    items: [
      { n: "{rules}", p: "regras abertas, cada uma com casos de teste" },
      { n: "{recall}%", p: "de recall no benchmark sintético ({tp} de {tp})" },
      { n: "{precision}%", p: "de precisão: {fp} falsos positivos, todos listados" },
      { n: "0", p: "conexões de rede durante a varredura" },
    ],
    source: "Fonte: bench/baseline.json, {apps} apps sintéticos públicos no repositório. É um benchmark nosso, feito para apps de IA; o de apps reais sai antes da 0.4.",
    vsHead: ["O que você já tem", "O que faz", "Onde o Lockpick soma"],
    vs: [
      ["Supabase Security Advisor", "Olha o banco: RLS e funções. Grátis, no painel.", "Código, banco, chaves, webhooks e rotas de IA juntos, com o caminho e a correção conferida."],
      ["Scan do construtor (ex.: Lovable)", "Funciona dentro daquela plataforma.", "Qualquer repositório: no terminal, no desktop, no agente e na CI."],
      ["Snyk · Semgrep · Aikido · GitGuardian", "Ótimos e gerais, feitos para times de segurança.", "Linguagem simples, regras da stack de quem faz com IA, LGPD, preço de indie, aberto e local."],
    ],
  },
  pricing: {
    ix: "04", label: "Preços",
    h2: "O scanner é grátis. A nuvem é opcional.",
    per: "/mês",
    plans: [
      { name: "Free", price: "R$ 0", alt: "para sempre", cta: "Baixar", key: false, href: "download",
        items: [{ t: "CLI, desktop e todas as regras" }, { t: "Corrigir tudo, caminho do invasor", v03: true }, { t: "GitHub no desktop: varrer e abrir PR", v03: true }, { t: "Assistente de chave vazada", v03: true }] },
      { name: "Pro", price: "R$ 59", alt: "US$ 19 fora do Brasil", cta: "Entrar na lista", key: true, href: "waitlist-pro",
        items: [{ t: "Varredura a cada push, com histórico e alertas" }, { t: "Correções em pull request, reatacadas" }, { t: "Página pública “Verified by Lockpick”" }, { t: "Teste no site no ar", soon: true }] },
      { name: "Time", price: "R$ 249", alt: "US$ 79 fora do Brasil", cta: "Entrar na lista", key: false, href: "waitlist-team",
        items: [{ t: "Tudo do Pro, 20 projetos, 5 pessoas" }, { t: "Laudo com a sua marca, por cliente" }, { t: "Painel e histórico compartilhados" }] },
    ],
    enterprise: "Instalado na sua infraestrutura, licença comercial ou SLA?",
    enterpriseCta: "Fale com a gente",
  },
  final: { h2: "Leva um minuto para saber por onde entrariam.", cta: "Baixar grátis" },
};

export const landing: Record<Lang, Landing> = { en, pt };
