import { defineConfig } from "astro/config";

export default defineConfig({
  site: "https://getlockpick.com",
  build: { format: "preserve", inlineStylesheets: "always" },
  compressHTML: true,
});
