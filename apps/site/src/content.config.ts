import { defineCollection } from "astro:content";
import { docsLoader } from "@astrojs/starlight/loaders";
import { docsSchema } from "@astrojs/starlight/schema";

// Starlight's docs: src/content/docs/docs/** -> /docs/**, src/content/docs/pt/docs/** -> /pt/docs/**.
export const collections = { docs: defineCollection({ loader: docsLoader(), schema: docsSchema() }) };
