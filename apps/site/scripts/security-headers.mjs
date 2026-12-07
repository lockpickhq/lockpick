// The security headers every page must carry, shared by scripts/test-static.mjs
// (dist/_headers) and scripts/test-worker.mjs (the headers the Worker serves).

// dist/_headers -> [{ path, headers: { lowercased name: value }, detach: [names] }]
export function parseHeaders(text) {
  const rules = [];
  for (const line of text.split(/\r?\n/)) {
    if (!line.trim() || line.trim().startsWith("#")) continue;
    if (!/^\s/.test(line)) rules.push({ path: line.trim(), headers: {}, detach: [] });
    else if (line.trim().startsWith("!")) rules.at(-1).detach.push(line.trim().slice(1).trim().toLowerCase());
    else {
      const i = line.indexOf(":");
      rules.at(-1).headers[line.slice(0, i).trim().toLowerCase()] = line.slice(i + 1).trim();
    }
  }
  return rules;
}

// check(name, ok, detail) is the caller's reporter; get(name) reads one header.
// wasm: the docs (Pagefind search) may also have 'wasm-unsafe-eval' in script-src.
export function checkSecurityHeaders(get, check, where, { wasm = false } = {}) {
  const csp = get("content-security-policy") ?? "";
  const dir = Object.fromEntries(
    csp.split(";").map((d) => d.trim()).filter(Boolean).map((d) => { const [k, ...v] = d.split(/\s+/); return [k, v]; }),
  );
  check(`${where}: CSP present`, csp.length > 0);
  for (const bad of ["'unsafe-inline'", "'unsafe-eval'", "'unsafe-hashes'", " * "]) {
    check(`${where}: CSP has no ${bad.trim()}`, !csp.includes(bad), csp);
  }
  check(`${where}: default-src 'self'`, dir["default-src"]?.join(" ") === "'self'", csp);
  check(`${where}: frame-ancestors 'none'`, dir["frame-ancestors"]?.join(" ") === "'none'", csp);
  check(`${where}: object-src 'none'`, dir["object-src"]?.join(" ") === "'none'", csp);
  check(`${where}: base-uri 'none'`, dir["base-uri"]?.join(" ") === "'none'", csp);
  check(`${where}: form-action 'self'`, dir["form-action"]?.join(" ") === "'self'", csp);
  check(`${where}: script-src only self, hashes and Turnstile`,
    (dir["script-src"] ?? []).every((s) => s === "'self'" || (wasm && s === "'wasm-unsafe-eval'") || /^'sha256-[A-Za-z0-9+/=]+'$/.test(s) || s === "https://challenges.cloudflare.com"), csp);
  check(`${where}: style-src only self and hashes`,
    (dir["style-src"] ?? []).every((s) => s === "'self'" || /^'sha256-[A-Za-z0-9+/=]+'$/.test(s)), csp);
  const hsts = get("strict-transport-security") ?? "";
  const maxAge = Number(/max-age=(\d+)/.exec(hsts)?.[1] ?? 0);
  check(`${where}: HSTS max-age >= 1 year, includeSubDomains, preload`,
    maxAge >= 31536000 && /includeSubDomains/.test(hsts) && /preload/.test(hsts), hsts);
  check(`${where}: X-Content-Type-Options nosniff`, get("x-content-type-options") === "nosniff");
  check(`${where}: X-Frame-Options DENY`, get("x-frame-options") === "DENY");
  check(`${where}: Referrer-Policy strict-origin-when-cross-origin`, get("referrer-policy") === "strict-origin-when-cross-origin");
  check(`${where}: Permissions-Policy denies camera, microphone, geolocation`,
    ["camera=()", "microphone=()", "geolocation=()"].every((p) => (get("permissions-policy") ?? "").includes(p)));
  check(`${where}: Cross-Origin-Opener-Policy same-origin`, get("cross-origin-opener-policy") === "same-origin");
  return dir;
}

