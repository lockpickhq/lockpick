// SPDX-License-Identifier: AGPL-3.0-only
//! Where code runs: the server/browser boundary of the common frameworks.
//!
//! The project loader marks Vite `src/` files and `"use client"` files as
//! browser code. Several frameworks keep files inside those folders on the
//! server, by file name, folder or marker. A server-only file is never
//! browser code, whatever folder it is in:
//!
//! - file names: `*.server.ts` (Remix, TanStack Start, Lovable's
//!   `client.server.ts`), SvelteKit `+page.server.ts` / `+server.ts`;
//! - folders: `server/` (Nuxt, Nitro, `src/server/`), `api/` (Next.js, Vercel),
//!   `supabase/functions/`, `netlify/functions/`, `netlify/edge-functions/`
//!   and a top-level `functions/` folder (Firebase, Cloudflare Pages);
//! - markers: `import "server-only"`, a top-level `"use server"` directive,
//!   TanStack Start's `createServerFn` / `createServerFileRoute`.
//!
//! Build output and served static folders (`dist/`, `public/`, ...) are
//! always browser code, so their paths never count as server-only. Content
//! markers are checked by detectors that already skip build output.

use crate::project::{is_bundle_path, SERVED_DIRS};
use regex::Regex;
use std::sync::OnceLock;

const CODE_EXTS: &[&str] = &[
    "js", "jsx", "mjs", "cjs", "ts", "tsx", "mts", "cts", "vue", "svelte",
];

/// Folders whose code the framework or host runs only on the server.
const SERVER_DIRS: &[&str] = &["server", "api"];

/// Path-only check: does this file name or folder keep it on the server?
pub fn server_only_path(rel: &str) -> bool {
    if is_bundle_path(rel) || is_served(rel) {
        return false;
    }
    let parts: Vec<&str> = rel.split('/').collect();
    let (dirs, name) = parts.split_at(parts.len().saturating_sub(1));
    let name = name.first().copied().unwrap_or("").to_ascii_lowercase();
    if let Some((stem, ext)) = name.rsplit_once('.') {
        if CODE_EXTS.contains(&ext) && (stem.ends_with(".server") || stem == "+server") {
            return true;
        }
    }
    dirs.iter().any(|d| SERVER_DIRS.contains(d))
        || dirs.windows(2).any(|w| {
            matches!(
                (w[0], w[1]),
                ("supabase", "functions") | ("netlify", "functions" | "edge-functions")
            )
        })
        || dirs.first() == Some(&"functions")
}

/// Content check: is this file explicitly marked as server code?
pub fn server_only_content(content: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(concat!(
            // import "server-only";
            r#"(?m)^\s*import\s+["']server-only["']"#,
            // "use server" as the file's first statement (comments allowed).
            r#"|\A\s*(?:(?://[^\n]*\n|/\*(?s:.*?)\*/)\s*)*["']use server["']"#,
            // TanStack Start server functions and server routes.
            r"|\bcreateServer(?:Fn|FileRoute|OnlyFn)\s*\(",
        ))
        .unwrap()
    })
    .is_match(content)
}

/// Served as-is to browsers (`public/`, `static/`, `www/`).
fn is_served(rel: &str) -> bool {
    let parts: Vec<&str> = rel.split('/').collect();
    parts[..parts.len().saturating_sub(1)]
        .iter()
        .any(|p| SERVED_DIRS.contains(p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_paths() {
        for p in [
            "src/integrations/supabase/client.server.ts",
            "app/routes/admin.server.tsx",
            "src/routes/+page.server.ts",
            "src/routes/api/+server.ts",
            "server/api/users.ts",
            "src/server/db.ts",
            "src/api/admin.ts",
            "supabase/functions/admin-delete-user/index.ts",
            "netlify/functions/hook.mjs",
            "netlify/edge-functions/geo.ts",
            "functions/src/index.ts",
        ] {
            assert!(server_only_path(p), "{p}");
        }
        for p in [
            "src/lib/admin.ts",
            "src/lib/serverStatus.ts",
            "src/components/ServerList.tsx",
            "src/server.config.json",
            "src/lib/functions/format.ts",
            "dist/server/index.js",
            "public/api/data.js",
            ".next/static/chunks/api/app.js",
        ] {
            assert!(!server_only_path(p), "{p}");
        }
    }

    #[test]
    fn server_markers() {
        assert!(server_only_content(
            "import 'server-only';\nexport const a = 1;"
        ));
        assert!(server_only_content(
            "// actions\n\"use server\";\nexport async function a() {}"
        ));
        assert!(server_only_content(
            "export const del = createServerFn({ method: 'POST' }).handler(async () => {});"
        ));
        assert!(!server_only_content("const s = 'use server';"));
        assert!(!server_only_content(
            "\"use client\";\nexport default function A() {}"
        ));
        assert!(!server_only_content("// createServerFn is not used here"));
    }
}
