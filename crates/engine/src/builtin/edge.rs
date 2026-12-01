// SPDX-License-Identifier: AGPL-3.0-only
//! Supabase Edge Functions: who may call them, and with which rights.
//!
//! A function lives in `supabase/functions/<name>/` and may import helpers
//! from `supabase/functions/_shared/`. The Supabase gateway checks only that
//! a request carries a valid JWT, and the public anon key is one, so the
//! gateway alone never tells a visitor from a user. The function's code has
//! to look at the caller itself (`auth.getUser()`, `auth.getClaims()`, a JWT
//! library), or verify a webhook signature or a shared secret.

use crate::i18n::L;
use crate::model::{Finding, Severity};
use crate::project::{FileKind, Project, SourceFile};
use crate::rule::CompiledRule;
use crate::scan::new_finding;
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

/// One Edge Function: its own files and the `_shared` files they import.
struct Function<'a> {
    /// `supabase/functions` folder that holds it.
    root: String,
    name: String,
    own: Vec<&'a SourceFile>,
    shared: Vec<&'a SourceFile>,
}

struct Res {
    admin: Regex,
    writes: Regex,
    user_check: Regex,
    signature: Regex,
    shared_secret: Regex,
    privileged: Regex,
    self_target: Regex,
    role_check: Regex,
    import: Regex,
    guard_name: Regex,
}

fn res() -> &'static Res {
    static RES: OnceLock<Res> = OnceLock::new();
    RES.get_or_init(|| Res {
        admin: Regex::new(
            r#"(?i)service_?role|SUPABASE_SECRET_KEY|\bsb_secret_|\.auth\.admin\."#,
        )
        .unwrap(),
        writes: Regex::new(
            r"\.auth\.admin\.|\.(?:delete|update|upsert|insert)\s*\(|\.rpc\s*\(|\.storage\s*\.from\(",
        )
        .unwrap(),
        user_check: Regex::new(
            r"\.auth\.(?:getUser|getClaims)\s*\(|\bjwtVerify\s*\(|\bjwt\.verify\s*\(|\bverifyJwt\w*\s*\(|\bverify(?:Token|Jwt|JWT)\s*\(",
        )
        .unwrap(),
        signature: Regex::new(
            r"(?i)\bconstructEvent(?:Async)?\s*\(|\bcreateHmac\s*\(|crypto\.subtle\.(?:verify|sign)\s*\(|timingSafeEqual|\bverify(?:Webhook|Signature|Header)\w*\s*\(|\bvalidate(?:Webhook|Signature)\w*\s*\(|\bwebhooks?\.verify\s*\(|new\s+Webhook\s*\(",
        )
        .unwrap(),
        shared_secret: Regex::new(
            r#"(?is)headers\.get\(\s*["'](?:authorization|x-[a-z0-9-]+)["']\s*\).{0,400}?(?:===|!==)|(?:===|!==).{0,400}?headers\.get\(\s*["'](?:authorization|x-[a-z0-9-]+)["']\s*\)"#,
        )
        .unwrap(),
        privileged: Regex::new(
            r"\.auth\.admin\.(deleteUser|updateUserById|createUser|inviteUserByEmail|generateLink|listUsers)\s*\(\s*([^,)]*)",
        )
        .unwrap(),
        self_target: Regex::new(
            r"^(?:\w+\.)*(?:user|caller|authUser|currentUser|me|claims)\??\.(?:id|sub)$",
        )
        .unwrap(),
        role_check: Regex::new(
            r#"(?i)\brole\b|\bis_?admin\b|app_metadata|user_roles|\bhas_role\b|\bpermissions?\b|\bisSuperAdmin\b"#,
        )
        .unwrap(),
        import: Regex::new(
            r#"import\s*(?:\{([^}]*)\}|(\w+))[^;'"]*?from\s*["']([^"']*_shared/[^"']+)["']"#,
        )
        .unwrap(),
        guard_name: Regex::new(r"(?i)auth|user|verify|require|guard|session|claims|caller|admin")
            .unwrap(),
    })
}

fn is_code(f: &SourceFile) -> bool {
    f.kind == FileKind::Code && !f.in_bundle
}

/// `.../supabase/functions/<name>/...` -> ("<...>/supabase/functions", name).
fn function_of(rel: &str) -> Option<(String, String)> {
    let parts: Vec<&str> = rel.split('/').collect();
    let i = parts
        .windows(2)
        .position(|w| w[0] == "supabase" && w[1] == "functions")?;
    let name = *parts.get(i + 2)?;
    // Needs a file inside the function folder, not a file next to it.
    if parts.len() < i + 4 {
        return None;
    }
    Some((parts[..i + 2].join("/"), name.to_string()))
}

fn is_test(rel: &str) -> bool {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    name.contains(".test.") || name.contains(".spec.") || rel.contains("/tests/")
}

/// `../_shared/auth.ts` imported from `supabase/functions/x/index.ts`.
fn resolve(from: &str, spec: &str) -> String {
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for seg in spec.split('/') {
        match seg {
            "." | "" => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    parts.join("/")
}

fn functions(project: &Project) -> Vec<Function<'_>> {
    let mut map: BTreeMap<(String, String), Vec<&SourceFile>> = BTreeMap::new();
    for f in project
        .files
        .iter()
        .filter(|f| is_code(f) && !is_test(&f.rel))
    {
        if let Some((root, name)) = function_of(&f.rel) {
            if !name.starts_with('_') && !name.starts_with('.') {
                map.entry((root, name)).or_default().push(f);
            }
        }
    }
    map.into_iter()
        .map(|((root, name), own)| {
            let mut seen = BTreeSet::new();
            let shared = own
                .iter()
                .flat_map(|f| {
                    res()
                        .import
                        .captures_iter(&f.content)
                        .map(|c| resolve(&f.rel, &c[3]))
                })
                .filter(|rel| seen.insert(rel.clone()))
                .filter_map(|rel| project.file(&rel))
                .collect();
            Function {
                root,
                name,
                own,
                shared,
            }
        })
        .collect()
}

/// How a function decides who is calling.
#[derive(Default)]
struct Checks {
    /// Looks up the calling user from their JWT.
    user: bool,
    /// Verifies a webhook signature or compares a shared secret.
    signed: bool,
}

impl Function<'_> {
    fn any(&self, re: &Regex) -> bool {
        self.own
            .iter()
            .chain(&self.shared)
            .any(|f| re.is_match(&f.content))
    }

    /// Checks done by the function's own code, or by a `_shared` helper it
    /// imports and calls (`requireUser(req)`).
    fn checks(&self) -> Checks {
        let r = res();
        let own = |re: &Regex| self.own.iter().any(|f| re.is_match(&f.content));
        let mut c = Checks {
            user: own(&r.user_check),
            signed: own(&r.signature) || own(&r.shared_secret),
        };
        for f in &self.own {
            for cap in r.import.captures_iter(&f.content) {
                let Some(helper) = self
                    .shared
                    .iter()
                    .find(|s| s.rel == resolve(&f.rel, &cap[3]))
                else {
                    continue;
                };
                let names: Vec<&str> = match (cap.get(1), cap.get(2)) {
                    (Some(list), _) => list
                        .as_str()
                        .split(',')
                        .filter_map(|n| n.split(" as ").last())
                        .map(str::trim)
                        .filter(|n| !n.is_empty())
                        .collect(),
                    (_, Some(default)) => vec![default.as_str()],
                    _ => Vec::new(),
                };
                let called = names.iter().any(|n| {
                    r.guard_name.is_match(n)
                        && Regex::new(&format!(r"\b{}\s*\(", regex::escape(n)))
                            .is_ok_and(|re| re.is_match(&f.content))
                });
                if called {
                    c.user |= r.user_check.is_match(&helper.content);
                    c.signed |= r.signature.is_match(&helper.content)
                        || r.shared_secret.is_match(&helper.content);
                }
            }
        }
        c
    }

    /// Where to point: the first match in the function's own files, else
    /// its first file.
    fn locate(&self, re: &Regex) -> (&SourceFile, usize) {
        self.own
            .iter()
            .find_map(|f| re.find(&f.content).map(|m| (*f, m.start())))
            .or_else(|| {
                // The admin client comes from a `_shared` import.
                self.own
                    .iter()
                    .find_map(|f| res().import.find(&f.content).map(|m| (*f, m.start())))
            })
            .unwrap_or((self.own[0], 0))
    }
}

/// Edge Functions that use the service_role key without checking the caller.
pub fn admin_without_caller_check(rule: &CompiledRule, project: &Project) -> Vec<Finding> {
    let r = res();
    let mut out = Vec::new();
    for func in functions(project) {
        if !func.any(&r.admin) {
            continue;
        }
        let checks = func.checks();
        let name = &func.name;
        if checks.signed {
            continue;
        }
        if !checks.user {
            let (file, at) = func.locate(&r.admin);
            let mut f = new_finding(rule, file, at, None);
            let writes = func.any(&r.writes);
            f.severity = if writes {
                Severity::Critical
            } else {
                Severity::High
            };
            f.message = Some(L::new(
                format!("Edge Function `{name}` runs with the service_role key and never checks who is calling."),
                format!("A Edge Function `{name}` roda com a chave service_role e nunca confere quem está chamando."),
            ));
            f.evidence = Some(L::new(
                format!("The anon key from your site is enough to call it: curl -X POST 'https://<project>.supabase.co/functions/v1/{name}' -H 'Authorization: Bearer <anon key>'"),
                format!("A chave anon do seu site basta para chamá-la: curl -X POST 'https://<projeto>.supabase.co/functions/v1/{name}' -H 'Authorization: Bearer <chave anon>'"),
            ));
            f.meta.insert("function".into(), name.clone());
            f.meta
                .insert("anchor".into(), format!("{}/{name}", func.root));
            out.push(f);
            continue;
        }
        // Logged-in users only, but any of them may act on any account.
        let open_admin = func.own.iter().find_map(|file| {
            r.privileged
                .captures_iter(&file.content)
                .find(|c| !r.self_target.is_match(c[2].trim()))
                .map(|c| (*file, c.get(0).unwrap().start(), c[1].to_string()))
        });
        if let Some((file, at, op)) = open_admin {
            if func.any(&r.role_check) {
                continue;
            }
            let mut f = new_finding(rule, file, at, None);
            f.severity = Severity::High;
            f.message = Some(L::new(
                format!("Edge Function `{name}` lets any logged-in user call `auth.admin.{op}` on any account: it checks that a user is logged in, not that they are an admin."),
                format!("A Edge Function `{name}` deixa qualquer usuário logado chamar `auth.admin.{op}` em qualquer conta: ela confere que há alguém logado, não que é um admin."),
            ));
            f.meta.insert("function".into(), name.clone());
            f.meta
                .insert("anchor".into(), format!("{}/{name}", func.root));
            out.push(f);
        }
    }
    out
}

/// `[functions.<name>] verify_jwt = false` in `config.toml`, and
/// `supabase functions deploy ... --no-verify-jwt` in scripts.
fn verify_jwt_settings(project: &Project) -> Vec<(&SourceFile, usize, Option<String>, String)> {
    static RES: OnceLock<(Regex, Regex, Regex)> = OnceLock::new();
    let (section, off, deploy) = RES.get_or_init(|| {
        (
            Regex::new(
                r#"^\s*\[\s*functions\s*\.\s*(?:"([^"]+)"|'([^']+)'|([A-Za-z0-9_-]+))\s*\]"#,
            )
            .unwrap(),
            Regex::new(r"^\s*verify_jwt\s*=\s*false\b").unwrap(),
            // Stops at a quote too: the command often sits in a JSON string.
            Regex::new(r#"supabase\s+functions\s+deploy\b([^\n&|;"'`]*)"#).unwrap(),
        )
    });
    let mut out = Vec::new();
    for f in project.files.iter().filter(|f| !f.in_bundle) {
        let lower = f.rel.to_ascii_lowercase();
        if lower.ends_with("supabase/config.toml") || lower == "config.toml" {
            let root = match f.rel.rsplit_once('/') {
                Some((dir, _)) => format!("{dir}/functions"),
                None => "functions".to_string(),
            };
            let mut current: Option<String> = None;
            let mut pos = 0;
            for line in f.content.split_inclusive('\n') {
                if line.trim_start().starts_with('[') {
                    current = section.captures(line).and_then(|c| {
                        c.get(1)
                            .or(c.get(2))
                            .or(c.get(3))
                            .map(|m| m.as_str().to_string())
                    });
                } else if let (Some(name), true) = (&current, off.is_match(line)) {
                    let lead = line.len() - line.trim_start().len();
                    out.push((f, pos + lead, Some(name.clone()), root.clone()));
                }
                pos += line.len();
            }
        } else if matches!(f.kind, FileKind::Code | FileKind::Other) {
            for c in deploy.captures_iter(&f.content) {
                let args: Vec<&str> = c[1].split_whitespace().collect();
                if !args.contains(&"--no-verify-jwt") {
                    continue;
                }
                const VALUE_FLAGS: &[&str] = &[
                    "--project-ref",
                    "--import-map",
                    "--workdir",
                    "--env-file",
                    "--entrypoint",
                    "--static",
                ];
                let mut names = Vec::new();
                for (i, a) in args.iter().enumerate() {
                    let after_value_flag = i > 0 && VALUE_FLAGS.contains(&args[i - 1]);
                    let a = a.trim_matches(['"', '\'']);
                    if !a.starts_with('-') && !after_value_flag && !a.is_empty() {
                        names.push(a.to_string());
                    }
                }
                let at = c.get(0).unwrap().start();
                if names.is_empty() {
                    out.push((f, at, None, String::new()));
                }
                for n in names {
                    out.push((f, at, Some(n), String::new()));
                }
            }
        }
    }
    out
}

/// Functions deployed without the JWT check whose code checks nothing else.
pub fn verify_jwt_off(rule: &CompiledRule, project: &Project) -> Vec<Finding> {
    let all = functions(project);
    let mut out = Vec::new();
    for (file, at, name, root) in verify_jwt_settings(project) {
        let targets: Vec<&Function> = all
            .iter()
            .filter(|f| match &name {
                Some(n) => &f.name == n && (root.is_empty() || f.root == root),
                None => true,
            })
            .collect();
        let label = name.clone().unwrap_or_else(|| "*".into());
        if targets.is_empty() {
            if name.is_none() {
                continue;
            }
            let mut f = new_finding(rule, file, at, None);
            f.severity = Severity::Medium;
            f.message = Some(L::new(
                format!("JWT verification is off for Edge Function `{label}`, and its code is not in this folder, so Lockpick cannot tell whether it checks the caller."),
                format!("A verificação de JWT está desligada para a Edge Function `{label}` e o código dela não está nesta pasta, então o Lockpick não consegue saber se ela confere quem chama."),
            ));
            f.meta.insert("function".into(), label.clone());
            f.meta.insert("anchor".into(), label);
            out.push(f);
            continue;
        }
        let open: Vec<&&Function> = targets
            .iter()
            .filter(|func| {
                let c = func.checks();
                !c.user && !c.signed
            })
            .collect();
        if open.is_empty() {
            continue;
        }
        let names: Vec<&str> = open.iter().map(|f| f.name.as_str()).collect();
        let list = names.join(", ");
        let admin = open.iter().any(|f| f.any(&res().admin));
        let mut f = new_finding(rule, file, at, None);
        f.severity = if admin {
            Severity::Critical
        } else {
            rule.rule.severity
        };
        f.message = Some(L::new(
            format!("JWT verification is off for `{list}`, and the code checks neither a logged-in user nor a webhook signature: anyone on the internet can call it."),
            format!("A verificação de JWT está desligada para `{list}` e o código não confere nem um usuário logado nem a assinatura de um webhook: qualquer pessoa na internet pode chamá-la."),
        ));
        if admin {
            f.evidence = Some(L::new(
                "It also uses the service_role key, so every call runs with full access to the database.",
                "Ela ainda usa a chave service_role, então toda chamada roda com acesso total ao banco.",
            ));
        }
        f.meta.insert("function".into(), list.clone());
        f.meta.insert("anchor".into(), format!("{label}:{list}"));
        out.push(f);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths() {
        assert_eq!(
            function_of("supabase/functions/admin-delete-user/index.ts"),
            Some(("supabase/functions".into(), "admin-delete-user".into()))
        );
        assert_eq!(
            function_of("apps/api/supabase/functions/x/lib/a.ts"),
            Some(("apps/api/supabase/functions".into(), "x".into()))
        );
        assert_eq!(function_of("supabase/functions/import_map.json"), None);
        assert_eq!(
            resolve("supabase/functions/x/index.ts", "../_shared/cors.ts"),
            "supabase/functions/_shared/cors.ts"
        );
    }

    #[test]
    fn self_targets() {
        let r = res();
        for s in ["user.id", "data.user.id", "userData.user?.id", "claims.sub"] {
            assert!(r.self_target.is_match(s), "{s}");
        }
        for s in ["userId", "body.user_id", "targetUser.id", "params.id"] {
            assert!(!r.self_target.is_match(s), "{s}");
        }
    }
}
