// SPDX-License-Identifier: AGPL-3.0-only
// Names of ids the engine sends (categories, stacks, skip reasons) in the UI's language.

import { translate, type Lang } from "./i18n";
import type { CategoryId } from "./types";
import { CATEGORIES } from "./score";

export function catLabel(lang: Lang, id: string): string {
  return (CATEGORIES as string[]).includes(id) ? translate(lang, `cat.${id as CategoryId}`) : id;
}

/** Product names: the same in every language. */
const STACKS: Record<string, string> = {
  supabase: "Supabase",
  firebase: "Firebase",
  stripe: "Stripe",
  nextjs: "Next.js",
  node: "Node.js",
  postgres: "Postgres",
  vite: "Vite",
  expo: "Expo",
  nuxt: "Nuxt",
  deno: "Deno",
};

export function stackLabel(id: string): string {
  return STACKS[id] ?? id;
}
