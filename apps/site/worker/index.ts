// The getlockpick.com Worker. Static files (dist/, with _headers and _redirects)
// are served by the assets binding without running this script; only /api/*
// reaches it (see run_worker_first in wrangler.jsonc).
//
//   POST /api/waitlist              Pro / Team waitlist        (forms.ts)
//   POST /api/contact               Enterprise contact         (forms.ts)
//   GET  /api/config                public form settings (Turnstile site key)
//   GET  /api/releases/latest       latest version + SHA-256 of each download
//   GET  /api/admin/waitlist.csv    export, needs ADMIN_TOKEN  (admin.ts)
import { handleForm } from "./forms";
import { exportCsv } from "./admin";
import { latestRelease } from "./releases";
import { ensureSchema } from "./schema";
import { json, type Env } from "./util";

export default {
  async fetch(request: Request, env: Env, ctx: ExecutionContext): Promise<Response> {
    const url = new URL(request.url);
    const route = `${request.method} ${url.pathname.replace(/\/+$/, "")}`;
    try {
      const needsDb = url.pathname.startsWith("/api/") && url.pathname !== "/api/config" && url.pathname !== "/api/releases/latest";
      // Branch previews have no D1 binding (see "previews" in wrangler.jsonc).
      if (needsDb && !env.DB) return json({ ok: false, error: "unavailable" }, 503);
      if (needsDb) await ensureSchema(env);
      switch (route) {
        case "POST /api/waitlist":
          return await handleForm("waitlist", request, env, ctx);
        case "POST /api/contact":
          return await handleForm("contact", request, env, ctx);
        case "GET /api/config":
          return json({ turnstileSiteKey: env.TURNSTILE_SITE_KEY || null }, 200, { "Cache-Control": "public, max-age=300" });
        case "GET /api/releases/latest":
          return await latestRelease(env, ctx);
        case "GET /api/admin/waitlist.csv":
          return await exportCsv(request, env);
      }
      if (url.pathname.startsWith("/api/")) {
        const known = ["/api/waitlist", "/api/contact", "/api/config", "/api/releases/latest", "/api/admin/waitlist.csv"];
        return known.includes(url.pathname) ? json({ ok: false, error: "method" }, 405) : json({ ok: false, error: "not_found" }, 404);
      }
      return env.ASSETS.fetch(request);
    } catch (e) {
      console.error("unhandled", route, e instanceof Error ? e.stack : e);
      return json({ ok: false, error: "server" }, 500);
    }
  },
};
