export type Lang = "en" | "pt";

export const GITHUB = "https://github.com/lockpickhq/lockpick";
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
  docs: { en: "/docs", pt: "/pt/docs" },
  changelog: { en: "/changelog", pt: "/pt/changelog" },
  security: { en: "/security", pt: "/pt/seguranca" },
  chat: { en: "/chat", pt: "/pt/chat" },
} as const;

// Desktop installers. The Release workflow publishes them under these fixed
// names, so /dl/latest/download/<file> (public/_redirects) always works.
export const desktop = {
  // Windows: the per-user installer only (X9). The MSIs are on the release
  // page, for IT.
  windows: [{ file: "lockpick-desktop-windows-x64-setup.exe", kind: "exe" }],
  macos: [{ file: "lockpick-desktop-macos-universal.dmg", kind: "dmg" }],
  linux: [
    { file: "lockpick-desktop-linux-x86_64.AppImage", kind: "appimage" },
    { file: "lockpick-desktop-linux-amd64.deb", kind: "deb" },
    { file: "lockpick-desktop-linux-x86_64.rpm", kind: "rpm" },
  ],
} as const;
export type Os = keyof typeof desktop;
export const dl = (file: string) => `/dl/latest/download/${file}`;



const en = {
  nav: {
    how: "How it works", rules: "Rules", ask: "Ask", demo: "Demo", who: "Who it's for", pricing: "Pricing", faq: "FAQ", docs: "Docs", download: "Download", free: "Download free",
    other: "PT", otherHref: "/pt/", otherLabel: "Português", theme: "Dark theme", menu: "Menu",
  },
  skip: "Skip to content",
  pricing: {
    eyebrow: "08 · Pricing",
    h2: "The scanner is free. The cloud is optional.",
    lead: "Paid plans add an automatic scan every time you send code to GitHub, fixes proposed there for you to approve and a public trust page.",
    note: "Paid plans open after launch. Join the waitlist and we'll send one email when they do. Prices exclude taxes.",
    privacy: "How we handle your data",
    yearly: "Yearly billing: 2 months free.",
    plans: [
      { id: "free", name: "Free", price: "$0", alt: "", per: "", cta: "Install", href: paths.download.en, items: ["CLI and desktop app", "Unlimited local scans", "All open source rules", "lockpick fix with re-check", "Leaked-key assistant", "JSON and SARIF output"] },
      { id: "pro", name: "Pro", price: "$19", alt: "R$ 59 in Brazil", per: "/mo", cta: "Join the waitlist", href: `${paths.waitlist.en}?plan=pro`, items: ["Everything in Free", "Automatic scan every time you send code to GitHub", "Fixes opened as pull requests and re-attacked", "Public “Verified by Lockpick” page", "Coming soon: tests against your live site, with proof of ownership"] },
      { id: "team", name: "Team", price: "$79", alt: "R$ 249 in Brazil", per: "/mo", cta: "Join the waitlist", href: `${paths.waitlist.en}?plan=team`, items: ["Everything in Pro", "20 projects, 5 people", "Reports with your brand", "Shared dashboard and history"] },
      { id: "enterprise", name: "Enterprise", price: "Custom", alt: "", per: "", cta: "Contact us", href: paths.contact.en, items: ["Self-hosted", "Commercial license", "SSO and audit log", "Support with an SLA"] },
    ],
  },
  footer: {
    product: "Product", oss: "open source", security: "Security", company: "Lockpick", brand: "Brand", contact: "Contact", privacy: "Privacy", terms: "Terms", refund: "Refunds",
    disclaimer: "Lockpick is an automated check of common holes. It does not prove that an app is secure.",
  },
};

type Dict = typeof en;

const pt: Dict = {
  nav: {
    how: "Como funciona", rules: "Regras", ask: "Pergunte", demo: "Demo", who: "Para quem", pricing: "Preços", faq: "Dúvidas", docs: "Docs", download: "Baixar", free: "Baixar grátis",
    other: "EN", otherHref: "/", otherLabel: "English", theme: "Tema escuro", menu: "Menu",
  },
  skip: "Pular para o conteúdo",
  pricing: {
    eyebrow: "08 · Preços",
    h2: "O scanner é grátis. A nuvem é opcional.",
    lead: "Os planos pagos acrescentam a varredura automática a cada envio de código ao GitHub, as correções propostas lá para você aprovar e uma página pública de confiança.",
    note: "Os planos pagos abrem depois do lançamento. Entre na lista e mandamos um único e-mail quando abrir. Preços sem impostos.",
    privacy: "Como tratamos os seus dados",
    yearly: "No plano anual, 2 meses grátis.",
    plans: [
      { id: "free", name: "Grátis", price: "R$ 0", alt: "", per: "", cta: "Instalar", href: paths.download.pt, items: ["CLI e app desktop", "Varreduras locais ilimitadas", "Todas as regras open source", "lockpick fix com reconferência", "Assistente de chave vazada", "Saída JSON e SARIF"] },
      { id: "pro", name: "Pro", price: "R$ 59", alt: "US$ 19 fora do Brasil", per: "/mês", cta: "Entrar na lista", href: `${paths.waitlist.pt}?plan=pro`, items: ["Tudo do Grátis", "Varredura automática a cada envio de código ao GitHub", "Correções em pull request, reatacadas", "Página pública “Verified by Lockpick”", "Em breve: testes no site no ar, com prova de posse"] },
      { id: "team", name: "Time", price: "R$ 249", alt: "US$ 79 fora do Brasil", per: "/mês", cta: "Entrar na lista", href: `${paths.waitlist.pt}?plan=team`, items: ["Tudo do Pro", "20 projetos, 5 pessoas", "Laudo com a sua marca", "Painel e histórico compartilhados"] },
      { id: "enterprise", name: "Enterprise", price: "Sob consulta", alt: "", per: "", cta: "Falar com a gente", href: paths.contact.pt, items: ["Instalado na sua infraestrutura", "Licença comercial", "SSO e log de auditoria", "Suporte com SLA"] },
    ],
  },
  footer: {
    product: "Produto", oss: "código aberto", security: "Segurança", company: "Lockpick", brand: "Marca", contact: "Contato", privacy: "Privacidade", terms: "Termos", refund: "Reembolso",
    disclaimer: "O Lockpick é uma checagem automática das falhas comuns. Ele não prova que um app é seguro.",
  },
};

export const dict = { en, pt };
