// GET /api/admin/waitlist.csv: every form entry as CSV, for the owner.
//
// Needs `Authorization: Bearer <ADMIN_TOKEN>` (or `X-Admin-Token: <ADMIN_TOKEN>`).
// The token is never accepted in the query string, so it does not end up in
// logs or browser history. Without ADMIN_TOKEN configured the route always says 401.
// Optional: ?kind=waitlist|contact.
import { json, safeEqual, text, type Env } from "./util";

const columns = ["id", "kind", "email", "plan", "name", "company", "projects", "size", "message", "lang", "consent_version", "created_at", "updated_at"] as const;

async function authorized(request: Request, env: Env): Promise<boolean> {
  const expected = env.ADMIN_TOKEN ?? "";
  if (expected.length < 32) return false; // unset or too short to be safe: deny
  const header = request.headers.get("Authorization") ?? "";
  const given = header.startsWith("Bearer ") ? header.slice(7).trim() : (request.headers.get("X-Admin-Token") ?? "").trim();
  return given.length > 0 && (await safeEqual(given, expected));
}

/** A CSV cell. Cells that a spreadsheet would run as a formula get a leading quote. */
export function cell(v: unknown): string {
  let s = v == null ? "" : String(v);
  // After leading spaces too: some spreadsheets trim them, then run the formula.
  if (/^[=+\-@\t\r]/.test(s.trimStart())) s = `'${s}`;
  return /[",\r\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s;
}

export async function exportCsv(request: Request, env: Env): Promise<Response> {
  if (!(await authorized(request, env))) {
    return json({ ok: false, error: "unauthorized" }, 401, { "WWW-Authenticate": 'Bearer realm="lockpick-admin"' });
  }
  const kind = new URL(request.url).searchParams.get("kind");
  const stmt = kind === "waitlist" || kind === "contact"
    ? env.DB.prepare(`SELECT ${columns.join(", ")} FROM leads WHERE kind = ? ORDER BY id`).bind(kind)
    : env.DB.prepare(`SELECT ${columns.join(", ")} FROM leads ORDER BY id`);
  const { results } = await stmt.all<Record<string, unknown>>();
  const lines = [columns.join(","), ...results.map((r) => columns.map((c) => cell(r[c])).join(","))];
  const day = new Date().toISOString().slice(0, 10);
  return text(`﻿${lines.join("\r\n")}\r\n`, 200, {
    "Content-Type": "text/csv; charset=utf-8",
    "Content-Disposition": `attachment; filename="lockpick-leads-${day}.csv"`,
  });
}
