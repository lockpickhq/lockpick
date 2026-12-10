// "Ask Lockpick" (/chat, /pt/chat): what the page needs, built from the rule
// files at build time and embedded in the page as JSON. The chat answers from
// this data alone, in the browser: it makes no request, so nothing a person
// pastes (a report, a question, code) leaves their machine.
import fs from "node:fs";
import path from "node:path";
import type { Lang } from "../i18n";
import { rules, rulePath, showFile, t as tr } from "./rules";

export interface ChatRule {
  id: string; sev: string; sevLabel: string; cat: string; title: string; url: string;
  plain: string; dev: string; attack: string; fix: string; autofix: boolean;
  bad: { file: string; code: string } | null; good: { file: string; code: string } | null;
  words: string;
}

const firstFile = (c?: { files: Record<string, string> }) => {
  const e = c && Object.entries(c.files)[0];
  return e ? { file: e[0], code: showFile(e[1]) } : null;
};

export function chatRules(lang: Lang): ChatRule[] {
  const s = tr[lang];
  return rules.map((r) => ({
    id: r.id,
    sev: r.severity,
    sevLabel: s.sev[r.severity],
    cat: s.cat[r.category] ?? r.category,
    title: r.title[lang],
    url: rulePath(lang, r.id),
    plain: r.explain.plain[lang].trim(),
    dev: r.explain.dev[lang].trim(),
    attack: r.attack[lang].trim(),
    fix: r.fix[lang].trim(),
    autofix: Boolean(r.autofix),
    bad: firstFile(r.tests.positive[0]),
    good: firstFile(r.tests.negative[0]),
    // What the search reads besides the title: both languages, so a question
    // in either finds the rule.
    words: [r.id, r.category, r.stack.join(" "), r.title.en, r.title.pt, r.explain.plain.en, r.explain.plain.pt].join(" ").toLowerCase(),
  }));
}

// The example report: a few findings of a real fixture (a vulnerable
// Next.js + Supabase app), as `lockpick scan --json` writes them.
export function exampleReport(lang: Lang): string {
  const file = path.resolve(process.cwd(), "../../crates/report-schema/tests/fixtures/next-supabase-vulnerable.json");
  const full = JSON.parse(fs.readFileSync(file, "utf8"));
  const known = new Set(rules.map((r) => r.id));
  const seen = new Set<string>();
  const findings = full.findings
    .filter((f: { rule_id: string }) => known.has(f.rule_id) && !seen.has(f.rule_id) && seen.add(f.rule_id))
    .slice(0, 3)
    .map((f: Record<string, unknown>) => ({ rule_id: f.rule_id, severity: f.severity, title: f.title, file: f.file, line: f.line, ...(Array.isArray(f.path) && f.path.length ? { path: f.path } : {}) }));
  if (findings.length === 0) throw new Error(`${file}: no finding of a known rule for the chat example`);
  return JSON.stringify({ schema: full.schema, lang, score: full.score && { overall: full.score.overall, grade: full.score.grade }, summary: { findings: findings.length }, findings }, null, 2);
}

export const ui: Record<Lang, Record<string, string>> & { en: Record<string, string> } = {
  en: {
    title: "Ask Lockpick · Lockpick",
    description: "Paste a Lockpick report or a rule id and get the problem, how someone uses it and how to fix it, explained. Runs in your browser: nothing you paste is sent anywhere.",
    eyebrow: "Ask Lockpick",
    h1: "What does this finding mean?",
    lead: "Paste the output of lockpick scan --json, a rule id such as LP-SUPA-001, or a few words. The answer comes from the rules themselves.",
    local: "Runs entirely in your browser. What you paste is never sent: this page makes no request after it loads.",
    label: "Report, rule id or question",
    placeholder: "Paste lockpick scan --json here, or type LP-SUPA-001…",
    ask: "Explain",
    clear: "Clear",
    examples: "Try an example",
    exReport: "An example report",
    exRule: "LP-SUPA-001",
    exWords: "service role key in the browser",
    exAi: "AI route without a limit",
    you: "You",
    bot: "Lockpick",
    reportHead: "Report",
    grade: "Grade",
    of100: "of 100",
    findings1: "1 finding",
    findingsN: "{n} findings",
    clean: "No findings in this report. That is good news, though not proof that the app is secure.",
    where: "Where",
    more: "and {n} more",
    path: "Attack path",
    meaning: "What it means",
    attack: "How someone uses it",
    fix: "How to fix it",
    autofix: "lockpick fix can write this fix for you and check it again.",
    dev: "For developers",
    vulnerable: "Flagged",
    fixed: "Not flagged",
    page: "Rule page",
    unknown: "{id} is not a rule this page knows. It may come from a newer Lockpick: `lockpick explain {id}` answers offline.",
    related: "These rules look related:",
    nothing: "No rule matches that. Paste a report from lockpick scan --json, a rule id (LP-…), or try other words such as “RLS”, “webhook” or “API key”.",
    badJson: "That looks like JSON but could not be read",
    notReport: "This JSON is not a Lockpick report (the schema should be lockpick.report.v1).",
    tooBig: "That is more than 5 MB. Paste a smaller report, or open it with lockpick report.",
    hidden1: "(with 1 critical finding hidden by an exception)",
    hiddenN: "(with {n} critical findings hidden by exceptions)",
    hiddenCfg1: "(with 1 critical finding hidden by lockpick.toml)",
    hiddenCfgN: "(with {n} critical findings hidden by lockpick.toml)",
    gradeClaimed: "Grade in the link:",
    unverifiedHead: "Not verified.",
    unverified: "Whoever sent this link wrote these numbers into it; this page did not scan any code. Only lockpick scan on the project proves a grade.",
    cleanClaimed: "The link lists no findings.",
    answer: "Answer",
    shareLink: "Share link",
    share: "Copy a share link",
    sharePaths: "Include file paths",
    shareNote: "The data is inside the link, after the #: it is not sent to a server. Code, snippets and your questions are never in it.",
    copied: "Link copied.",
    copyFailed: "Copy the link below.",
    shared: "Opened from a shared link.",
    badLink: "This shared link could not be read.",
    playground: "Playground",
    playLead: "Pick a rule to see code it flags next to code it does not.",
    playPick: "Rule",
    playAsk: "Explain this rule",
  },
  pt: {
    title: "Pergunte ao Lockpick · Lockpick",
    description: "Cole um relatório do Lockpick ou o id de uma regra e veja o problema, como alguém usa e como corrigir. Roda no seu navegador: nada do que você cola é enviado.",
    eyebrow: "Pergunte ao Lockpick",
    h1: "O que este achado quer dizer?",
    lead: "Cole a saída do lockpick scan --json, o id de uma regra como LP-SUPA-001 ou algumas palavras. A resposta vem das próprias regras.",
    local: "Roda inteiro no seu navegador. O que você cola nunca é enviado: esta página não faz nenhuma requisição depois de carregar.",
    label: "Relatório, id de regra ou pergunta",
    placeholder: "Cole aqui o lockpick scan --json, ou digite LP-SUPA-001…",
    ask: "Explicar",
    clear: "Limpar",
    examples: "Experimente um exemplo",
    exReport: "Um relatório de exemplo",
    exRule: "LP-SUPA-001",
    exWords: "chave service role no navegador",
    exAi: "rota de IA sem limite",
    you: "Você",
    bot: "Lockpick",
    reportHead: "Relatório",
    grade: "Nota",
    of100: "de 100",
    findings1: "1 achado",
    findingsN: "{n} achados",
    clean: "Nenhum achado neste relatório. É uma boa notícia, mas não prova que o app é seguro.",
    where: "Onde",
    more: "e mais {n}",
    path: "Caminho do ataque",
    meaning: "O que significa",
    attack: "Como alguém usa",
    fix: "Como corrigir",
    autofix: "O lockpick fix pode escrever esta correção e conferir de novo.",
    dev: "Para quem programa",
    vulnerable: "Apontado",
    fixed: "Não apontado",
    page: "Página da regra",
    unknown: "{id} não é uma regra que esta página conhece. Pode vir de um Lockpick mais novo: `lockpick explain {id}` responde offline.",
    related: "Estas regras parecem ter a ver:",
    nothing: "Nenhuma regra combina com isso. Cole um relatório do lockpick scan --json, o id de uma regra (LP-…) ou tente outras palavras, como “RLS”, “webhook” ou “chave de API”.",
    badJson: "Parece JSON, mas não deu para ler",
    notReport: "Este JSON não é um relatório do Lockpick (o schema deveria ser lockpick.report.v1).",
    tooBig: "Isso passa de 5 MB. Cole um relatório menor ou abra com lockpick report.",
    hidden1: "(com 1 crítica ocultada por exceção)",
    hiddenN: "(com {n} críticas ocultadas por exceção)",
    hiddenCfg1: "(com 1 crítica ocultada pelo lockpick.toml)",
    hiddenCfgN: "(com {n} críticas ocultadas pelo lockpick.toml)",
    gradeClaimed: "Nota informada no link:",
    unverifiedHead: "Não verificado.",
    unverified: "Quem enviou este link montou estes números; esta página não varreu código nenhum. Só o lockpick scan no projeto comprova uma nota.",
    cleanClaimed: "O link não lista nenhum achado.",
    answer: "Resposta",
    shareLink: "Link para compartilhar",
    share: "Copiar link para compartilhar",
    sharePaths: "Incluir caminhos dos arquivos",
    shareNote: "Os dados ficam dentro do link, depois do #: não vão para um servidor. Código, trechos e suas perguntas nunca entram nele.",
    copied: "Link copiado.",
    copyFailed: "Copie o link abaixo.",
    shared: "Aberto de um link compartilhado.",
    badLink: "Não deu para ler este link compartilhado.",
    playground: "Playground",
    playLead: "Escolha uma regra para ver um código que ela aponta ao lado de um que ela não aponta.",
    playPick: "Regra",
    playAsk: "Explicar esta regra",
  },
};

export type ChatUi = typeof ui.en;
