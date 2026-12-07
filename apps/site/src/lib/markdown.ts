// Repository Markdown files (CHANGELOG.md, SECURITY.md) rendered on the site.
// Astro compiles them at build time; this fixes what only makes sense on
// GitHub: relative links point at the file in the repository.
import { GITHUB } from "../i18n";

export function repoHtml(html: string, from = ""): string {
  return html.replace(/(href)="(?!https?:|mailto:|#|\/)([^"]+)"/g, (_, attr, url) => {
    const target = new URL(url, `https://x/${from}`).pathname.slice(1);
    return `${attr}="${GITHUB}/blob/main/${target}"`;
  });
}

/** Splits rendered HTML at each <h1>; returns the parts after each heading. */
export function splitH1(html: string): string[] {
  return html.split(/<h1\b[^>]*>[\s\S]*?<\/h1>/).slice(1).map((s) => s.trim());
}
