// SPDX-License-Identifier: AGPL-3.0-only
// The engine's texts mark code with backticks. Split them so the screens can
// draw the code as code, with no HTML built from text.

export function chunks(text: string): { code: boolean; s: string }[] {
  return text
    .split(/(`[^`]+`)/)
    .filter(Boolean)
    .map((s) => (s.startsWith("`") && s.endsWith("`") ? { code: true, s: s.slice(1, -1) } : { code: false, s }));
}

/** The engine's "how to fix" names the CLI command; in the app that is the "Fix all" button. */
export function inApp(text: string, lang: "pt" | "en"): string {
  return text.replace(/(\bO |\bo )?`?lockpick fix`?/g, (_, article: string | undefined, at: number) => {
    const start = article ? article[0] === "O" : at === 0 || /\.\s$/.test(text.slice(0, at));
    const said = lang === "pt" ? "o botão Corrigir tudo" : "the Fix all button";
    return start ? said[0].toUpperCase() + said.slice(1) : said;
  });
}
