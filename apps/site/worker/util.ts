export interface Env {
  ASSETS: Fetcher;
  DB: D1Database;
  /** Turnstile site key (public). Unset: the forms show no widget. */
  TURNSTILE_SITE_KEY?: string;
  /** Turnstile secret. Unset: the check is skipped (local dev); set it in production. */
  TURNSTILE_SECRET?: string;
  /** Bearer token for /api/admin/*. Unset: the admin routes always answer 401. */
  ADMIN_TOKEN?: string;
  /** Form posts allowed per IP per hour (default 8). */
  RATE_LIMIT_PER_HOUR?: string;
  /** Public repository with the release downloads (default lockpickhq/lockpick-releases). */
  RELEASES_REPO?: string;
}

// Worker responses do not get the headers of public/_headers, so they carry their own.
const base = {
  "Content-Security-Policy": "default-src 'none'; frame-ancestors 'none'",
  "X-Content-Type-Options": "nosniff",
  "Referrer-Policy": "strict-origin-when-cross-origin",
  "Strict-Transport-Security": "max-age=31536000; includeSubDomains",
  "Cross-Origin-Resource-Policy": "same-origin",
};

export function json(body: unknown, status = 200, headers: Record<string, string> = {}): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "Content-Type": "application/json; charset=utf-8", "Cache-Control": "no-store", ...base, ...headers },
  });
}

export function text(body: string, status: number, headers: Record<string, string> = {}): Response {
  return new Response(body, { status, headers: { "Content-Type": "text/plain; charset=utf-8", "Cache-Control": "no-store", ...base, ...headers } });
}

export async function sha256(s: string): Promise<ArrayBuffer> {
  return crypto.subtle.digest("SHA-256", new TextEncoder().encode(s));
}

export async function hmacHex(key: string, msg: string): Promise<string> {
  const k = await crypto.subtle.importKey("raw", new TextEncoder().encode(key), { name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
  const sig = await crypto.subtle.sign("HMAC", k, new TextEncoder().encode(msg));
  return [...new Uint8Array(sig)].map((b) => b.toString(16).padStart(2, "0")).join("");
}

/** Constant-time comparison of two strings (compares their SHA-256). */
export async function safeEqual(a: string, b: string): Promise<boolean> {
  const [x, y] = await Promise.all([sha256(a), sha256(b)]);
  return crypto.subtle.timingSafeEqual(x, y);
}
