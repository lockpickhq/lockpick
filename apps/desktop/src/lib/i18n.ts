// SPDX-License-Identifier: AGPL-3.0-only
// Interface text. Findings bring their own text in both languages.

import type { L, Sev } from "./types";

export type Lang = "pt" | "en";

const en = {
  "nav.home": "Start",
  "nav.report": "Report",
  "nav.history": "History",
  "nav.settings": "Settings",
  "nav.projects": "Projects",
  "nav.noProjects": "No projects yet",
  "status.local": "local",
  "status.offline": "nothing leaves this machine",
  "status.rules": "{n} rules",

  "home.eyebrow": "Security check for AI-built apps",
  "home.title": "Find the holes before an attacker does.",
  "home.lead":
    "Lockpick reads your project folder on this computer, shows what an attacker could do with each problem, and fixes what it can — then checks again to prove it.",
  "home.drop": "Drop your project folder here",
  "home.dropActive": "Release to scan this folder",
  "home.or": "or",
  "home.choose": "Choose folder",
  "home.dropHint": "The folder with package.json, supabase/ or firebase.json in it.",
  "home.private": "Your code is read here and never uploaded. The app has no network code.",
  "home.step1": "Scan",
  "home.step1d": "Every rule runs locally, in seconds.",
  "home.step2": "Understand",
  "home.step2d": "Plain words, the proof and how an attacker would use it.",
  "home.step3": "Fix and re-check",
  "home.step3d": "Review the change, apply it, and see it verified.",
  "home.connect": "Connect",
  "home.soon": "soon",
  "home.github": "GitHub repository",
  "home.githubd": "Scan a repository without cloning it by hand.",
  "home.lovable": "Lovable project",
  "home.lovabled": "Check a Lovable app straight from your account.",
  "home.recent": "Recent projects",
  "home.open": "Open report",
  "home.rescan": "Scan again",
  "home.forget": "Remove from list",
  "home.findings": "{n} open",

  "scan.title": "Scanning {name}",
  "scan.lead": "Real steps of the engine, on this machine.",
  "scan.reading": "Reading the folder",
  "scan.readingDone": "{n} text files read",
  "scan.files": "Checking every file",
  "scan.analyzers": "Project-wide checks",
  "scan.finishing": "Merging duplicates and scoring",
  "scan.error": "The scan stopped",
  "scan.back": "Back",

  "report.title": "Report",
  "report.score": "score",
  "report.summary": "{n} findings in {files} files · {ms}",
  "report.clean": "Nothing found by {rules} rules.",
  "report.cleanNote": "A clean scan is good news, not a guarantee: Lockpick checks the mistakes AI-built apps make most often.",
  "report.filter": "Filter by severity",
  "report.all": "All",
  "report.rescan": "Scan again",
  "report.export": "Export",
  "report.exportHtml": "Report (HTML)",
  "report.exportPdf": "Report (PDF)",
  "report.exportSarif": "SARIF (GitHub code scanning)",
  "report.exportJson": "JSON",
  "report.saved": "Saved to {path}",
  "report.none": "No findings with this filter.",
  "report.fixable": "auto-fix",
  "report.browser": "ships to the browser",
  "report.fixed": "Fixed and verified",
  "report.fixedCount": "Fixed and verified: {n}",
  "report.historic": "Saved scan from {date}. Fixes always act on the folder as it is now.",
  "report.fixBanner": "Fix for {rule}: {n} findings fixed and verified by a new scan from disk.",
  "report.undoneBanner": "Fix for {rule} was undone.",
  "report.when": "Scanned {date}",

  "f.what": "What is wrong",
  "f.where": "Where",
  "f.proof": "The proof",
  "f.proofNote": "No personal data: only the request, the status, counts and column names.",
  "f.attack": "How an attacker would use it",
  "f.fix": "How to fix",
  "f.autofix": "Fix automatically",
  "f.manual": "This one needs a human: follow the steps above, then scan again.",
  "f.refs": "Learn more",
  "f.confidence": "confidence: {c}",
  "f.copy": "Copy",
  "f.copied": "Copied",
  "f.select": "Select a finding to see the details.",

  "fix.title": "Fix: {rule}",
  "fix.planning": "Building the fix and testing it in memory…",
  "fix.tested": "Tested in memory: {closes} of {targeted} findings disappear with this change.",
  "fix.files": "{n} files change",
  "fix.created": "new file",
  "fix.manual": "What only you can do",
  "fix.backup": "A copy of every file is saved first, so you can undo.",
  "fix.apply": "Apply fix",
  "fix.applying": "Writing the files and scanning again from disk…",
  "fix.cancel": "Cancel",
  "fix.close": "Close",
  "fix.done": "Fixed and verified",
  "fix.doneLead": "A new scan from disk confirms: {rule} went from {before} to {after}.",
  "fix.partial": "Applied, but {n} findings are still there. See the report.",
  "fix.undo": "Undo fix",
  "fix.undone": "Fix undone. The files are back as they were.",
  "fix.viewReport": "See updated report",

  "hist.title": "History",
  "hist.lead": "Every scan and fix of {name}, newest first.",
  "hist.empty": "No scans yet.",
  "hist.kind.scan": "Scan",
  "hist.kind.fix": "Fix {rule}",
  "hist.kind.undo": "Undo {rule}",
  "hist.verified": "verified: {n}",
  "hist.open": "{n} open",
  "hist.trend": "Score over time",

  "set.title": "Settings",
  "set.lang": "Language",
  "set.theme": "Theme",
  "set.system": "System",
  "set.dark": "Dark",
  "set.light": "Light",
  "set.about": "About",
  "set.version": "App {v} · engine {e}",
  "set.rules": "{r} rules · {a} offline advisories",
  "set.privacy": "No telemetry, no accounts, no network code. Scans, history and backups stay in this computer's app data folder.",
  "set.license": "Open source under AGPL-3.0.",

  "sev.critical": "Critical",
  "sev.high": "High",
  "sev.medium": "Medium",
  "sev.low": "Low",
  "sev.info": "Info",

  "err.generic": "Something went wrong",
  "err.dismiss": "Dismiss",
};

type Key = keyof typeof en;

const pt: Record<Key, string> = {
  "nav.home": "Início",
  "nav.report": "Laudo",
  "nav.history": "Histórico",
  "nav.settings": "Configurações",
  "nav.projects": "Projetos",
  "nav.noProjects": "Nenhum projeto ainda",
  "status.local": "local",
  "status.offline": "nada sai desta máquina",
  "status.rules": "{n} regras",

  "home.eyebrow": "Checagem de segurança para apps feitos com IA",
  "home.title": "Ache as falhas antes de um invasor.",
  "home.lead":
    "O Lockpick lê a pasta do seu projeto neste computador, mostra o que um invasor faria com cada problema e corrige o que dá — depois confere de novo para provar.",
  "home.drop": "Arraste a pasta do projeto para cá",
  "home.dropActive": "Solte para varrer esta pasta",
  "home.or": "ou",
  "home.choose": "Escolher pasta",
  "home.dropHint": "A pasta que tem package.json, supabase/ ou firebase.json.",
  "home.private": "Seu código é lido aqui e nunca é enviado. O app não tem código de rede.",
  "home.step1": "Varrer",
  "home.step1d": "Todas as regras rodam aqui, em segundos.",
  "home.step2": "Entender",
  "home.step2d": "Palavras simples, a prova e como um invasor usaria.",
  "home.step3": "Corrigir e reconferir",
  "home.step3d": "Revise a mudança, aplique e veja verificado.",
  "home.connect": "Conectar",
  "home.soon": "em breve",
  "home.github": "Repositório do GitHub",
  "home.githubd": "Varra um repositório sem clonar na mão.",
  "home.lovable": "Projeto do Lovable",
  "home.lovabled": "Cheque um app do Lovable direto da sua conta.",
  "home.recent": "Projetos recentes",
  "home.open": "Abrir laudo",
  "home.rescan": "Varrer de novo",
  "home.forget": "Tirar da lista",
  "home.findings": "{n} abertos",

  "scan.title": "Varrendo {name}",
  "scan.lead": "Etapas reais do motor, nesta máquina.",
  "scan.reading": "Lendo a pasta",
  "scan.readingDone": "{n} arquivos de texto lidos",
  "scan.files": "Conferindo cada arquivo",
  "scan.analyzers": "Checagens do projeto inteiro",
  "scan.finishing": "Juntando repetidos e calculando a nota",
  "scan.error": "A varredura parou",
  "scan.back": "Voltar",

  "report.title": "Laudo",
  "report.score": "nota",
  "report.summary": "{n} achados em {files} arquivos · {ms}",
  "report.clean": "Nada encontrado por {rules} regras.",
  "report.cleanNote": "Varredura limpa é boa notícia, não garantia: o Lockpick confere os erros que apps feitos com IA mais cometem.",
  "report.filter": "Filtrar por gravidade",
  "report.all": "Todos",
  "report.rescan": "Varrer de novo",
  "report.export": "Exportar",
  "report.exportHtml": "Laudo (HTML)",
  "report.exportPdf": "Laudo (PDF)",
  "report.exportSarif": "SARIF (GitHub code scanning)",
  "report.exportJson": "JSON",
  "report.saved": "Salvo em {path}",
  "report.none": "Nenhum achado com este filtro.",
  "report.fixable": "correção automática",
  "report.browser": "vai para o navegador",
  "report.fixed": "Corrigido e verificado",
  "report.fixedCount": "Corrigidos e verificados: {n}",
  "report.historic": "Varredura salva em {date}. Correções sempre agem na pasta como ela está agora.",
  "report.fixBanner": "Correção de {rule}: {n} achados corrigidos e verificados por uma nova varredura do disco.",
  "report.undoneBanner": "A correção de {rule} foi desfeita.",
  "report.when": "Varrido em {date}",

  "f.what": "O que está errado",
  "f.where": "Onde",
  "f.proof": "A prova",
  "f.proofNote": "Sem dados pessoais: só a requisição, o status, contagens e nomes de colunas.",
  "f.attack": "Como um invasor usaria",
  "f.fix": "Como corrigir",
  "f.autofix": "Corrigir automaticamente",
  "f.manual": "Este precisa de uma pessoa: siga os passos acima e varra de novo.",
  "f.refs": "Saiba mais",
  "f.confidence": "confiança: {c}",
  "f.copy": "Copiar",
  "f.copied": "Copiado",
  "f.select": "Escolha um achado para ver os detalhes.",

  "fix.title": "Corrigir: {rule}",
  "fix.planning": "Montando a correção e testando na memória…",
  "fix.tested": "Testado na memória: {closes} de {targeted} achados somem com esta mudança.",
  "fix.files": "{n} arquivos mudam",
  "fix.created": "arquivo novo",
  "fix.manual": "O que só você pode fazer",
  "fix.backup": "Antes, guardamos uma cópia de cada arquivo para você poder desfazer.",
  "fix.apply": "Aplicar correção",
  "fix.applying": "Gravando os arquivos e varrendo de novo do disco…",
  "fix.cancel": "Cancelar",
  "fix.close": "Fechar",
  "fix.done": "Corrigido e verificado",
  "fix.doneLead": "Uma nova varredura do disco confirma: {rule} foi de {before} para {after}.",
  "fix.partial": "Aplicado, mas {n} achados continuam lá. Veja o laudo.",
  "fix.undo": "Desfazer correção",
  "fix.undone": "Correção desfeita. Os arquivos voltaram ao que eram.",
  "fix.viewReport": "Ver laudo atualizado",

  "hist.title": "Histórico",
  "hist.lead": "Cada varredura e correção de {name}, da mais nova para a mais antiga.",
  "hist.empty": "Nenhuma varredura ainda.",
  "hist.kind.scan": "Varredura",
  "hist.kind.fix": "Correção {rule}",
  "hist.kind.undo": "Desfez {rule}",
  "hist.verified": "verificados: {n}",
  "hist.open": "{n} abertos",
  "hist.trend": "Nota ao longo do tempo",

  "set.title": "Configurações",
  "set.lang": "Idioma",
  "set.theme": "Tema",
  "set.system": "Sistema",
  "set.dark": "Escuro",
  "set.light": "Claro",
  "set.about": "Sobre",
  "set.version": "App {v} · motor {e}",
  "set.rules": "{r} regras · {a} alertas offline",
  "set.privacy": "Sem telemetria, sem conta, sem código de rede. Varreduras, histórico e cópias de segurança ficam na pasta de dados do app neste computador.",
  "set.license": "Código aberto sob AGPL-3.0.",

  "sev.critical": "Crítica",
  "sev.high": "Alta",
  "sev.medium": "Média",
  "sev.low": "Baixa",
  "sev.info": "Info",

  "err.generic": "Algo deu errado",
  "err.dismiss": "Fechar",
};

const dicts: Record<Lang, Record<Key, string>> = { en, pt };

export function translate(lang: Lang, key: Key, vars: Record<string, string | number> = {}): string {
  let s = dicts[lang][key] ?? en[key] ?? key;
  for (const [k, v] of Object.entries(vars)) s = s.replaceAll(`{${k}}`, String(v));
  return s;
}

export function pick(lang: Lang, l: L | null | undefined): string {
  return l ? l[lang] : "";
}

export function sevLabel(lang: Lang, s: Sev): string {
  return translate(lang, `sev.${s}` as Key);
}

export function systemLang(): Lang {
  return (navigator.language || "en").toLowerCase().startsWith("pt") ? "pt" : "en";
}

export function fmtDate(lang: Lang, ms: number): string {
  return new Intl.DateTimeFormat(lang === "pt" ? "pt-BR" : "en-US", {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(new Date(ms));
}

export function fmtMs(lang: Lang, ms: number): string {
  if (ms < 1000) return `${ms} ms`;
  return `${(ms / 1000).toLocaleString(lang === "pt" ? "pt-BR" : "en-US", { maximumFractionDigits: 1 })} s`;
}

export type { Key };
