// The rules, read straight from crates/engine/rules/*.yaml (format 2) at build
// time: one page per rule in each language (/rules/<id>, /pt/regras/<id>), so a
// new rule gets its page with no copy step and none can be missing (SW4).
import fs from "node:fs";
import path from "node:path";
import { parse } from "yaml";
import type { Lang } from "../i18n";

type L = { en: string; pt: string };
interface Case { name?: string; files: Record<string, string> }
export interface Rule {
  id: string; name: string; severity: Severity; category: string; confidence: "high" | "medium" | "low";
  stack: string[]; cwe: string[]; owasp: string[]; lgpd: boolean;
  title: L; explain: { plain: L; dev: L; audit: L }; attack: L; fix: L;
  references: string[]; autofix?: string;
  tests: { positive: Case[]; negative: Case[] };
}
export type Severity = "critical" | "high" | "medium" | "low" | "info";

const dir = path.resolve(process.cwd(), "../../crates/engine/rules");
const sevOrder: Severity[] = ["critical", "high", "medium", "low", "info"];
export const categoryOrder = ["data", "secrets", "auth", "payments", "ai-cost", "dependencies", "config", "privacy", "other"];

export const rules: Rule[] = fs
  .readdirSync(dir)
  .filter((f) => /^LP-.*\.ya?ml$/.test(f))
  .map((f) => {
    const r = parse(fs.readFileSync(path.join(dir, f), "utf8"));
    if (r.format !== 2) throw new Error(`${f}: rule format ${r.format}, the site reads format 2`);
    return { confidence: "high", references: [], ...r } as Rule;
  })
  .sort((a, b) => categoryOrder.indexOf(a.category) - categoryOrder.indexOf(b.category)
    || sevOrder.indexOf(a.severity) - sevOrder.indexOf(b.severity) || a.id.localeCompare(b.id));

export const rulePath = (lang: Lang, id?: string) => (lang === "pt" ? `/pt/regras${id ? `/${id}` : ""}` : `/rules${id ? `/${id}` : ""}`);

// Test files use placeholders so no real-looking secret is committed
// (crates/engine/src/testing.rs); show them as obvious fakes.
export const showFile = (s: string) =>
  s
    .replace(/\{\{FILLU?:(\d+)\}\}/g, (_, n) => "x".repeat(Math.min(Number(n), 24)) + (Number(n) > 24 ? "…" : ""))
    .replace(/\{\{JWT:([\w-]+)\}\}/g, (_, role) => `eyJhbGciOiJIUzI1NiJ9.<${role}>.<signature>`)
    .replace(/\{\{PEM\}\}/g, "-----BEGIN PRIVATE KEY-----\n…\n-----END PRIVATE KEY-----")
    .trimEnd();

export const langOf = (file: string) => {
  const ext = file.split(".").pop()!.toLowerCase();
  const map: Record<string, string> = {
    sql: "sql", ts: "ts", tsx: "tsx", js: "js", jsx: "jsx", mjs: "js", cjs: "js", json: "json", toml: "toml",
    yaml: "yaml", yml: "yaml", rules: "js", html: "html", py: "python", sh: "bash", env: "dotenv",
  };
  if (/(^|\/)\.env/.test(file)) return "dotenv";
  return map[ext] ?? "text";
};

export const t = {
  en: {
    index: { title: "Rules · Lockpick", description: "Every check Lockpick runs, in plain language: what it finds, how an attacker uses it and how to fix it. Open source.", h1: "Rules", lead: "Every check Lockpick runs, one page each: what it means in plain language, for developers and for an audit, how an attacker uses it and how to fix it. The rules are open source YAML files in the repository." },
    sev: { critical: "critical", high: "high", medium: "medium", low: "low", info: "info" } as Record<Severity, string>,
    cat: { data: "Data", secrets: "Secrets", auth: "Routes and auth", payments: "Payments", "ai-cost": "AI cost", dependencies: "Dependencies", config: "Configuration", privacy: "Privacy", other: "Other" } as Record<string, string>,
    levels: { plain: "In plain language", dev: "For developers", audit: "For an audit" },
    attack: "How someone uses it", fix: "How to fix it", autofix: "lockpick fix writes this fix and re-checks it.",
    noAutofix: "No automatic fix: the steps above are yours to apply.",
    bad: "Lockpick flags this", good: "And not this", refs: "References", run: "In your terminal",
    meta: { severity: "Severity", category: "Category", stack: "Stack", confidence: "Confidence", standards: "Standards", lgpd: "Can expose personal data (LGPD)", source: "Rule source" },
    conf: { high: "high", medium: "medium", low: "low" } as Record<string, string>,
    all: "All rules", prev: "Previous", next: "Next", count: "{n} rules",
  },
  pt: {
    index: { title: "Regras · Lockpick", description: "Todas as checagens do Lockpick em linguagem simples: o que acham, como um invasor usa e como corrigir. Código aberto.", h1: "Regras", lead: "Cada checagem do Lockpick tem a sua página: o que significa em linguagem simples, para quem programa e para auditoria, como um invasor usa e como corrigir. As regras são arquivos YAML abertos no repositório." },
    sev: { critical: "crítico", high: "alto", medium: "médio", low: "baixo", info: "info" } as Record<Severity, string>,
    cat: { data: "Dados", secrets: "Segredos", auth: "Rotas e auth", payments: "Pagamentos", "ai-cost": "Custo de IA", dependencies: "Dependências", config: "Configuração", privacy: "Privacidade", other: "Outros" } as Record<string, string>,
    levels: { plain: "Em linguagem simples", dev: "Para quem programa", audit: "Para auditoria" },
    attack: "Como alguém usa", fix: "Como corrigir", autofix: "O lockpick fix escreve esta correção e reconfere.",
    noAutofix: "Sem correção automática: os passos acima ficam com você.",
    bad: "O Lockpick aponta isto", good: "E não isto", refs: "Referências", run: "No seu terminal",
    meta: { severity: "Gravidade", category: "Categoria", stack: "Stack", confidence: "Confiança", standards: "Padrões", lgpd: "Pode expor dado pessoal (LGPD)", source: "Fonte da regra" },
    conf: { high: "alta", medium: "média", low: "baixa" } as Record<string, string>,
    all: "Todas as regras", prev: "Anterior", next: "Próxima", count: "{n} regras",
  },
};
