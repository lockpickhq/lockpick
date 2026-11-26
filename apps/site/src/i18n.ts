export type Lang = "en" | "pt";

export const GITHUB = "https://github.com/lockpickhq/lockpick";
export const DOCS = `${GITHUB}#readme`;
export const CONTACT = "hello@getlockpick.com";
export const SITE = "https://getlockpick.com";

export const install = [
  { id: "npx", label: "npx", cmd: "npx lockpick scan" },
  { id: "curl", label: "curl", cmd: "curl -fsSL https://getlockpick.com/install | sh" },
  { id: "cargo", label: "cargo", cmd: `cargo install --git ${GITHUB} lockpick` },
];

const waitlist = (plan: string) => `mailto:${CONTACT}?subject=${encodeURIComponent(`Lockpick ${plan} waitlist`)}`;

const en = {
  htmlLang: "en",
  title: "Lockpick: open source security scanner for AI-built apps",
  description:
    "Lockpick finds the holes AI-built apps ship with (leaked keys, Supabase tables without RLS, open Firebase rules, unsigned Stripe webhooks), shows the proof, writes the fix and re-checks it. Runs locally.",
  nav: { docs: "Docs", rules: "Rules", pricing: "Pricing", agents: "Agents", github: "GitHub", other: "PT", otherHref: "/pt/", otherLabel: "Português", theme: "Toggle theme" },
  skip: "Skip to content",
  hero: {
    h1: "The open source security scanner for AI-built apps",
    sub: "Lockpick finds the holes that AI-built apps ship with: leaked keys, Supabase tables without RLS, open Firebase rules, unsigned Stripe webhooks. It shows the proof, writes the fix and re-checks it. It runs on your machine, and your code never leaves it.",
    copy: "Copy",
    copied: "Copied",
    docs: "Read the docs",
    source: "Source on GitHub",
    status: "v0.1.0 · pre-release · AGPL-3.0",
  },
  term: {
    tabs: { scan: "lockpick scan", fix: "lockpick fix --dry-run", safe: "after: safe example" },
    caption:
      "Recorded output of lockpick {v} on the example apps in the repository (examples/), captured {d}. The CLI masks keys itself, and proof lists only counts and column names, never row data.",
    replay: "Replay",
  },
  finds: {
    label: "What it finds",
    lead: "The mistakes that turn a weekend app into a data leak. Each check is a rule: one YAML file with a tree-sitter query or a built-in check, plus tests that must pass.",
    cases: [
      { id: "supa", tab: "Supabase · RLS off", file: "supabase/migrations/…_init.sql" },
      { id: "stripe", tab: "Stripe · unsigned webhook", file: "app/api/webhooks/stripe/route.ts" },
      { id: "fb", tab: "Firebase · open rules", file: "firestore.rules" },
      { id: "jwt", tab: "Secrets · JWT in code", file: "lib/auth.ts" },
    ],
    code: "Your code",
    report: "Lockpick report",
    rulesTitle: "{n} rules in v0.1",
    autofix: "fix",
    autofixTitle: "lockpick fix can patch this and re-check it",
    sev: { critical: "critical", high: "high", medium: "medium", low: "low" },
  },
  how: {
    label: "How it works",
    lead: "Four steps, two commands. Every line below is cut from the same recorded run.",
    steps: [
      { n: "01", t: "Find", d: "Reads your project the way an attacker would: env files, SQL migrations, rules files, route handlers, the built bundle and the lockfile. Nothing is uploaded." },
      { n: "02", t: "Prove", d: "Shows what someone could actually do with each finding, such as the curl command and the columns it would expose. No vague “risk score”." },
      { n: "03", t: "Fix", d: "lockpick fix writes the patch: a migration that enables RLS, a webhook that verifies signatures, keys moved to server-only variables." },
      { n: "04", t: "Re-check", d: "Re-scans with the patch applied and shows each finding going to zero. Whatever is still on you (rotating a key, deploying a migration) gets listed in plain words." },
    ],
  },
  oss: {
    label: "Open source",
    p1: "The engine, the CLI and every rule are AGPL-3.0. SDKs and the CI action are MIT. You can read exactly what runs on your code, and anyone who sells it as a service has to share their changes too.",
    p2: "Rules are plain YAML with tree-sitter queries and test cases, so adding one for your stack is a pull request.",
    local: "Local-first: no code, findings or telemetry leave your machine.",
    star: "Star on GitHub",
    contribute: "Contribute a rule",
    license: "License",
    ruleFile: "crates/engine/rules/LP-SEC-008.yaml",
  },
  agents: {
    label: "For agents",
    lead: "Make “done” mean “checked”. Run Lockpick in CI or let your coding agent call it before it ships.",
    items: [
      { t: "CI and code scanning", d: "SARIF 2.1.0 output goes straight into GitHub code scanning. The --fail-on flag sets which severity breaks the build.", status: "" },
      { t: "JSON for any tool", d: "lockpick scan --json gives findings, evidence and fixes in a stable shape that scripts and agents can parse.", status: "" },
      { t: "MCP server", d: "Claude Code, Cursor and other MCP clients can run the scan and read the report before they say “done”.", status: "In development" },
    ],
  },
  pricing: {
    label: "Pricing",
    lead: "The scanner is free forever. Paid plans add the cloud: watching every deploy, testing the live site and opening fixes as pull requests.",
    note: "Paid plans open after launch. Join the waitlist and we'll email you once. Prices exclude taxes.",
    month: "/mo",
    plans: [
      { name: "Free", price: "$0", alt: "", per: "", cta: "Install", href: "#install", items: ["CLI and desktop app", "Unlimited local scans", "All open source rules", "lockpick fix with re-check", "JSON and SARIF output"] },
      { name: "Pro", price: "$19", alt: "R$ 59 in Brazil", per: "/mo", cta: "Join the waitlist", href: waitlist("Pro"), items: ["Everything in Free", "Scan on every deploy", "Tests against your live site, with proof of ownership", "Fixes opened as pull requests and re-attacked", "Leaked-key assistant", "Public “Verified by Lockpick” page"] },
      { name: "Team", price: "$79", alt: "R$ 249 in Brazil", per: "/mo", cta: "Join the waitlist", href: waitlist("Team"), items: ["Everything in Pro", "20 projects, 5 people", "Reports with your brand", "Shared dashboard and history", "Yearly billing: 2 months free"] },
      { name: "Enterprise", price: "Custom", alt: "", per: "", cta: "Contact us", href: `mailto:${CONTACT}?subject=Lockpick%20Enterprise`, items: ["Self-hosted", "Commercial license", "SSO and audit log", "Support with an SLA"] },
    ],
  },
  footer: {
    product: "Product",
    install: "Install",
    oss: "Open source",
    security: "Security policy",
    company: "Lockpick",
    brand: "Brand and logos",
    contact: "Contact",
    disclaimer: "Lockpick is an automated check of common holes. It does not prove that an app is secure.",
  },
};

type Dict = typeof en;

const pt: Dict = {
  htmlLang: "pt-BR",
  title: "Lockpick: scanner de segurança open source para apps feitos com IA",
  description:
    "O Lockpick acha as falhas com que apps feitos com IA vão ao ar (chaves vazadas, tabelas do Supabase sem RLS, regras do Firebase abertas, webhooks do Stripe sem assinatura), mostra a prova, escreve a correção e confere de novo. Roda na sua máquina.",
  nav: { docs: "Docs", rules: "Regras", pricing: "Preços", agents: "Agentes", github: "GitHub", other: "EN", otherHref: "/", otherLabel: "English", theme: "Alternar tema" },
  skip: "Pular para o conteúdo",
  hero: {
    h1: "O scanner de segurança open source para apps feitos com IA",
    sub: "O Lockpick acha as falhas com que apps feitos com IA vão ao ar: chaves vazadas, tabelas do Supabase sem RLS, regras do Firebase abertas, webhooks do Stripe sem assinatura. Mostra a prova, escreve a correção e confere de novo. Roda na sua máquina, e o seu código nunca sai dela.",
    copy: "Copiar",
    copied: "Copiado",
    docs: "Ler a documentação",
    source: "Código no GitHub",
    status: "v0.1.0 · pré-lançamento · AGPL-3.0",
  },
  term: {
    tabs: { scan: "lockpick scan", fix: "lockpick fix --dry-run", safe: "depois: exemplo seguro" },
    caption:
      "Saída gravada do lockpick {v} nos apps de exemplo do repositório (examples/), capturada em {d}. A própria CLI mascara as chaves, e a prova mostra só contagens e nomes de colunas, nunca dados das linhas.",
    replay: "Repetir",
  },
  finds: {
    label: "O que ele acha",
    lead: "Os erros que transformam um app de fim de semana em vazamento de dados. Cada checagem é uma regra: um arquivo YAML com uma consulta tree-sitter ou uma checagem embutida, mais testes que precisam passar.",
    cases: [
      { id: "supa", tab: "Supabase · RLS desligado", file: "supabase/migrations/…_init.sql" },
      { id: "stripe", tab: "Stripe · webhook sem assinatura", file: "app/api/webhooks/stripe/route.ts" },
      { id: "fb", tab: "Firebase · regras abertas", file: "firestore.rules" },
      { id: "jwt", tab: "Segredos · JWT no código", file: "lib/auth.ts" },
    ],
    code: "Seu código",
    report: "Laudo do Lockpick",
    rulesTitle: "{n} regras na v0.1",
    autofix: "fix",
    autofixTitle: "o lockpick fix corrige e confere de novo",
    sev: { critical: "crítica", high: "alta", medium: "média", low: "baixa" },
  },
  how: {
    label: "Como funciona",
    lead: "Quatro passos, dois comandos. Cada linha abaixo foi recortada da mesma execução gravada.",
    steps: [
      { n: "01", t: "Acha", d: "Lê o projeto como um invasor leria: arquivos .env, migrações SQL, regras, rotas, o bundle gerado e o lockfile. Nada é enviado para fora." },
      { n: "02", t: "Prova", d: "Mostra o que alguém conseguiria fazer com cada achado, como o comando curl e as colunas expostas. Nada de “nota de risco” vaga." },
      { n: "03", t: "Corrige", d: "O lockpick fix escreve o patch: migração que liga o RLS, webhook que confere a assinatura, chaves movidas para variáveis só do servidor." },
      { n: "04", t: "Reconfere", d: "Varre de novo com o patch aplicado e mostra cada achado indo a zero. O que ainda depende de você (trocar a chave, aplicar a migração) vem listado em linguagem simples." },
    ],
  },
  oss: {
    label: "Open source",
    p1: "O motor, a CLI e todas as regras são AGPL-3.0. SDKs e a ação de CI são MIT. Você lê exatamente o que roda no seu código, e quem vender isso como serviço também precisa abrir as mudanças.",
    p2: "As regras são YAML simples, com consultas tree-sitter e casos de teste. Criar uma para a sua stack é um pull request.",
    local: "Local primeiro: nenhum código, achado ou telemetria sai da sua máquina.",
    star: "Estrela no GitHub",
    contribute: "Contribuir com uma regra",
    license: "Licença",
    ruleFile: "crates/engine/rules/LP-SEC-008.yaml",
  },
  agents: {
    label: "Para agentes",
    lead: "Faça “pronto” significar “conferido”. Rode o Lockpick na CI ou deixe seu agente de código chamá-lo antes de entregar.",
    items: [
      { t: "CI e code scanning", d: "A saída SARIF 2.1.0 vai direto para o code scanning do GitHub. A flag --fail-on define a partir de qual gravidade o build quebra.", status: "" },
      { t: "JSON para qualquer ferramenta", d: "O lockpick scan --json entrega achados, provas e correções num formato estável, fácil de ler por scripts e agentes.", status: "" },
      { t: "Servidor MCP", d: "Claude Code, Cursor e outros clientes MCP podem rodar a varredura e ler o laudo antes de dizer “pronto”.", status: "Em desenvolvimento" },
    ],
  },
  pricing: {
    label: "Preços",
    lead: "O scanner é grátis para sempre. Os planos pagos acrescentam a nuvem: vigiar cada deploy, testar o site no ar e abrir as correções como pull request.",
    note: "Os planos pagos abrem depois do lançamento. Entre na lista de espera e mandamos um único e-mail quando abrir. Preços sem impostos.",
    month: "/mês",
    plans: [
      { name: "Free", price: "R$ 0", alt: "", per: "", cta: "Instalar", href: "#install", items: ["CLI e app desktop", "Varreduras locais ilimitadas", "Todas as regras open source", "lockpick fix com reconferência", "Saída JSON e SARIF"] },
      { name: "Pro", price: "R$ 59", alt: "US$ 19 fora do Brasil", per: "/mês", cta: "Entrar na lista", href: waitlist("Pro"), items: ["Tudo do Free", "Varredura a cada deploy", "Testes no site no ar, com prova de posse", "Correções em pull request, reatacadas", "Assistente de chave vazada", "Página pública “Verified by Lockpick”"] },
      { name: "Team", price: "R$ 249", alt: "US$ 79 fora do Brasil", per: "/mês", cta: "Entrar na lista", href: waitlist("Team"), items: ["Tudo do Pro", "20 projetos, 5 pessoas", "Laudo com a sua marca", "Painel e histórico compartilhados", "Plano anual: 2 meses grátis"] },
      { name: "Enterprise", price: "Sob consulta", alt: "", per: "", cta: "Falar com a gente", href: `mailto:${CONTACT}?subject=Lockpick%20Enterprise`, items: ["Instalado na sua infraestrutura", "Licença comercial", "SSO e log de auditoria", "Suporte com SLA"] },
    ],
  },
  footer: {
    product: "Produto",
    install: "Instalar",
    oss: "Open source",
    security: "Política de segurança",
    company: "Lockpick",
    brand: "Marca e logos",
    contact: "Contato",
    disclaimer: "O Lockpick é uma checagem automática das falhas comuns. Ele não prova que um app é seguro.",
  },
};

export const dict = { en, pt };
