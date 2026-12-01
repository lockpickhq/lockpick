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
