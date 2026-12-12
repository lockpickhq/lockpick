// The waitlist (Pro, Team) and Enterprise contact forms.
//
// Order of checks: same-origin JSON post of a sane size -> rate limit per IP ->
// honeypot -> field validation -> Turnstile -> write to D1 -> afterSubmit hook.
import { afterSubmit } from "./notify";
import { hmacHex, json, type Env } from "./util";

export type Kind = "waitlist" | "contact";

/** Version of the consent text shown next to the checkbox (src/i18n.ts, forms.consent). */
export const CONSENT_VERSION = "2026-11-28";

const MAX_BODY = 8 * 1024;
const EMAIL = /^[^\s@<>()[\]\\,;:"]{1,64}@[A-Za-z0-9](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?(?:\.[A-Za-z0-9](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?)+$/;

export const options = {
  plan: ["pro", "team"],
  projects: ["1", "2-5", "6-20", "20+"],
  size: ["1-10", "11-50", "51-200", "201-1000", "1000+"],
  lang: ["en", "pt"],
} as const;

export interface Lead {
  kind: Kind;
  email: string;
  plan: string;
  name: string | null;
  company: string | null;
  projects: string | null;
  size: string | null;
  message: string | null;
  lang: string;
}

type Errors = Record<string, "required" | "invalid" | "too_long">;

const str = (v: unknown) => (typeof v === "string" ? v.replace(/[\u0000-\u0008\u000b\u000c\u000e-\u001f\u007f]/g, "").trim() : "");

export function validate(kind: Kind, body: Record<string, unknown>): { lead?: Lead; errors: Errors } {
  const errors: Errors = {};
  const field = (name: string, max: number, required = false) => {
    const v = str(body[name]);
    if (!v) { if (required) errors[name] = "required"; return null; }
    if (v.length > max) { errors[name] = "too_long"; return null; }
    return v;
  };
  const choice = (name: keyof typeof options, required = false) => {
    const v = str(body[name]);
    if (!v) { if (required) errors[name] = "required"; return null; }
    if (!(options[name] as readonly string[]).includes(v)) { errors[name] = "invalid"; return null; }
    return v;
  };

  const email = field("email", 254, true);
  if (email && !EMAIL.test(email)) errors.email = "invalid";
  const lang = choice("lang") ?? "en";
  if (body.consent !== true) errors.consent = "required";

  let lead: Lead;
  if (kind === "waitlist") {
    lead = {
      kind, email: email?.toLowerCase() ?? "", plan: choice("plan", true) ?? "",
      name: field("name", 100), company: field("company", 120), projects: choice("projects"),
      size: null, message: null, lang,
    };
  } else {
    lead = {
      kind, email: email?.toLowerCase() ?? "", plan: "enterprise",
      name: field("name", 100, true), company: field("company", 120, true), projects: null,
      size: choice("size", true), message: field("message", 2000, true), lang,
    };
  }
  return Object.keys(errors).length ? { errors } : { lead, errors };
}

async function rateLimited(request: Request, env: Env): Promise<boolean> {
  const limit = Number(env.RATE_LIMIT_PER_HOUR) || 8;
  const ip = request.headers.get("CF-Connecting-IP") ?? "unknown";
  const now = Math.floor(Date.now() / 1000);
  const hour = Math.floor(now / 3600);
  // Only a keyed hash of the IP and the hour is stored, and only until the hour is over.
  const key = await hmacHex(env.ADMIN_TOKEN || "lockpick-rate-limit", `${ip}|${hour}`);
  const [, row] = await env.DB.batch([
    env.DB.prepare("DELETE FROM rate_limits WHERE expires_at < ?").bind(now),
    env.DB.prepare(
      "INSERT INTO rate_limits (key, hits, expires_at) VALUES (?, 1, ?) ON CONFLICT (key) DO UPDATE SET hits = hits + 1 RETURNING hits",
    ).bind(key, (hour + 1) * 3600),
  ]);
  const hits = (row.results[0] as { hits: number } | undefined)?.hits ?? 1;
  return hits > limit;
}

async function turnstileOk(token: unknown, request: Request, env: Env): Promise<boolean> {
  if (!env.TURNSTILE_SECRET) {
    // Fail closed: with a site key configured (production), a missing secret
    // must block the forms, never silently let bots through. Only local dev
    // and tests run with neither.
    if (env.TURNSTILE_SITE_KEY) {
      console.error("TURNSTILE_SECRET is not set but TURNSTILE_SITE_KEY is: rejecting form posts");
      return false;
    }
    return true;
  }
  if (typeof token !== "string" || !token || token.length > 2048) return false;
  const form = new FormData();
  form.append("secret", env.TURNSTILE_SECRET);
  form.append("response", token);
  const ip = request.headers.get("CF-Connecting-IP");
  if (ip) form.append("remoteip", ip);
  try {
    const r = await fetch("https://challenges.cloudflare.com/turnstile/v0/siteverify", { method: "POST", body: form });
    const out = (await r.json()) as { success?: boolean; "error-codes"?: string[] };
    if (!out.success) console.log("turnstile rejected", out["error-codes"]);
    return out.success === true;
  } catch (e) {
    console.error("turnstile unreachable", e);
    return false;
  }
}

/** The body as text, or null when it is longer than max bytes (stops reading at the limit). */
async function readCapped(request: Request, max: number): Promise<string | null> {
  if (Number(request.headers.get("Content-Length") ?? 0) > max) return null;
  if (!request.body) return "";
  const reader = request.body.getReader();
  const chunks: Uint8Array[] = [];
  let size = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    size += value.byteLength;
    if (size > max) {
      await reader.cancel();
      return null;
    }
    chunks.push(value);
  }
  const all = new Uint8Array(size);
  let at = 0;
  for (const c of chunks) {
    all.set(c, at);
    at += c.byteLength;
  }
  return new TextDecoder().decode(all);
}

export async function handleForm(kind: Kind, request: Request, env: Env, ctx: ExecutionContext): Promise<Response> {
  const url = new URL(request.url);
  const origin = request.headers.get("Origin");
  if (origin && origin !== url.origin) return json({ ok: false, error: "origin" }, 403);
  if (!(request.headers.get("Content-Type") ?? "").toLowerCase().startsWith("application/json")) {
    return json({ ok: false, error: "content_type" }, 415);
  }
  // Read at most MAX_BODY bytes: a large or chunked body is refused without being buffered whole.
  const raw = await readCapped(request, MAX_BODY);
  if (raw === null) return json({ ok: false, error: "too_large" }, 413);

  if (await rateLimited(request, env)) return json({ ok: false, error: "rate_limited" }, 429, { "Retry-After": "3600" });

  let body: Record<string, unknown>;
  try {
    const parsed: unknown = JSON.parse(raw);
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) throw new Error("not an object");
    body = parsed as Record<string, unknown>;
  } catch {
    return json({ ok: false, error: "bad_json" }, 400);
  }

  // Honeypot: people never see the "website" field. Bots that fill it get a
  // normal-looking success and nothing is stored.
  if (str(body.website)) return json({ ok: true });

  const { lead, errors } = validate(kind, body);
  if (!lead) return json({ ok: false, error: "invalid", fields: errors }, 422);

  if (!(await turnstileOk(body.turnstileToken, request, env))) return json({ ok: false, error: "captcha" }, 403);

  const now = new Date().toISOString();
  const values = [lead.kind, lead.email, lead.plan, lead.name, lead.company, lead.projects, lead.size, lead.message, lead.lang, CONSENT_VERSION, now, now];
  if (kind === "waitlist") {
    // Signing up twice for the same plan updates the entry instead of adding one.
    await env.DB.prepare(
      `INSERT INTO leads (kind, email, plan, name, company, projects, size, message, lang, consent_version, created_at, updated_at)
       VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
       ON CONFLICT (email, plan) WHERE kind = 'waitlist' DO UPDATE SET
         name = COALESCE(excluded.name, name), company = COALESCE(excluded.company, company),
         projects = COALESCE(excluded.projects, projects), lang = excluded.lang,
         consent_version = excluded.consent_version, updated_at = excluded.updated_at`,
    ).bind(...values).run();
  } else {
    await env.DB.prepare(
      `INSERT INTO leads (kind, email, plan, name, company, projects, size, message, lang, consent_version, created_at, updated_at)
       VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)`,
    ).bind(...values).run();
  }

  ctx.waitUntil(afterSubmit(lead, env).catch((e) => console.error("afterSubmit", e)));
  return json({ ok: true });
}
