// Creates the tables on the first request of each isolate, from the same file
// `wrangler d1 migrations apply` uses. Every statement is IF NOT EXISTS, so this
// is cheap and safe to repeat, and a brand-new database (wrangler provisions it
// on the first deploy) works without any manual step.
import schema from "../migrations/0001_leads.sql";
import type { Env } from "./util";

const statements = schema
  .replace(/--.*$/gm, "")
  .split(";")
  .map((s) => s.trim())
  .filter(Boolean);

let ready: Promise<unknown> | null = null;

export function ensureSchema(env: Env): Promise<unknown> {
  ready ??= env.DB.batch(statements.map((s) => env.DB.prepare(s))).catch((e) => {
    ready = null; // try again on the next request
    throw e;
  });
  return ready;
}
