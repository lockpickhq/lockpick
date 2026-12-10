import { defineConfig } from "astro/config";
import starlight from "@astrojs/starlight";

// /docs (English) and /pt/docs (Portuguese) are Starlight (SW3); the rest of the
// site is plain Astro pages. Search is Pagefind: built here, runs in the browser.
const t = (en, pt) => ({ label: en, translations: { "pt-BR": pt } });

export default defineConfig({
  site: "https://getlockpick.com",
  build: { format: "preserve", inlineStylesheets: "always" },
  // Pages are files (download.html is served at /download): links without a slash.
  trailingSlash: "never",
  compressHTML: true,
  // No prefetch (Starlight turns it on for every link): a page makes no
  // request the reader did not ask for, and /chat none at all after it loads
  // (scripts/test-chat.mjs).
  prefetch: false,
  integrations: [
    starlight({
      title: { en: "Lockpick docs", "pt-BR": "Docs do Lockpick" },
      favicon: "/favicon.svg",
      defaultLocale: "root",
      locales: { root: { label: "English", lang: "en" }, pt: { label: "Português", lang: "pt-BR" } },
      social: [{ icon: "github", label: "GitHub", href: "https://github.com/lockpickhq/lockpick" }],
      editLink: { baseUrl: "https://github.com/lockpickhq/lockpick/edit/main/apps/site/" },
      customCss: ["@fontsource-variable/geist/wght.css", "@fontsource-variable/geist-mono/wght.css", "./src/styles/docs.css"],
      // The site has its own 404 page (src/pages/404.astro).
      disable404Route: true,
      // Dark by default on the docs too (0.3.2): own ThemeProvider and ThemeSelect.
      components: {
        SiteTitle: "./src/components/docs/SiteTitle.astro",
        ThemeProvider: "./src/components/docs/ThemeProvider.astro",
        ThemeSelect: "./src/components/docs/ThemeSelect.astro",
      },
      expressiveCode: { themes: ["github-dark", "github-light"], styleOverrides: { borderRadius: "0" } },
      sidebar: [
        { ...t("Start", "Começo"), items: [
          { slug: "docs" },
          { slug: "docs/install" },
          { slug: "docs/getting-started" },
        ] },
        { ...t("Use", "Uso"), items: [
          { slug: "docs/commands" },
          { slug: "docs/desktop" },
          { slug: "docs/config" },
          { slug: "docs/ci" },
          { slug: "docs/mcp" },
        ] },
        { ...t("Reference", "Referência"), items: [
          { slug: "docs/errors" },
          { label: "Rules", translations: { "pt-BR": "Regras" }, link: "/rules" },
          { slug: "docs/verify" },
          { slug: "docs/privacy" },
        ] },
      ],
    }),
  ],
});
