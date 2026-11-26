// SPDX-License-Identifier: AGPL-3.0-only
//! Suggested patches for common findings, verified by re-scanning.
//!
//! Fixers never touch the disk on their own: they build a [`FixPlan`] (new
//! file contents). The caller can show the diff, re-scan with the plan as an
//! overlay to prove the findings close, and only then write it.

use crate::i18n::L;
use crate::lang::{self, Grammar};
use crate::model::{Finding, Report};
use crate::project::{FileKind, LoadOptions, Project};
use crate::rule::builtin_rules;
use crate::scan::{scan, ScanOptions};
use crate::secrets;
use anyhow::{Context, Result};
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone)]
pub struct Patch {
    pub file: String,
    /// `None` when the patch creates the file.
    pub before: Option<String>,
    pub after: String,
    pub rules: BTreeSet<String>,
}

impl Patch {
    /// Unified diff, like `git diff`.
    pub fn diff(&self) -> String {
        let before = self.before.as_deref().unwrap_or("");
        let a = if self.before.is_some() {
            format!("a/{}", self.file)
        } else {
            "/dev/null".into()
        };
        similar::TextDiff::from_lines(before, &self.after)
            .unified_diff()
            .context_radius(3)
            .header(&a, &format!("b/{}", self.file))
            .to_string()
    }
}

/// Something the user still has to do by hand (rotate a key, redeploy...).
#[derive(Debug, Clone)]
pub struct Note {
    pub rule_id: String,
    pub text: L,
}

#[derive(Debug, Default)]
pub struct FixPlan {
    pub patches: Vec<Patch>,
    pub notes: Vec<Note>,
    /// Fingerprints of the findings the plan addresses.
    pub targeted: Vec<String>,
}

impl FixPlan {
    pub fn is_empty(&self) -> bool {
        self.patches.is_empty()
    }

    pub fn overlay(&self) -> BTreeMap<String, String> {
        self.patches
            .iter()
            .map(|p| (p.file.clone(), p.after.clone()))
            .collect()
    }

    /// Writes every patch to disk.
    pub fn apply(&self, root: &Path) -> Result<()> {
        for p in &self.patches {
            let path = root.join(&p.file);
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            std::fs::write(&path, &p.after).with_context(|| format!("writing {}", p.file))?;
        }
        Ok(())
    }
}

/// Before/after counts per rule, from a re-scan with the plan applied.
#[derive(Debug)]
pub struct Verification {
    pub after: Report,
    /// (rule id, findings before, findings after) for the rules touched.
    pub per_rule: Vec<(String, usize, usize)>,
}

struct Work<'a> {
    project: &'a Project,
    files: BTreeMap<String, (Option<String>, String, BTreeSet<String>)>,
}

impl<'a> Work<'a> {
    fn get(&self, rel: &str) -> Option<String> {
        self.files
            .get(rel)
            .map(|(_, cur, _)| cur.clone())
            .or_else(|| self.project.file(rel).map(|f| f.content.clone()))
    }

    fn set(&mut self, rel: &str, content: String, rule: &str) {
        let original = self.project.file(rel).map(|f| f.content.clone());
        let entry = self
            .files
            .entry(rel.to_string())
            .or_insert_with(|| (original, String::new(), BTreeSet::new()));
        entry.1 = content;
        entry.2.insert(rule.to_string());
    }

    /// Adds `NAME=` to `.env.example` next to the nearest package.json.
    fn document_env(&mut self, near: &str, name: &str, rule: &str) {
        let mut dir = near
            .rsplit_once('/')
            .map(|(d, _)| d.to_string())
            .unwrap_or_default();
        loop {
            let pkg = if dir.is_empty() {
                "package.json".to_string()
            } else {
                format!("{dir}/package.json")
            };
            if self.project.file(&pkg).is_some() || dir.is_empty() {
                break;
            }
            dir = dir
                .rsplit_once('/')
                .map(|(d, _)| d.to_string())
                .unwrap_or_default();
        }
        let rel = if dir.is_empty() {
            ".env.example".to_string()
        } else {
            format!("{dir}/.env.example")
        };
        let mut text = self.get(&rel).unwrap_or_default();
        if Regex::new(&format!(r"(?m)^{name}="))
            .unwrap()
            .is_match(&text)
        {
            return;
        }
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&format!("{name}=\n"));
        self.set(&rel, text, rule);
    }
}

/// Rule ids that have an automatic fix.
pub fn fixable_rules() -> Vec<&'static str> {
    builtin_rules()
        .rules
        .iter()
        .filter(|r| r.rule.autofix.is_some())
        .map(|r| r.rule.id.as_str())
        .collect()
}

/// Builds patches for the findings in `report` (optionally only some rules).
pub fn plan(root: &Path, report: &Report, only_rules: &[String]) -> Result<FixPlan> {
    let project = Project::load(root, &LoadOptions::default())?;
    let mut work = Work {
        project: &project,
        files: BTreeMap::new(),
    };
    let mut notes = Vec::new();
    let mut targeted = Vec::new();
    let rules = builtin_rules();

    let wanted = |f: &&Finding| {
        only_rules.is_empty()
            || only_rules
                .iter()
                .any(|r| r.eq_ignore_ascii_case(&f.rule_id))
    };
    let mut by_fixer: BTreeMap<&str, Vec<&Finding>> = BTreeMap::new();
    for f in report.findings.iter().filter(wanted) {
        if let Some(fixer) = rules
            .get(&f.rule_id)
            .and_then(|r| r.rule.autofix.as_deref())
        {
            by_fixer.entry(fixer).or_default().push(f);
        }
    }

    // Order matters: offset-based edits first, whole-file rewrites after.
    if let Some(fs) = by_fixer.get("secret-to-env") {
        secret_to_env(&mut work, fs, &mut notes, &mut targeted);
    }
    if let Some(fs) = by_fixer.get("stripe-webhook-verify") {
        stripe_webhook(&mut work, fs, &mut notes, &mut targeted);
    }
    if let Some(fs) = by_fixer.get("public-env-rename") {
        public_env_rename(&mut work, fs, &mut notes, &mut targeted);
    }
    if let Some(fs) = by_fixer.get("enable-rls") {
        enable_rls(&mut work, fs, &mut notes, &mut targeted);
    }

    let patches = work
        .files
        .into_iter()
        .filter(|(_, (before, after, _))| before.as_deref() != Some(after.as_str()))
        .map(|(file, (before, after, rules))| Patch {
            file,
            before,
            after,
            rules,
        })
        .collect();
    Ok(FixPlan {
        patches,
        notes,
        targeted,
    })
}

/// Re-scans the project as if the plan were applied, without touching disk.
pub fn verify(
    root: &Path,
    before: &Report,
    plan: &FixPlan,
    opts: &ScanOptions,
) -> Result<Verification> {
    let mut o = opts.clone();
    o.load.overlay = plan.overlay();
    let after = scan(root, &o)?;
    let rules: BTreeSet<String> = plan
        .patches
        .iter()
        .flat_map(|p| p.rules.iter().cloned())
        .collect();
    let per_rule = rules
        .into_iter()
        .map(|r| {
            let b = before.findings.iter().filter(|f| f.rule_id == r).count();
            let a = after.findings.iter().filter(|f| f.rule_id == r).count();
            (r, b, a)
        })
        .collect();
    Ok(Verification { after, per_rule })
}

fn is_ts(rel: &str) -> bool {
    matches!(
        Grammar::for_path(rel),
        Some(Grammar::TypeScript | Grammar::Tsx)
    )
}

fn secret_to_env(
    work: &mut Work,
    findings: &[&Finding],
    notes: &mut Vec<Note>,
    targeted: &mut Vec<String>,
) {
    let mut per_file: BTreeMap<&str, Vec<&Finding>> = BTreeMap::new();
    for f in findings {
        per_file.entry(f.file.as_str()).or_default().push(f);
    }
    for (rel, mut fs) in per_file {
        let Some(src) = work.project.file(rel) else {
            continue;
        };
        if src.kind != FileKind::Code || src.in_bundle || src.client {
            for f in &fs {
                notes.push(Note {
                    rule_id: f.rule_id.clone(),
                    text: L::new(
                        format!("{}:{}: move this key to a server-only environment variable and call the provider from a server route.", f.file, f.line),
                        format!("{}:{}: mova esta chave para uma variável de ambiente só do servidor e chame o provedor por uma rota de servidor.", f.file, f.line),
                    ),
                });
            }
            continue;
        }
        let rule = fs[0].rule_id.clone();
        let mut text = work.get(rel).unwrap_or_default();
        fs.sort_by_key(|f| {
            std::cmp::Reverse(
                f.meta
                    .get("secret_start")
                    .and_then(|s| s.parse::<usize>().ok()),
            )
        });
        for f in fs {
            let (Some(s), Some(e), Some(name)) = (
                f.meta
                    .get("secret_start")
                    .and_then(|s| s.parse::<usize>().ok()),
                f.meta
                    .get("secret_end")
                    .and_then(|s| s.parse::<usize>().ok()),
                f.meta.get("env_name"),
            ) else {
                continue;
            };
            let bytes = text.as_bytes();
            if s == 0 || e >= bytes.len() {
                continue;
            }
            let (open, close) = (bytes[s - 1], bytes[e]);
            if open != close || !matches!(open, b'"' | b'\'' | b'`') {
                continue;
            }
            let bang = if is_ts(rel) { "!" } else { "" };
            text.replace_range(s - 1..e + 1, &format!("process.env.{name}{bang}"));
            work.document_env(rel, name, &f.rule_id);
            targeted.push(f.fingerprint.clone());
            notes.push(Note {
                rule_id: f.rule_id.clone(),
                text: L::new(
                    format!("Rotate the key from {rel} in the provider's dashboard and put the new one in {name} (server-only, git-ignored .env). The old key stays in your git history."),
                    format!("Gere uma nova chave no painel do provedor (a de {rel} já vazou) e coloque-a em {name} (.env só do servidor, ignorado pelo git). A chave antiga continua no histórico do git."),
                ),
            });
        }
        work.set(rel, text, &rule);
    }
}

fn public_env_rename(
    work: &mut Work,
    findings: &[&Finding],
    notes: &mut Vec<Note>,
    targeted: &mut Vec<String>,
) {
    let vars: BTreeSet<String> = findings
        .iter()
        .filter_map(|f| f.meta.get("var").cloned())
        .collect();
    let rule = findings[0].rule_id.clone();
    for var in vars {
        let Some(new) = secrets::strip_public_prefix(&var).map(|s| s.to_string()) else {
            continue;
        };
        let re = Regex::new(&format!(r"\b{}\b", regex::escape(&var))).unwrap();
        let mut client_users = Vec::new();
        let rels: Vec<String> = work
            .project
            .files
            .iter()
            .filter(|f| {
                !f.in_bundle
                    && matches!(
                        f.kind,
                        FileKind::Code | FileKind::Env | FileKind::EnvExample
                    )
            })
            .map(|f| f.rel.clone())
            .collect();
        for rel in rels {
            let text = work.get(&rel).unwrap_or_default();
            if !re.is_match(&text) {
                continue;
            }
            let file = work.project.file(&rel).unwrap();
            if file.kind == FileKind::Code && file.client {
                client_users.push(rel.clone());
            }
            work.set(
                &rel,
                re.replace_all(&text, new.as_str()).into_owned(),
                &rule,
            );
        }
        for f in findings.iter().filter(|f| f.meta.get("var") == Some(&var)) {
            targeted.push(f.fingerprint.clone());
        }
        notes.push(Note {
            rule_id: rule.clone(),
            text: L::new(
                format!("{var} was renamed to {new}, so the bundler stops putting it in the browser. Rotate the key (it was already published), then rebuild and redeploy."),
                format!("{var} virou {new}, então o bundler para de colocá-la no navegador. Troque a chave (ela já foi publicada) e depois gere o build e publique de novo."),
            ),
        });
        if !client_users.is_empty() {
            let list = client_users.join(", ");
            notes.push(Note {
                rule_id: rule.clone(),
                text: L::new(
                    format!("Browser code still reads it and will now get `undefined`: {list}. Move that call to a server route (Next.js route handler, Supabase Edge Function, Firebase Function)."),
                    format!("Código de navegador ainda lê a variável e passará a receber `undefined`: {list}. Mova essa chamada para uma rota de servidor (route handler do Next.js, Edge Function do Supabase, Firebase Function)."),
                ),
            });
        }
    }
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

fn utc_stamp() -> u64 {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (y, m, d) = civil_from_days((secs / 86_400) as i64);
    let rem = secs % 86_400;
    format!(
        "{y:04}{m:02}{d:02}{:02}{:02}{:02}",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
    .parse()
    .unwrap_or(0)
}

fn ident(name: &str) -> String {
    if Regex::new(r"^[a-z_][a-z0-9_]*$").unwrap().is_match(name) {
        name.to_string()
    } else {
        format!("\"{}\"", name.replace('"', "\"\""))
    }
}

fn enable_rls(
    work: &mut Work,
    findings: &[&Finding],
    notes: &mut Vec<Note>,
    targeted: &mut Vec<String>,
) {
    let mut by_dir: BTreeMap<String, Vec<&Finding>> = BTreeMap::new();
    for f in findings {
        by_dir
            .entry(f.meta.get("dir").cloned().unwrap_or_default())
            .or_default()
            .push(f);
    }
    for (dir, fs) in by_dir {
        let prefix = if dir.is_empty() {
            String::new()
        } else {
            format!("{dir}/")
        };
        let latest = work
            .project
            .files
            .iter()
            .filter_map(|f| f.rel.strip_prefix(&prefix))
            .filter(|n| !n.contains('/'))
            .filter_map(|n| n.split('_').next()?.parse::<u64>().ok())
            .max()
            .unwrap_or(0);
        let stamp = utc_stamp().max(latest + 1);
        let rel = format!("{prefix}{stamp}_lockpick_enable_rls.sql");
        let mut sql = String::from(
            "-- Generated by `lockpick fix` (LP-SUPA-001). Review it, then apply it\n\
             -- with `supabase db push` (or paste it into the Supabase SQL editor).\n\
             --\n\
             -- Row Level Security makes Postgres check a policy for every row, so the\n\
             -- public anon key can no longer read or change data it does not own.\n\
             -- Your server code using the service_role key is not affected.\n",
        );
        for f in fs {
            let (Some(schema), Some(table)) = (f.meta.get("schema"), f.meta.get("table")) else {
                continue;
            };
            let full = format!("{}.{}", ident(schema), ident(table));
            sql.push_str(&format!(
                "\nalter table {full} enable row level security;\n"
            ));
            match f.meta.get("owner_column") {
                Some(owner) => {
                    let col = ident(owner);
                    let me = "(select auth.uid())";
                    sql.push_str(&format!("\n-- Signed-in users can only see and change their own rows ({owner} = their user id).\n"));
                    sql.push_str(&format!("create policy \"{table}_owner_select\" on {full}\n  for select to authenticated using ({me} = {col});\n"));
                    sql.push_str(&format!("create policy \"{table}_owner_insert\" on {full}\n  for insert to authenticated with check ({me} = {col});\n"));
                    sql.push_str(&format!("create policy \"{table}_owner_update\" on {full}\n  for update to authenticated using ({me} = {col}) with check ({me} = {col});\n"));
                    sql.push_str(&format!("create policy \"{table}_owner_delete\" on {full}\n  for delete to authenticated using ({me} = {col});\n"));
                }
                None => {
                    sql.push_str("-- No owner column (user_id, owner_id, ...) was found, so no policy is created:\n-- only your server (service_role) can access this table until you add one.\n");
                    notes.push(Note {
                        rule_id: f.rule_id.clone(),
                        text: L::new(
                            format!("`{table}` has no owner column: RLS is on with no policy (server-only). Add a policy for what users should see."),
                            format!("`{table}` não tem coluna de dono: o RLS fica ligado sem policy (só o servidor acessa). Crie uma policy para o que os usuários devem ver."),
                        ),
                    });
                }
            }
            targeted.push(f.fingerprint.clone());
        }
        work.set(&rel, sql, &fs_rule(findings));
        notes.push(Note {
            rule_id: fs_rule(findings),
            text: L::new(
                format!("Apply {rel} to your database (`supabase db push`). Until then the live tables stay open."),
                format!("Aplique {rel} no banco (`supabase db push`). Até lá, as tabelas no ar continuam abertas."),
            ),
        });
    }
}

fn fs_rule(findings: &[&Finding]) -> String {
    findings
        .first()
        .map(|f| f.rule_id.clone())
        .unwrap_or_default()
}

fn stripe_webhook(
    work: &mut Work,
    findings: &[&Finding],
    notes: &mut Vec<Note>,
    targeted: &mut Vec<String>,
) {
    for f in findings {
        let rel = f.file.as_str();
        let Some(text) = work.get(rel) else { continue };
        match rewrite_webhook(rel, &text) {
            Some(new) => {
                work.set(rel, new, &f.rule_id);
                work.document_env(rel, "STRIPE_WEBHOOK_SECRET", &f.rule_id);
                targeted.push(f.fingerprint.clone());
                notes.push(Note {
                    rule_id: f.rule_id.clone(),
                    text: L::new(
                        "Set STRIPE_WEBHOOK_SECRET to the signing secret (whsec_...) shown for this endpoint in the Stripe dashboard.",
                        "Defina STRIPE_WEBHOOK_SECRET com o segredo de assinatura (whsec_...) mostrado para este endpoint no painel da Stripe.",
                    ),
                });
            }
            None => notes.push(Note {
                rule_id: f.rule_id.clone(),
                text: L::new(
                    format!("{rel}: could not patch automatically. Read the raw body and call stripe.webhooks.constructEvent(body, signature, secret) before trusting the event."),
                    format!("{rel}: não deu para corrigir automaticamente. Leia o corpo bruto e chame stripe.webhooks.constructEvent(body, assinatura, segredo) antes de confiar no evento."),
                ),
            }),
        }
    }
}

/// Rewrites `const event = await req.json()` in an App Router handler into
/// a verified `stripe.webhooks.constructEvent(...)`.
pub fn rewrite_webhook(rel: &str, text: &str) -> Option<String> {
    let g = Grammar::for_path(rel)?;
    let tree = lang::parse(g, text)?;
    let ts = is_ts(rel);

    // Find `const <name> = await <req>.json()`.
    let re = Regex::new(r"^(?:const|let)\s+([A-Za-z_$][\w$]*)\s*(?::\s*[^=]+)?=\s*await\s+([A-Za-z_$][\w$]*)\.json\(\)\s*;?$").unwrap();
    let mut stack = vec![tree.root_node()];
    let mut found = None;
    while let Some(n) = stack.pop() {
        if n.kind() == "lexical_declaration" {
            let src = &text[n.byte_range()];
            if let Some(c) = re.captures(src.trim()) {
                found = Some((
                    n.start_byte(),
                    n.end_byte(),
                    c[1].to_string(),
                    c[2].to_string(),
                ));
                break;
            }
        }
        let mut cur = n.walk();
        let children: Vec<_> = n.children(&mut cur).collect();
        stack.extend(children.into_iter().rev());
    }
    let (start, end, var, req) = found?;

    let line_start = text[..start].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let indent: String = text[line_start..start]
        .chars()
        .take_while(|c| c.is_whitespace())
        .collect();
    let bang = if ts { "!" } else { "" };

    let mut out = text.to_string();
    let mut header = String::new();
    let stripe_var = Regex::new(r"(?:const|let|var)\s+([A-Za-z_$][\w$]*)\s*=\s*new\s+Stripe\(")
        .unwrap()
        .captures(text)
        .map(|c| c[1].to_string())
        .or_else(|| {
            Regex::new(r"import\s*\{[^}]*\bstripe\b[^}]*\}\s*from|import\s+stripe\s+from")
                .unwrap()
                .is_match(text)
                .then(|| "stripe".to_string())
        });
    let has_stripe_import = Regex::new(r#"import\s+Stripe\s+from\s+["']stripe["']"#)
        .unwrap()
        .is_match(text);
    let stripe = match stripe_var {
        Some(v) => v,
        None => {
            if !has_stripe_import {
                header.push_str("import Stripe from \"stripe\";\n");
            }
            header.push_str(&format!(
                "\nconst stripe = new Stripe(process.env.STRIPE_SECRET_KEY{bang});\n"
            ));
            "stripe".to_string()
        }
    };
    let typed = if ts && (has_stripe_import || !header.is_empty()) {
        ": Stripe.Event"
    } else {
        ""
    };
    let i = &indent;
    let block = format!(
        "// Verify the Stripe signature so nobody can fake a payment event.\n\
         {i}const rawBody = await {req}.text();\n\
         {i}const signature = {req}.headers.get(\"stripe-signature\");\n\
         {i}let {var}{typed};\n\
         {i}try {{\n\
         {i}  {var} = {stripe}.webhooks.constructEvent(rawBody, signature{bang}, process.env.STRIPE_WEBHOOK_SECRET{bang});\n\
         {i}}} catch {{\n\
         {i}  return new Response(\"Invalid Stripe signature\", {{ status: 400 }});\n\
         {i}}}"
    );
    out.replace_range(start..end, &block);

    if !header.is_empty() {
        // Insert after the last top-level import.
        let last_import_end = Regex::new(r#"(?m)^import[^;]*;?[ \t]*\n"#)
            .unwrap()
            .find_iter(&out)
            .last()
            .map(|m| m.end())
            .unwrap_or(0);
        out.insert_str(last_import_end, &header);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_000), (2024, 10, 4));
        assert!(utc_stamp() > 20_240_000_000_000);
    }

    #[test]
    fn webhook_rewrite() {
        let src = "import { NextResponse } from \"next/server\";\n\nexport async function POST(req: Request) {\n  const event = await req.json();\n  if (event.type === \"checkout.session.completed\") {}\n  return NextResponse.json({ ok: true });\n}\n";
        let out = rewrite_webhook("app/api/webhooks/stripe/route.ts", src).unwrap();
        assert!(out.contains("import Stripe from \"stripe\";"));
        assert!(out.contains("const stripe = new Stripe(process.env.STRIPE_SECRET_KEY!);"));
        assert!(out.contains("event = stripe.webhooks.constructEvent(rawBody, signature!, process.env.STRIPE_WEBHOOK_SECRET!);"));
        assert!(out.contains("let event: Stripe.Event;"));
        assert!(
            lang::parse(Grammar::TypeScript, &out).is_some_and(|t| !t.root_node().has_error()),
            "{out}"
        );
    }
}
