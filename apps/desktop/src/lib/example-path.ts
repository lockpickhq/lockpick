// SPDX-License-Identifier: AGPL-3.0-only
// The path the start screen shows before any scan: what Lockpick finds in the
// example app it ships (rule LP-SUPA-001 on next-supabase-vulnerable). These are
// the engine's own words; lib/test/example-path.test.mjs compares them with the
// recorded engine output, so they cannot drift.

import type { PathStep } from "./types";

export const EXAMPLE_PATH: PathStep[] = [
  {
    kind: "entry",
    file: "lib/supabase.ts",
    line: 5,
    finding: null,
    text: {
      en: "Copies the Supabase anon key your app ships to every visitor's browser",
      pt: "Copia a chave anon do Supabase que seu app envia ao navegador de todo visitante",
    },
  },
  {
    kind: "weakness",
    file: "supabase/migrations/20240501120000_init.sql",
    line: 11,
    finding: null,
    text: {
      en: "Table `public.orders` has Row Level Security off",
      pt: "A tabela `public.orders` está com o Row Level Security desligado",
    },
  },
  {
    kind: "impact",
    file: null,
    line: null,
    finding: null,
    text: {
      en: "Reads and changes every row of `orders` through https://lkpkdemoexample00000.supabase.co/rest/v1/orders",
      pt: "Lê e altera todas as linhas de `orders` por https://lkpkdemoexample00000.supabase.co/rest/v1/orders",
    },
  },
];
