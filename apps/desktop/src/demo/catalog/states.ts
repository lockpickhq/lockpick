// SPDX-License-Identifier: AGPL-3.0-only
// The state catalog (D7, D9, D13, D14, D15): every visual state of the app on its own
// URL, so a person, a screenshot and axe can each look at exactly one. Dev only:
// main.ts mounts it for ?catalog (the index) or ?state=<id> (one state), never in a
// production build (assert-not-in-build.mjs checks dist/).
// Other knobs: &theme=light|dark (default dark), &lang=pt|en (default pt).

export type Lang = "pt" | "en";
export type L = { pt: string; en: string };

export const groups = {
  foundations: { pt: "Fundamentos", en: "Foundations" },
  icons: { pt: "Ícones", en: "Icons" },
  controls: { pt: "Controles", en: "Controls" },
  chrome: { pt: "Janela", en: "Window" },
  feedback: { pt: "Retorno e movimento", en: "Feedback and motion" },
  edge: { pt: "Vazios, erros e bordas", en: "Empty, error and edge" },
  screens: { pt: "Telas reais (motor gravado)", en: "Real screens (recorded engine)" },
} satisfies Record<string, L>;
export type Group = keyof typeof groups;

export type State = { id: string; group: Group; title: L };

export const states: State[] = [
  { id: "color", group: "foundations", title: { pt: "Cores e contraste", en: "Color and contrast" } },
  { id: "type", group: "foundations", title: { pt: "Tipografia", en: "Typography" } },
  { id: "categories", group: "foundations", title: { pt: "Gravidade e categoria (ADR 0001)", en: "Severity and category (ADR 0001)" } },
  { id: "space", group: "foundations", title: { pt: "Espaço, tamanhos e movimento", en: "Space, sizes and motion" } },

  { id: "icons", group: "icons", title: { pt: "Conjunto de ícones, 16 e 20 px", en: "Icon set, 16 and 20 px" } },

  { id: "buttons", group: "controls", title: { pt: "Botões", en: "Buttons" } },
  { id: "tags", group: "controls", title: { pt: "Selos, teclas e gravidade", en: "Tags, keys and severity" } },

  { id: "titlebar-windows", group: "chrome", title: { pt: "Barra de título no Windows", en: "Windows title bar" } },
  { id: "titlebar-mac", group: "chrome", title: { pt: "Barra de título no macOS", en: "macOS title bar" } },
  { id: "scrollbar", group: "chrome", title: { pt: "Rolagem", en: "Scrollbar" } },

  { id: "busy", group: "feedback", title: { pt: "Trabalhando", en: "Working" } },
  { id: "enter", group: "feedback", title: { pt: "Entrada em sequência", en: "Staggered entrance" } },
  { id: "verified", group: "feedback", title: { pt: "Verificado e nota mudando", en: "Verified and grade change" } },
  { id: "toast", group: "feedback", title: { pt: "Aviso e erro", en: "Notice and error" } },

  { id: "empty-folder", group: "edge", title: { pt: "Pasta vazia", en: "Empty folder" } },
  { id: "not-project", group: "edge", title: { pt: "Não é um projeto", en: "Not a project" } },
  { id: "no-permission", group: "edge", title: { pt: "Sem permissão", en: "No permission" } },
  { id: "not-utf8", group: "edge", title: { pt: "Arquivo não UTF-8", en: "Non-UTF-8 file" } },
  { id: "skipped", group: "edge", title: { pt: "Arquivos pulados", en: "Skipped files" } },
  { id: "huge-project", group: "edge", title: { pt: "Projeto enorme", en: "Huge project" } },
  { id: "scan-cancelled", group: "edge", title: { pt: "Varredura cancelada", en: "Scan cancelled" } },
  { id: "scan-failed", group: "edge", title: { pt: "Varredura falhou", en: "Scan failed" } },
  { id: "clean", group: "edge", title: { pt: "Nenhum achado", en: "No findings" } },

  // The real App at one moment, driven by the mock (screens.ts). Phase 2, Desktop-UI.
  { id: "screen-home", group: "screens", title: { pt: "Início, primeiro uso", en: "Home, first run" } },
  { id: "screen-home-projects", group: "screens", title: { pt: "Início com projetos recentes (DK1)", en: "Home with recent projects (DK1)" } },
  { id: "screen-overview", group: "screens", title: { pt: "Painel do projeto, 3 coisas para fazer agora (DK1)", en: "Project overview, 3 things to do now (DK1)" } },
  { id: "screen-publish", group: "screens", title: { pt: "Posso publicar? (N5)", en: "Can I publish? (N5)" } },
  { id: "screen-ai", group: "screens", title: { pt: "Peça para a sua IA (N1)", en: "Ask your AI (N1)" } },
  { id: "screen-paths", group: "screens", title: { pt: "Caminho do invasor (DK2)", en: "Attack path (DK2)" } },
  { id: "screen-fixall", group: "screens", title: { pt: "Corrigir tudo, um arquivo recusado (DK3)", en: "Fix all, one file rejected (DK3)" } },
  { id: "screen-github-code", group: "screens", title: { pt: "GitHub: o código para digitar no github.com (DK4)", en: "GitHub: the code to type on github.com (DK4)" } },
  { id: "screen-github", group: "screens", title: { pt: "GitHub conectado, lista de repositórios (DK4)", en: "GitHub connected, the repository list (DK4)" } },
  { id: "screen-github-scanned", group: "screens", title: { pt: "Repositório do GitHub baixado e varrido (DK5)", en: "GitHub repository downloaded and scanned (DK5)" } },
  { id: "screen-github-pr", group: "screens", title: { pt: "Corrigir tudo num repositório do GitHub: pull request aberto (DK6)", en: "Fix all on a GitHub repository: pull request opened (DK6)" } },
  { id: "screen-leak", group: "screens", title: { pt: "Chave vazada: passos e conferência do histórico (DK10)", en: "Leaked key: steps and the history check (DK10)" } },
  { id: "screen-switcher", group: "screens", title: { pt: "Painel de projetos (v3)", en: "Projects pane (v3)" } },
  { id: "screen-whats-new", group: "screens", title: { pt: "O que há de novo, depois de atualizar (DK0)", en: "What's new, after an update (DK0)" } },
  { id: "screen-first-run", group: "screens", title: { pt: "Primeiro uso: quais recursos de rede ligar (X9)", en: "First run: which network features to turn on (X9)" } },
  { id: "screen-stale", group: "screens", title: { pt: "Versão com mais de 60 dias, sem rede (X9)", en: "A version over 60 days old, no network (X9)" } },
  { id: "screen-news", group: "screens", title: { pt: "Novidades, todas as versões (DK0)", en: "What's new, every version (DK0)" } },
  { id: "screen-tour", group: "screens", title: { pt: "App de exemplo com o tour (D1)", en: "Example app with the tour (D1)" } },
  { id: "screen-scanning", group: "screens", title: { pt: "Varredura em andamento", en: "Scan in progress" } },
  { id: "screen-huge", group: "screens", title: { pt: "Projeto enorme, com aviso (D7)", en: "Huge project, with a warning (D7)" } },
  { id: "screen-cancelled", group: "screens", title: { pt: "Varredura cancelada (D7)", en: "Scan cancelled (D7)" } },
  { id: "screen-no-permission", group: "screens", title: { pt: "Sem permissão (D7)", en: "No permission (D7)" } },
  { id: "screen-not-project", group: "screens", title: { pt: "Não é um projeto (D7)", en: "Not a project (D7)" } },
  { id: "screen-report", group: "screens", title: { pt: "Laudo agrupado com notas por categoria (D2, D3)", en: "Grouped report with category scores (D2, D3)" } },
  { id: "screen-filters", group: "screens", title: { pt: "Filtros do laudo (D2)", en: "Report filters (D2)" } },
  { id: "screen-search", group: "screens", title: { pt: "Busca no laudo (D2)", en: "Report search (D2)" } },
  { id: "screen-compact", group: "screens", title: { pt: "Laudo na densidade compacta (D16)", en: "Report, compact density (D16)" } },
  { id: "screen-palette", group: "screens", title: { pt: "Paleta de comandos (D8)", en: "Command palette (D8)" } },
  { id: "screen-ask", group: "screens", title: { pt: "Pergunte ao Lockpick, local (v3)", en: "Ask Lockpick, local (v3)" } },
  { id: "screen-shortcuts", group: "screens", title: { pt: "Atalhos de teclado (D8)", en: "Keyboard shortcuts (D8)" } },
  { id: "screen-fix-done", group: "screens", title: { pt: "Corrigido, com o efeito na nota (D3, D15)", en: "Fixed, with the effect on the grade (D3, D15)" } },
  { id: "screen-history", group: "screens", title: { pt: "Histórico com tendência (D6)", en: "History with trend (D6)" } },
  { id: "screen-compare", group: "screens", title: { pt: "Comparar varreduras (D5)", en: "Compare scans (D5)" } },
  { id: "screen-settings", group: "screens", title: { pt: "Configurações (D16, zoom)", en: "Settings (D16, zoom)" } },
];

/** The real screens, driven by the mock (src/demo/mock.ts) instead of a catalog page. */
export const screens: { query: string; title: L }[] = [
  { query: "?fresh", title: { pt: "Início, primeiro uso", en: "Home, first run" } },
  { query: "", title: { pt: "Início com projetos", en: "Home with projects" } },
  { query: "?hold=4", title: { pt: "Varredura parada no meio (escolha a pasta)", en: "Scan held midway (choose the folder)" } },
  { query: "?fixed", title: { pt: "Laudo depois da correção", en: "Report after a fix" } },
];

export function stateById(id: string | null): State | undefined {
  return states.find((s) => s.id === id);
}
