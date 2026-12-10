// SPDX-License-Identifier: AGPL-3.0-only
//! Supabase migrations analysis.
//!
//! Replays every `.sql` file in path order (migration timestamps sort
//! naturally) and keeps the final state of each table, policy and view in
//! the `public` schema, which is the schema Supabase exposes through its
//! REST API to anyone holding the (public) anon key.

use crate::attack_path::{self, Step, StepKind};
use crate::i18n::L;
use crate::model::{Finding, Severity};
use crate::project::{FileKind, Project, SourceFile};
use crate::rule::CompiledRule;
use crate::scan::new_finding;
use crate::secrets;
use regex::Regex;
use std::collections::BTreeMap;
use std::sync::OnceLock;

pub struct Stmt<'a> {
    pub file: &'a SourceFile,
    pub start: usize,
    /// Original text of the statement.
    pub raw: &'a str,
    /// Lowercased, comments removed, whitespace collapsed.
    pub norm: String,
}

fn strip_comments(s: &str) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"(?s)--[^\n]*|/\*.*?\*/").unwrap());
    re.replace_all(s, " ").into_owned()
}

fn normalize(s: &str) -> String {
    strip_comments(s)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Whether the project talks to Supabase (or another PostgREST setup that
/// hands out an `anon` role). Plain Postgres behind an ORM (Drizzle, Prisma,
/// Rails...) never exposes tables to browsers, so "RLS off" means nothing
/// there. Found in the hunt on real apps (a Drizzle starter).
pub fn uses_supabase(project: &Project) -> bool {
    if let Some(said) = project.supabase {
        return said;
    }
    // `lockpick scan supabase/migrations`: the folder name is the evidence.
    let near_root = project.root.components().rev().take(3).any(|c| {
        c.as_os_str()
            .to_string_lossy()
            .to_lowercase()
            .contains("supabase")
    });
    if near_root {
        return true;
    }
    static SQL: OnceLock<Regex> = OnceLock::new();
    let sql = SQL.get_or_init(|| {
        Regex::new(r"(?i)\bauth\.(?:uid|jwt|role)\(\)|\bauth\.users\b|\bto\s+(?:anon|authenticated)\b|\bservice_role\b|\bstorage\.objects\b").unwrap()
    });
    static WORD: OnceLock<Regex> = OnceLock::new();
    let word = WORD.get_or_init(|| Regex::new(r"(?i)supabase").unwrap());
    project.files.iter().any(|f| {
        word.is_match(&f.rel)
            || if f.kind == FileKind::Sql {
                sql.is_match(&f.content)
            } else {
                word.is_match(&f.content)
            }
    })
}

/// Tables or views the Supabase checks would have looked at, when they did
/// not run because nothing in the project says it uses Supabase. Zero when
/// they ran, or when there is nothing for them.
pub fn skipped_objects(project: &Project) -> usize {
    if uses_supabase(project) {
        return 0;
    }
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r"^create (?:or replace )?(?:unlogged )?(?:table|(?:materialized )?view) ")
            .unwrap()
    });
    statements(project)
        .iter()
        .filter(|s| re.is_match(&s.norm))
        .count()
}

/// Every statement of every migration, in replay order. The split (tree-sitter
/// SQL grammar, see `incremental::split_sql`) is shared by the whole scan.
pub fn statements(project: &Project) -> Vec<Stmt<'_>> {
    let mut out = Vec::new();
    // Split once per scan and shared by every replay (M-P1).
    for (file, ranges) in project.sql_statements() {
        let src = &file.content;
        for &(s, e) in ranges {
            let text = &src[s..e];
            let lead = text.len() - text.trim_start().len();
            let norm = normalize(text);
            if !norm.is_empty() {
                out.push(Stmt {
                    file,
                    start: s + lead,
                    raw: text.trim(),
                    norm,
                });
            }
        }
    }
    out
}

const IDENT: &str = r#"((?:"[^"]+"|[a-z_][\w$]*)(?:\s*\.\s*(?:"[^"]+"|[a-z_][\w$]*))?)"#;

fn re(pattern: &str) -> Regex {
    Regex::new(&pattern.replace("IDENT", IDENT)).unwrap()
}

/// `"public"."users"` -> ("public", "users"); `users` -> ("public", "users").
pub fn split_name(raw: &str) -> (String, String) {
    let parts: Vec<String> = raw
        .split('.')
        .map(|p| p.trim().trim_matches('"').to_string())
        .collect();
    match parts.as_slice() {
        [schema, name] => (schema.clone(), name.clone()),
        _ => ("public".into(), parts.join(".")),
    }
}

#[derive(Debug, Clone)]
pub struct Table<'a> {
    pub file: &'a SourceFile,
    pub start: usize,
    pub rls: bool,
    pub columns: Vec<String>,
    pub owner: Option<String>,
    pub anon_revoked: bool,
}

#[derive(Debug, Clone)]
pub struct Policy<'a> {
    pub file: &'a SourceFile,
    pub start: usize,
    pub cmd: String,
    pub roles: Vec<String>,
    pub using: Option<String>,
    pub check: Option<String>,
    pub restrictive: bool,
}

#[derive(Debug, Clone)]
pub struct View<'a> {
    pub file: &'a SourceFile,
    pub start: usize,
    pub secure: bool,
    pub materialized: bool,
    pub anon_revoked: bool,
}

/// An explicit `GRANT` of a write privilege to `anon` (or `public`).
#[derive(Debug, Clone)]
pub struct Grant<'a> {
    pub file: &'a SourceFile,
    pub start: usize,
    /// The privileges as written (`all`, `insert, update`, ...).
    pub privileges: String,
    /// `None` for `on all tables in schema <schema>`.
    pub table: Option<(String, String)>,
    pub schema: String,
}

#[derive(Default)]
pub struct Schema<'a> {
    pub tables: BTreeMap<(String, String), Table<'a>>,
    pub policies: BTreeMap<((String, String), String), Policy<'a>>,
    pub views: BTreeMap<(String, String), View<'a>>,
    /// Write grants to `anon`/`public` still in force, in replay order.
    pub grants: Vec<Grant<'a>>,
}

/// Text inside the parenthesis that starts at `open` (balanced).
fn balanced(s: &str, open: usize) -> Option<&str> {
    let mut depth = 0;
    let mut in_str = false;
    for (i, c) in s[open..].char_indices() {
        match c {
            '\'' => in_str = !in_str,
            '(' if !in_str => depth += 1,
            ')' if !in_str => {
                depth -= 1;
                if depth == 0 {
                    return Some(&s[open + 1..open + i]);
                }
            }
            _ => {}
        }
    }
    None
}

fn split_top_level(s: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut depth, mut last) = (0i32, 0);
    for (i, c) in s.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(&s[last..i]);
                last = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&s[last..]);
    parts
}

fn columns(def: &str) -> (Vec<String>, Option<String>) {
    let mut cols = Vec::new();
    let mut auth_id = false;
    for part in split_top_level(def) {
        let part = part.trim();
        let first = part
            .split_whitespace()
            .next()
            .unwrap_or("")
            .trim_matches('"');
        if first.is_empty()
            || matches!(
                first,
                "constraint" | "primary" | "foreign" | "unique" | "check" | "exclude" | "like"
            )
        {
            continue;
        }
        if first == "id" && part.contains("references auth.users") {
            auth_id = true;
        }
        cols.push(first.to_string());
    }
    let owner = owner_column(&cols, auth_id);
    (cols, owner)
}

fn owner_column(cols: &[String], auth_id: bool) -> Option<String> {
    const OWNERS: &[&str] = &[
        "user_id",
        "owner_id",
        "owner",
        "author_id",
        "created_by",
        "profile_id",
        "account_id",
        "userid",
    ];
    OWNERS
        .iter()
        .find(|o| cols.iter().any(|c| c == *o))
        .map(|s| s.to_string())
        .or_else(|| auth_id.then(|| "id".to_string()))
}

fn is_true(expr: &Option<String>) -> bool {
    expr.as_deref().is_some_and(|e| {
        let e: String = e
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '(' && *c != ')')
            .collect();
        e == "true" || e == "1=1"
    })
}

/// Replays all migrations.
pub fn replay(project: &Project) -> Schema<'_> {
    struct Res {
        create_table: Regex,
        alter_rls: Regex,
        add_column: Regex,
        drop_table: Regex,
        create_policy: Regex,
        drop_policy: Regex,
        create_view: Regex,
        alter_view: Regex,
        drop_view: Regex,
        revoke: Regex,
        grant_all_tables: Regex,
        grant: Regex,
        revoke_all_tables: Regex,
    }
    static RES: OnceLock<Res> = OnceLock::new();
    let r = RES.get_or_init(|| Res {
        create_table: re(r"^create\s+(?:(?:global|local)\s+)?(temp|temporary|unlogged)?\s*table\s+(?:if\s+not\s+exists\s+)?IDENT"),
        alter_rls: re(r"^alter\s+table\s+(?:if\s+exists\s+)?(?:only\s+)?IDENT.*?\b(enable|disable)\s+row\s+level\s+security"),
        add_column: re(r"^alter\s+table\s+(?:if\s+exists\s+)?(?:only\s+)?IDENT\s+add\s+(?:column\s+)?(?:if\s+not\s+exists\s+)?([a-z_][\w$]*)"),
        drop_table: re(r"^drop\s+table\s+(?:if\s+exists\s+)?(.+?)(?:\s+cascade|\s+restrict)?$"),
        create_policy: re(r#"^create\s+policy\s+("[^"]+"|[\w$]+)\s+on\s+IDENT(.*)$"#),
        drop_policy: re(r#"^drop\s+policy\s+(?:if\s+exists\s+)?("[^"]+"|[\w$]+)\s+on\s+IDENT"#),
        create_view: re(r"^create\s+(?:or\s+replace\s+)?(?:temp\w*\s+)?(materialized\s+)?view\s+(?:if\s+not\s+exists\s+)?IDENT\s*(?:\(([^)]*)\)\s*)?(?:with\s*\(([^)]*)\))?\s*as\b"),
        alter_view: re(r"^alter\s+(?:materialized\s+)?view\s+(?:if\s+exists\s+)?IDENT\s+set\s*\(([^)]*)\)"),
        drop_view: re(r"^drop\s+(?:materialized\s+)?view\s+(?:if\s+exists\s+)?(.+?)(?:\s+cascade|\s+restrict)?$"),
        revoke: re(r"^revoke\s+.*?\bon\s+(?:table\s+)?IDENT\s+from\s+(.*)$"),
        grant_all_tables: re(r"^grant\s+(.+?)\s+on\s+all\s+tables\s+in\s+schema\s+IDENT\s+to\s+(.+)$"),
        grant: re(r"^grant\s+(.+?)\s+on\s+(?:table\s+)?(.+?)\s+to\s+(.+)$"),
        revoke_all_tables: re(r"^revoke\s+.*?\bon\s+all\s+tables\s+in\s+schema\s+IDENT\s+from\s+(.*)$"),
    });
    // Privileges that let the grantee change data. `select` alone is left
    // out: Supabase grants it to `anon` by default and RLS decides the rows.
    let writes = Regex::new(r"\b(all|insert|update|delete|truncate)\b").unwrap();
    // What a `grant ... on <object>` names when it is not a table.
    let not_table = Regex::new(
        r"^(schema|function|functions|sequence|sequences|procedure|routine|type|domain|database|language|large|foreign|tablespace|all)\b",
    )
    .unwrap();
    let to_anon = |roles: &str| {
        roles
            .trim_end_matches(" with grant option")
            .split(',')
            .any(|r| matches!(r.trim().trim_matches('"'), "anon" | "public"))
    };
    let invoker = Regex::new(r"security_invoker\s*=\s*'?(true|on|1)'?").unwrap();
    let policy_name = Regex::new(r#"(?i)^create\s+policy\s+"([^"]+)""#).unwrap();
    let policy_cmd = Regex::new(r"\bfor\s+(all|select|insert|update|delete)\b").unwrap();
    let policy_roles = Regex::new(r"\bto\s+(.+?)(?:\s+using\b|\s+with\s+check\b|$)").unwrap();
    let anon_role = Regex::new(r"\b(anon|public)\b").unwrap();

    let mut s = Schema::default();
    for st in statements(project) {
        let n = st.norm.trim_end_matches(';').trim();
        if let Some(c) = r.create_table.captures(n) {
            if c.get(1).is_some() {
                continue; // temporary tables are not exposed
            }
            let key = split_name(&c[2]);
            let after = c.get(0).unwrap().end();
            let (cols, owner) = n[after..]
                .find('(')
                .and_then(|i| balanced(n, after + i))
                .map(columns)
                .unwrap_or_default();
            s.tables.insert(
                key,
                Table {
                    file: st.file,
                    start: st.start,
                    rls: false,
                    columns: cols,
                    owner,
                    anon_revoked: false,
                },
            );
        } else if let Some(c) = r.alter_rls.captures(n) {
            if let Some(t) = s.tables.get_mut(&split_name(&c[1])) {
                t.rls = &c[2] == "enable";
                if !t.rls {
                    t.file = st.file;
                    t.start = st.start;
                }
            }
        } else if let Some(c) = r.add_column.captures(n) {
            if let Some(t) = s.tables.get_mut(&split_name(&c[1])) {
                let col = c[2].to_string();
                if !matches!(
                    col.as_str(),
                    "constraint" | "primary" | "foreign" | "unique" | "check"
                ) {
                    t.columns.push(col);
                    if t.owner.is_none() {
                        t.owner = owner_column(&t.columns, false);
                    }
                }
            }
        } else if let Some(c) = r.drop_table.captures(n) {
            for name in c[1].split(',') {
                s.tables.remove(&split_name(name.trim()));
            }
        } else if let Some(c) = r.create_policy.captures(n) {
            // Keep the policy name as written (normalized text is lowercase).
            let name = policy_name
                .captures(st.raw)
                .map(|m| m[1].to_string())
                .unwrap_or_else(|| c[1].trim_matches('"').to_string());
            let table = split_name(&c[2]);
            let rest = &c[3];
            let cmd = policy_cmd
                .captures(rest)
                .map(|m| m[1].to_string())
                .unwrap_or_else(|| "all".into());
            let roles = policy_roles
                .captures(rest)
                .map(|m| {
                    m[1].split(',')
                        .map(|x| x.trim().trim_matches('"').to_string())
                        .collect()
                })
                .unwrap_or_else(|| vec!["public".to_string()]);
            let expr_after = |kw: &str| -> Option<String> {
                let re = Regex::new(&format!(r"\b{kw}\s*\(")).unwrap();
                let m = re.find(rest)?;
                balanced(rest, m.end() - 1).map(|e| e.trim().to_string())
            };
            let pol = Policy {
                file: st.file,
                start: st.start,
                cmd,
                roles,
                using: expr_after("using"),
                check: expr_after(r"with\s+check"),
                restrictive: rest.contains("as restrictive"),
            };
            s.policies.insert((table, name), pol);
        } else if let Some(c) = r.drop_policy.captures(n) {
            let name = c[1].trim_matches('"').to_string();
            let key = split_name(&c[2]);
            s.policies
                .retain(|(t, n), _| !(t == &key && n.to_lowercase() == name));
        } else if let Some(c) = r.create_view.captures(n) {
            let opts = c.get(4).map(|m| m.as_str()).unwrap_or("");
            s.views.insert(
                split_name(&c[2]),
                View {
                    file: st.file,
                    start: st.start,
                    secure: invoker.is_match(opts),
                    materialized: c.get(1).is_some(),
                    anon_revoked: false,
                },
            );
        } else if let Some(c) = r.alter_view.captures(n) {
            if invoker.is_match(&c[2]) {
                if let Some(v) = s.views.get_mut(&split_name(&c[1])) {
                    v.secure = true;
                }
            }
        } else if let Some(c) = r.drop_view.captures(n) {
            for name in c[1].split(',') {
                s.views.remove(&split_name(name.trim()));
            }
        } else if let Some(c) = r.grant_all_tables.captures(n) {
            if writes.is_match(&c[1]) && to_anon(&c[3]) {
                s.grants.push(Grant {
                    file: st.file,
                    start: st.start,
                    privileges: c[1].to_string(),
                    table: None,
                    schema: c[2].trim_matches('"').to_string(),
                });
            }
        } else if let Some(c) = r.grant.captures(n) {
            if !not_table.is_match(&c[2]) && to_anon(&c[3]) {
                for name in c[2].split(',') {
                    let key = split_name(name.trim());
                    // Any grant to anon undoes an earlier revoke.
                    if let Some(t) = s.tables.get_mut(&key) {
                        t.anon_revoked = false;
                    }
                    if let Some(v) = s.views.get_mut(&key) {
                        v.anon_revoked = false;
                    }
                    if !writes.is_match(&c[1]) {
                        continue;
                    }
                    s.grants.push(Grant {
                        file: st.file,
                        start: st.start,
                        privileges: c[1].to_string(),
                        schema: key.0.clone(),
                        table: Some(key),
                    });
                }
            }
        } else if let Some(c) = r.revoke_all_tables.captures(n) {
            if anon_role.is_match(&c[2]) {
                let schema = c[1].trim_matches('"').to_string();
                s.grants.retain(|g| g.schema != schema);
            }
        } else if let Some(c) = r.revoke.captures(n) {
            let key = split_name(&c[1]);
            let from = &c[2];
            if anon_role.is_match(from) {
                s.grants.retain(|g| g.table.as_ref() != Some(&key));
                if let Some(t) = s.tables.get_mut(&key) {
                    t.anon_revoked = true;
                }
                if let Some(v) = s.views.get_mut(&key) {
                    v.anon_revoked = true;
                }
            }
        }
    }
    s
}

/// Where the app ships its anon key (file, line), and the project URL, for
/// the proof.
fn anon_exposure(project: &Project) -> (Option<String>, Option<(String, usize)>) {
    let url = project
        .files
        .iter()
        .find_map(|f| secrets::supabase_url(&f.content));
    let public_name = Regex::new(
        r"(?:NEXT_PUBLIC_|VITE_|REACT_APP_|EXPO_PUBLIC_)SUPABASE_(?:ANON|PUBLISHABLE)_KEY",
    )
    .unwrap();
    let at = |f: &SourceFile, byte: usize| (f.rel.clone(), f.position(byte).0);
    let code = |f: &&SourceFile| f.kind == FileKind::Code && !f.in_bundle;
    // 1) Code reading a public anon-key variable (bundled into the browser).
    let loc = project
        .files
        .iter()
        .filter(code)
        .find_map(|f| public_name.find(&f.content).map(|m| at(f, m.start())))
        // 2) Browser code with the anon key written in it.
        .or_else(|| {
            project.files.iter().filter(|f| f.client).find_map(|f| {
                secrets::jwt_regex()
                    .find_iter(&f.content)
                    .find(|m| secrets::jwt_role(m.as_str()).as_deref() == Some("anon"))
                    .map(|m| at(f, m.start()))
                    .or_else(|| f.content.find("sb_publishable_").map(|b| at(f, b)))
            })
        })
        // 3) An env file defining it with a public prefix.
        .or_else(|| {
            project
                .files
                .iter()
                .filter(|f| f.kind == FileKind::Env)
                .find_map(|f| public_name.find(&f.content).map(|m| at(f, m.start())))
        });
    (url, loc)
}

/// First step of a path that starts with the anon key: where the app ships
/// it, or the fact that every Supabase frontend has it.
fn anon_key_step(loc: &Option<(String, usize)>) -> Step {
    match loc {
        Some((file, line)) => Step::new(
            StepKind::Entry,
            L::new(
                "Copies the Supabase anon key your app ships to every visitor's browser",
                "Copia a chave anon do Supabase que seu app envia ao navegador de todo visitante",
            ),
        )
        .at(file, *line),
        None => Step::new(
            StepKind::Entry,
            L::new(
                "Copies the Supabase anon key from your frontend (it is public by design)",
                "Copia a chave anon do Supabase do seu frontend (ela é pública por natureza)",
            ),
        ),
    }
}

fn is_exposed_schema(schema: &str) -> bool {
    schema == "public"
}

pub fn missing_rls(rule: &CompiledRule, project: &Project) -> Vec<Finding> {
    if !uses_supabase(project) {
        return Vec::new();
    }
    let schema = replay(project);
    let (url, loc) = anon_exposure(project);
    let url = url.unwrap_or_else(|| "https://<your-project>.supabase.co".into());
    let mut out = Vec::new();
    for ((sch, name), t) in &schema.tables {
        if t.rls || t.anon_revoked || !is_exposed_schema(sch) {
            continue;
        }
        let mut f = new_finding(rule, t.file, t.start, None);
        f.message = Some(L::new(
            format!("Table `{sch}.{name}` has Row Level Security turned off."),
            format!("A tabela `{sch}.{name}` está com o Row Level Security desligado."),
        ));
        let curl = format!("curl '{url}/rest/v1/{name}?select=*' -H \"apikey: <anon key>\"");
        f.evidence = Some(match loc.as_ref().map(|(file, line)| format!("{file}:{line}")) {
            Some(l) => L::new(
                format!("Your app ships the Supabase anon key to browsers ({l}). Anyone who copies it can read and change every row:\n{curl}"),
                format!("Seu app envia a chave anon do Supabase ao navegador ({l}). Quem copiá-la pode ler e alterar todas as linhas:\n{curl}"),
            ),
            None => L::new(
                format!("The anon key is public by design (it is in every frontend that talks to Supabase). With it, anyone can read and change every row:\n{curl}"),
                format!("A chave anon é pública por natureza (está em todo frontend que usa o Supabase). Com ela, qualquer pessoa lê e altera todas as linhas:\n{curl}"),
            ),
        });
        if !t.columns.is_empty() {
            let cols = t.columns.join(", ");
            if let Some(e) = f.evidence.as_mut() {
                e.en.push_str(&format!("\nColumns exposed: {cols}"));
                e.pt.push_str(&format!("\nColunas expostas: {cols}"));
            }
        }
        let (file, line) = (f.file.clone(), f.line);
        attack_path::set(
            &mut f,
            &[
                anon_key_step(&loc),
                Step::new(
                    StepKind::Weakness,
                    L::new(
                        format!("Table `{sch}.{name}` has Row Level Security off"),
                        format!("A tabela `{sch}.{name}` está com o Row Level Security desligado"),
                    ),
                )
                .at(&file, line),
                Step::new(
                    StepKind::Impact,
                    L::new(
                        format!(
                            "Reads and changes every row of `{name}` through {url}/rest/v1/{name}"
                        ),
                        format!("Lê e altera todas as linhas de `{name}` por {url}/rest/v1/{name}"),
                    ),
                ),
            ],
        );
        f.meta.insert("schema".into(), sch.clone());
        f.meta.insert("table".into(), name.clone());
        if let Some(o) = &t.owner {
            f.meta.insert("owner_column".into(), o.clone());
        }
        let dir = t
            .file
            .rel
            .rsplit_once('/')
            .map(|(d, _)| d.to_string())
            .unwrap_or_default();
        f.meta.insert("dir".into(), dir);
        out.push(f);
    }
    out
}

/// A condition that only asks "is someone logged in?": true for every
/// account (`auth.role() = 'authenticated'`, `auth.uid() is not null`).
fn is_any_user(expr: &Option<String>) -> bool {
    expr.as_deref().is_some_and(|e| {
        let e: String = e
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '(' && *c != ')')
            .collect::<String>()
            .replace("::text", "")
            .replace("select", "");
        matches!(
            e.as_str(),
            "auth.role='authenticated'"
                | "'authenticated'=auth.role"
                | "auth.uidisnotnull"
                | "auth.jwtisnotnull"
                | "auth.jwt->>'role'='authenticated'"
                | "auth.role<>'anon'"
                | "auth.role!='anon'"
        )
    })
}

/// The clause of a policy that decides its command: `using` for reads and
/// deletes, `with check` for inserts, either for updates and `all`.
fn clause_matches(p: &Policy, test: impl Fn(&Option<String>) -> bool) -> bool {
    match p.cmd.as_str() {
        "select" | "delete" => test(&p.using),
        "insert" => test(&p.check),
        _ => test(&p.using) || test(&p.check),
    }
}

/// LP-SUPA-008: a policy that lets every logged-in account through, on a
/// table whose rows belong to someone (it has an owner column). Reads of a
/// profile-like table (owner = its `id`) are left to LP-SUPA-002: a public
/// profile directory is a common, deliberate choice.
fn any_user_owner<'s>(schema: &'s Schema, table: &(String, String), p: &Policy) -> Option<&'s str> {
    if p.restrictive || !is_exposed_schema(&table.0) {
        return None;
    }
    let only_logged_in = !p.roles.is_empty() && p.roles.iter().all(|r| r == "authenticated");
    let any = clause_matches(p, is_any_user) || (only_logged_in && clause_matches(p, is_true));
    if !any
        || p.roles
            .iter()
            .all(|r| r == "service_role" || r == "postgres")
    {
        return None;
    }
    let owner = schema.tables.get(table)?.owner.as_deref()?;
    if p.cmd == "select" && owner == "id" {
        return None;
    }
    Some(owner)
}

pub fn any_user_policies(rule: &CompiledRule, project: &Project) -> Vec<Finding> {
    let schema = replay(project);
    let mut out = Vec::new();
    for ((table, name), p) in &schema.policies {
        let Some(owner) = any_user_owner(&schema, table, p) else {
            continue;
        };
        let (severity, action) = match p.cmd.as_str() {
            "select" => (Severity::High, L::new("read", "ler")),
            "insert" => (
                Severity::Medium,
                L::new("create rows in the name of", "criar linhas em nome de"),
            ),
            _ => (
                Severity::Critical,
                L::new("change or delete", "alterar ou apagar"),
            ),
        };
        let t = &table.1;
        let mut f = new_finding(rule, p.file, p.start, None);
        f.severity = severity;
        f.message = Some(L::new(
            format!("Policy \"{name}\" on `{t}` lets any logged-in user {} every user's rows (it never compares `{owner}` with auth.uid()).", action.en),
            format!("A policy \"{name}\" em `{t}` deixa qualquer usuário logado {} as linhas de todos os usuários (ela nunca compara `{owner}` com auth.uid()).", action.pt),
        ));
        f.evidence = Some(L::new(
            format!("Anyone can create a free account and then {} other people's rows in `{t}` with the public anon key and their own session.", action.en),
            format!("Qualquer pessoa cria uma conta grátis e passa a {} as linhas dos outros em `{t}` com a chave anon pública e a própria sessão.", action.pt),
        ));
        let (file, line) = (f.file.clone(), f.line);
        attack_path::set(
            &mut f,
            &[
                Step::new(
                    StepKind::Entry,
                    L::new(
                        "Signs up for an account in your app",
                        "Cria uma conta no seu app",
                    ),
                ),
                Step::new(
                    StepKind::Weakness,
                    L::new(
                        format!(
                            "Policy \"{name}\" on `{t}` only asks for a login, not for the owner"
                        ),
                        format!("A policy \"{name}\" em `{t}` só pede login, não confere o dono"),
                    ),
                )
                .at(&file, line),
                Step::new(
                    StepKind::Impact,
                    L::new(
                        format!("Can {} every user's rows of `{t}`", action.en),
                        format!(
                            "Consegue {} as linhas de todos os usuários de `{t}`",
                            action.pt
                        ),
                    ),
                ),
            ],
        );
        f.meta.insert("table".into(), t.clone());
        f.meta.insert("policy".into(), name.clone());
        f.meta.insert("owner_column".into(), owner.to_string());
        out.push(f);
    }
    out
}

/// LP-SUPA-009: explicit write grants to `anon` (or `public`) on exposed tables.
pub fn anon_grants(rule: &CompiledRule, project: &Project) -> Vec<Finding> {
    let schema = replay(project);
    let mut out = Vec::new();
    for g in &schema.grants {
        if !is_exposed_schema(&g.schema) {
            continue;
        }
        let rls_on = g
            .table
            .as_ref()
            .is_some_and(|k| schema.tables.get(k).is_some_and(|t| t.rls));
        let what = match &g.table {
            Some((sch, t)) => L::new(
                format!("table `{sch}.{t}`"),
                format!("a tabela `{sch}.{t}`"),
            ),
            None => L::new(
                format!("every table in schema `{}`", g.schema),
                format!("todas as tabelas do schema `{}`", g.schema),
            ),
        };
        let mut f = new_finding(rule, g.file, g.start, None);
        // With RLS on, the policies still decide which rows; without it (or
        // for a whole schema) the grant is the whole door.
        f.severity = if rls_on {
            Severity::Medium
        } else {
            Severity::High
        };
        f.message = Some(if rls_on {
            L::new(
                format!("`grant {}` to anon on {}: visitors without an account may write there, held back only by RLS policies.", g.privileges, what.en),
                format!("`grant {}` para anon em {}: visitantes sem conta podem gravar ali, contidos só pelas policies de RLS.", g.privileges, what.pt),
            )
        } else {
            L::new(
                format!("`grant {}` to anon on {}: visitors without an account may write there, and no RLS holds them back.", g.privileges, what.en),
                format!("`grant {}` para anon em {}: visitantes sem conta podem gravar ali, e nenhum RLS os segura.", g.privileges, what.pt),
            )
        });
        // RLS on and no policy lets anon write: the grant opens nothing
        // today. `supabase db diff` writes these grants for every table, so
        // this is mostly noise. Found in the hunt on real apps.
        if let Some(k) = g.table.as_ref().filter(|_| rls_on) {
            let anon_writes = schema.policies.iter().any(|((pk, _), p)| {
                pk == k
                    && !p.restrictive
                    && p.cmd != "select"
                    && (p.roles.is_empty() || p.roles.iter().any(|r| r == "anon" || r == "public"))
            });
            if !anon_writes {
                f.confidence = crate::model::Confidence::Low;
                f.why.push(L::new(
                    "Row Level Security is on and no policy lets visitors without an account write, so today the grant opens nothing; it is still one policy away.",
                    "O Row Level Security está ligado e nenhuma policy deixa visitantes sem conta gravarem, então hoje o grant não abre nada; basta uma policy para abrir.",
                ));
            }
        }
        if let Some((sch, t)) = &g.table {
            f.meta.insert("schema".into(), sch.clone());
            f.meta.insert("table".into(), t.clone());
        } else {
            f.meta
                .insert("anchor".into(), format!("all-tables:{}", g.schema));
        }
        out.push(f);
    }
    out
}

/// A column that holds personal or account data.
fn personal_column(c: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)user|owner|author|member|customer|account|profile|email|phone|address|password|token|secret|key|birth|cpf|ssn|salary|ip_?addr|stripe_customer|created_by").unwrap()
    })
    .is_match(c)
}

/// A table that exists to be read by everyone: a price list, product
/// catalog, plans... The name alone proves nothing (QA: `public_orders`,
/// `plans` with `internal_notes`), so every column must also be one a
/// catalog shows. Anything else stays a finding, with low confidence.
fn public_catalog(name: &str, t: &Table) -> bool {
    static NAME: OnceLock<Regex> = OnceLock::new();
    let name_re = NAME.get_or_init(|| {
        Regex::new(r"(?i)^(?:products?|prices?|pricing|plans?|tiers?|features?|categor(?:y|ies)|tags?|countries|currencies|languages|locales|faqs?|changelog|announcements?)$").unwrap()
    });
    static COLUMN: OnceLock<Regex> = OnceLock::new();
    let column_re = COLUMN.get_or_init(|| {
        Regex::new(r"(?i)^(?:id|uuid|slug|code|name|title|label|description|summary|body|question|answer|price|amount|unit_amount|currency|interval|interval_count|period|trial_days|active|is_active|enabled|visible|published|position|sort_order|order|rank|image|image_url|icon|color|features|metadata|category|category_id|product_id|plan_id|parent_id|tier|level|limit|quota|lookup_key|stripe_price_id|stripe_product_id|locale|lang|language|country|iso|symbol|version|date|published_at|created_at|updated_at)$").unwrap()
    });
    name_re.is_match(name)
        && t.owner.is_none()
        && !t.columns.is_empty()
        && t.columns
            .iter()
            .all(|c| column_re.is_match(c.trim_matches('"')))
}

pub fn permissive_policies(rule: &CompiledRule, project: &Project) -> Vec<Finding> {
    let schema = replay(project);
    let (_, loc) = anon_exposure(project);
    let mut out = Vec::new();
    for ((table, name), p) in &schema.policies {
        if p.restrictive || !is_exposed_schema(&table.0) {
            continue;
        }
        // Reported by LP-SUPA-008, with the owner column.
        if any_user_owner(&schema, table, p).is_some() {
            continue;
        }
        if p.roles
            .iter()
            .all(|r| r == "service_role" || r == "postgres")
        {
            continue;
        }
        let writes = p.cmd != "select";
        let open = match p.cmd.as_str() {
            "select" | "delete" => is_true(&p.using),
            "insert" => is_true(&p.check),
            _ => is_true(&p.using) || is_true(&p.check),
        };
        if !open {
            continue;
        }
        let tdef = schema.tables.get(table);
        // Reading a public catalog (prices, products...) is what the table
        // is for. Found in the hunt on real apps (a Stripe pricing table).
        if !writes && tdef.is_some_and(|t| public_catalog(&table.1, t)) {
            continue;
        }
        // No `to` clause means `to public`: everyone, not only logged-in users.
        let only_logged_in = !p.roles.is_empty() && p.roles.iter().all(|r| r == "authenticated");
        let who = if only_logged_in {
            L::new("any logged-in user", "qualquer usuário logado")
        } else {
            L::new("anyone on the internet", "qualquer pessoa na internet")
        };
        let action = if writes {
            L::new("change or delete", "alterar ou apagar")
        } else {
            L::new("read", "ler")
        };
        let mut f = new_finding(rule, p.file, p.start, None);
        f.severity = match (writes, only_logged_in) {
            (true, false) => Severity::Critical,
            (true, true) => Severity::High,
            (false, false) => Severity::Medium,
            (false, true) => Severity::Low,
        };
        f.message = Some(L::new(
            format!(
                "Policy \"{name}\" on `{}` lets {} {} every row ({} using true).",
                table.1, who.en, action.en, p.cmd
            ),
            format!(
                "A policy \"{name}\" em `{}` deixa {} {} todas as linhas ({} using true).",
                table.1, who.pt, action.pt, p.cmd
            ),
        ));
        if !writes
            && tdef
                .is_some_and(|t| t.owner.is_none() && !t.columns.iter().any(|c| personal_column(c)))
        {
            // Nothing in the table ties a row to a person: it may well be
            // public on purpose.
            f.confidence = crate::model::Confidence::Low;
            f.why.push(L::new(
                "No column ties a row to a user, so the table may be public on purpose.",
                "Nenhuma coluna liga a linha a um usuário, então a tabela pode ser pública de propósito.",
            ));
        }
        if !writes {
            f.evidence = Some(L::new(
                "Fine only if this table holds public data (e.g. a product catalog). Otherwise, scope it to the row owner.",
                "Só é aceitável se a tabela guarda dados públicos (ex.: catálogo de produtos). Caso contrário, restrinja ao dono da linha.",
            ));
        }
        let entry = if only_logged_in {
            Step::new(
                StepKind::Entry,
                L::new(
                    "Signs up for an account in your app",
                    "Cria uma conta no seu app",
                ),
            )
        } else {
            anon_key_step(&loc)
        };
        let (file, line) = (f.file.clone(), f.line);
        attack_path::set(
            &mut f,
            &[
                entry,
                Step::new(
                    StepKind::Weakness,
                    L::new(
                        format!(
                            "Policy \"{name}\" on `{}` allows every row ({} using true)",
                            table.1, p.cmd
                        ),
                        format!(
                            "A policy \"{name}\" em `{}` libera todas as linhas ({} using true)",
                            table.1, p.cmd
                        ),
                    ),
                )
                .at(&file, line),
                Step::new(
                    StepKind::Impact,
                    L::new(
                        format!(
                            "Can {} every row of `{}`, not only their own",
                            action.en, table.1
                        ),
                        format!(
                            "Consegue {} todas as linhas de `{}`, não só as próprias",
                            action.pt, table.1
                        ),
                    ),
                ),
            ],
        );
        f.meta.insert("table".into(), table.1.clone());
        f.meta.insert("policy".into(), name.clone());
        out.push(f);
    }
    out
}

pub fn insecure_views(rule: &CompiledRule, project: &Project) -> Vec<Finding> {
    if !uses_supabase(project) {
        return Vec::new();
    }
    let schema = replay(project);
    let (_, loc) = anon_exposure(project);
    let mut out = Vec::new();
    for ((sch, name), v) in &schema.views {
        if v.secure || v.anon_revoked || !is_exposed_schema(sch) {
            continue;
        }
        let mut f = new_finding(rule, v.file, v.start, None);
        f.message = Some(if v.materialized {
            L::new(
                format!(
                    "Materialized view `{sch}.{name}` is readable through the API and ignores RLS."
                ),
                format!(
                    "A view materializada `{sch}.{name}` pode ser lida pela API e ignora o RLS."
                ),
            )
        } else {
            L::new(
                format!("View `{sch}.{name}` runs with its owner's rights, bypassing the RLS of the tables it reads."),
                format!("A view `{sch}.{name}` roda com os direitos do dono e ignora o RLS das tabelas que lê."),
            )
        });
        let (file, line) = (f.file.clone(), f.line);
        attack_path::set(
            &mut f,
            &[
                anon_key_step(&loc),
                Step::new(
                    StepKind::Weakness,
                    L::new(
                        format!("View `{sch}.{name}` skips the RLS of the tables it reads"),
                        format!("A view `{sch}.{name}` pula o RLS das tabelas que lê"),
                    ),
                )
                .at(&file, line),
                Step::new(
                    StepKind::Impact,
                    L::new(
                        format!("Reads every row `{name}` returns, from every user"),
                        format!("Lê todas as linhas que `{name}` devolve, de todos os usuários"),
                    ),
                ),
            ],
        );
        f.meta.insert("view".into(), name.clone());
        out.push(f);
    }
    out
}

/// Blanks out dollar-quoted bodies (`$$ ... $$`, `$fn$ ... $fn$`) and
/// single-quoted strings, so options are only read outside the body.
fn without_bodies(norm: &str) -> String {
    static TAG: OnceLock<Regex> = OnceLock::new();
    let tag = TAG.get_or_init(|| Regex::new(r"\$[a-z_]*\$").unwrap());
    let mut out = String::with_capacity(norm.len());
    let mut rest = norm;
    while let Some(m) = tag.find(rest) {
        out.push_str(&rest[..m.start()]);
        let after = &rest[m.end()..];
        match after.find(m.as_str()) {
            Some(end) => {
                out.push_str(" $$ ");
                rest = &after[end + m.as_str().len()..];
            }
            None => {
                rest = "";
            }
        }
    }
    out.push_str(rest);
    static STR: OnceLock<Regex> = OnceLock::new();
    STR.get_or_init(|| Regex::new(r"'(?:[^']|'')*'").unwrap())
        .replace_all(&out, "''")
        .into_owned()
}

#[derive(Debug, Clone)]
struct Function<'a> {
    file: &'a SourceFile,
    start: usize,
    definer: bool,
    search_path: bool,
}

/// Replays `create/alter/drop function|procedure` and keeps the final state
/// of each one (overloads are folded together by name).
fn functions(project: &Project) -> BTreeMap<(String, String), Function<'_>> {
    static RES: OnceLock<(Regex, Regex, Regex)> = OnceLock::new();
    let (create, alter, drop) = RES.get_or_init(|| {
        (
            re(r"^create\s+(?:or\s+replace\s+)?(?:function|procedure)\s+IDENT\s*\("),
            re(r"^alter\s+(?:function|procedure)\s+IDENT\s*(?:\([^)]*\))?(.*)$"),
            re(r"^drop\s+(?:function|procedure)\s+(?:if\s+exists\s+)?(.+?)(?:\s+cascade|\s+restrict)?$"),
        )
    });
    let definer = Regex::new(r"\bsecurity\s+definer\b").unwrap();
    let invoker = Regex::new(r"\bsecurity\s+invoker\b").unwrap();
    let set_path = Regex::new(r"\bset\s+search_path\b").unwrap();
    let reset_path = Regex::new(r"\breset\s+(?:search_path|all)\b").unwrap();
    let mut out = BTreeMap::new();
    for st in statements(project) {
        let n = st.norm.trim_end_matches(';').trim();
        if let Some(c) = create.captures(n) {
            let opts = without_bodies(n);
            out.insert(
                split_name(&c[1]),
                Function {
                    file: st.file,
                    start: st.start,
                    definer: definer.is_match(&opts),
                    search_path: set_path.is_match(&opts),
                },
            );
        } else if let Some(c) = alter.captures(n) {
            if let Some(f) = out.get_mut(&split_name(&c[1])) {
                let opts = without_bodies(&c[2]);
                if definer.is_match(&opts) {
                    f.definer = true;
                } else if invoker.is_match(&opts) {
                    f.definer = false;
                }
                if set_path.is_match(&opts) {
                    f.search_path = true;
                } else if reset_path.is_match(&opts) {
                    f.search_path = false;
                }
            }
        } else if let Some(c) = drop.captures(n) {
            for name in split_top_level(&c[1]) {
                let name = name.split('(').next().unwrap_or("").trim();
                out.remove(&split_name(name));
            }
        }
    }
    out
}

/// `SECURITY DEFINER` functions that do not pin their `search_path`.
pub fn definer_without_search_path(rule: &CompiledRule, project: &Project) -> Vec<Finding> {
    let mut out = Vec::new();
    for ((sch, name), func) in functions(project) {
        if !func.definer || func.search_path {
            continue;
        }
        let mut f = new_finding(rule, func.file, func.start, None);
        f.message = Some(L::new(
            format!("Function `{sch}.{name}` runs as its owner (SECURITY DEFINER) but does not set `search_path`."),
            format!("A função `{sch}.{name}` roda como o dono (SECURITY DEFINER), mas não define o `search_path`."),
        ));
        f.meta.insert("schema".into(), sch.clone());
        f.meta.insert("function".into(), name.clone());
        f.meta.insert("anchor".into(), format!("{sch}.{name}"));
        out.push(f);
    }
    out
}

#[cfg(test)]
mod definer_tests {
    use super::without_bodies;

    #[test]
    fn strips_bodies() {
        let s = "create function f() returns void language plpgsql security definer as $$ begin set search_path = public; end $$";
        let o = without_bodies(s);
        assert!(o.contains("security definer"));
        assert!(!o.contains("search_path"));
        let s = "create function f() returns int as $fn$ select 1 $fn$ language sql security definer set search_path = ''";
        assert!(without_bodies(s).contains("set search_path"));
        assert!(!without_bodies("as 'set search_path' language sql").contains("search_path"));
    }
}

#[cfg(test)]
mod statement_tests {
    use crate::project::Project;

    #[test]
    fn unparsed_alter_stays_one_statement() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("a.sql"),
            "alter function public.f() set search_path = public, pg_temp;
select 1;
alter function public.g() reset search_path",
        )
        .unwrap();
        let project = Project::load(dir.path(), &Default::default()).unwrap();
        let norms: Vec<String> = super::statements(&project)
            .into_iter()
            .map(|s| s.norm)
            .collect();
        assert_eq!(norms.len(), 3, "{norms:?}");
        assert!(norms[0].contains("set search_path") && norms[0].contains("pg_temp"));
        assert!(norms[2].starts_with("alter function") && norms[2].contains("reset search_path"));
    }
}

#[cfg(test)]
mod evidence_tests {
    use crate::scan::{scan, ScanOptions};

    fn ids(r: &crate::model::Report) -> Vec<&str> {
        r.findings.iter().map(|f| f.rule_id.as_str()).collect()
    }

    #[test]
    fn skipped_supabase_checks_say_so() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("db/migrations")).unwrap();
        std::fs::write(
            dir.path().join("db/migrations/1.sql"),
            "create table public.orders (id bigint primary key, total int);",
        )
        .unwrap();
        let r = scan(dir.path(), &ScanOptions::new()).unwrap();
        assert!(!ids(&r).contains(&"LP-SUPA-001"), "{:?}", ids(&r));
        let n = r
            .notices
            .iter()
            .find(|n| n.code == "supabase-not-detected")
            .expect("a notice when the Supabase checks are skipped");
        assert!(n.en.contains("[project] supabase = true"), "{}", n.en);

        // Said in the settings: the checks run, and no notice.
        let mut opts = ScanOptions::new();
        opts.load.supabase = Some(true);
        let r = scan(dir.path(), &opts).unwrap();
        assert!(ids(&r).contains(&"LP-SUPA-001"), "{:?}", ids(&r));
        assert!(r.notices.is_empty(), "{:?}", r.notices);
    }

    #[test]
    fn scanning_the_supabase_folder_itself_runs_the_checks() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("supabase/migrations");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("1.sql"),
            "create table public.orders (id bigint primary key, total int);",
        )
        .unwrap();
        let r = scan(&root, &ScanOptions::new()).unwrap();
        assert!(ids(&r).contains(&"LP-SUPA-001"), "{:?}", ids(&r));
        assert!(r.notices.is_empty(), "{:?}", r.notices);
    }
}

#[cfg(test)]
mod catalog_tests {
    use crate::scan::{scan, ScanOptions};

    fn supa002(sql: &str) -> Vec<crate::model::Finding> {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path().join("supabase/migrations");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("1.sql"), sql).unwrap();
        let r = scan(dir.path(), &ScanOptions::new()).unwrap();
        r.findings
            .into_iter()
            .filter(|f| f.rule_id == "LP-SUPA-002")
            .collect()
    }

    #[test]
    fn a_catalog_name_alone_does_not_hide_an_open_table() {
        // QA repros: both were dropped in silence.
        for sql in [
            "create table public.public_orders (id bigint primary key, total int, status text, delivery text);
alter table public.public_orders enable row level security;
create policy \"read\" on public.public_orders for select using (true);",
            "create table public.plans (id text primary key, name text, price int, internal_notes text, partner_discount int);
alter table public.plans enable row level security;
create policy \"read\" on public.plans for select using (true);",
        ] {
            let f = supa002(sql);
            assert_eq!(f.len(), 1, "{sql}");
            assert_eq!(f[0].confidence, crate::model::Confidence::Low);
        }
        // A real price list stays quiet.
        assert!(supa002(
            "create table public.prices (id text primary key, amount int not null, currency text);
alter table public.prices enable row level security;
create policy \"read\" on public.prices for select using (true);"
        )
        .is_empty());
    }
}
