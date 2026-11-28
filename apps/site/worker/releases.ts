// GET /api/releases/latest: the latest release's version and the SHA-256 of
// each file, read from its SHA256SUMS. The download page shows the checksum
// of the installer it offers. GitHub's download hosts send no CORS headers,
// so the browser cannot read SHA256SUMS itself; the Worker does, and caches it.
import { json, type Env } from "./util";

const TTL = 600;

export async function latestRelease(env: Env, ctx: ExecutionContext): Promise<Response> {
  const cache = caches.default;
  const key = new Request("https://cache.getlockpick.com/api/releases/latest");
  const hit = await cache.match(key);
  if (hit) return hit;

  const repo = env.RELEASES_REPO || "lockpickhq/lockpick-releases";
  const headers = { "User-Agent": "getlockpick.com" };
  try {
    // .../releases/latest/download/X redirects to .../releases/download/vX.Y.Z/X: the tag comes from there.
    const first = await fetch(`https://github.com/${repo}/releases/latest/download/SHA256SUMS`, { headers, redirect: "manual" });
    const location = first.headers.get("Location") ?? "";
    const version = /\/releases\/download\/v([^/]+)\//.exec(location)?.[1];
    if (!version) return json({ ok: false, error: "no_release" }, 502, { "Cache-Control": "public, max-age=60" });
    const sums = await fetch(location, { headers });
    if (!sums.ok) return json({ ok: false, error: "no_checksums" }, 502, { "Cache-Control": "public, max-age=60" });
    const files: Record<string, string> = {};
    for (const line of (await sums.text()).split("\n")) {
      const m = /^([0-9a-f]{64})\s+\*?(\S+)$/.exec(line.trim());
      if (m) files[m[2]] = m[1];
    }
    const res = json({ ok: true, version, files }, 200, { "Cache-Control": `public, max-age=${TTL}` });
    ctx.waitUntil(cache.put(key, res.clone()));
    return res;
  } catch (e) {
    console.error("releases", e);
    return json({ ok: false, error: "unreachable" }, 502);
  }
}
