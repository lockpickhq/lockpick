// SPDX-License-Identifier: AGPL-3.0-only
//! Runs the rules over a loaded project.

use crate::builtin;
use crate::cache::{FileKey, ScanCache};
use crate::i18n::L;
use crate::lang;
use crate::model::{Category, Confidence, Finding, Report, Severity, SnippetLine};
use crate::project::{FileKind, LoadOptions, Project, SourceFile};
use crate::rule::{CompiledDetector, CompiledRule, FileFilter, RuleSet, Scope};
use crate::secrets;
use anyhow::Result;
use rayon::prelude::*;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;
use streaming_iterator::StreamingIterator;
use tree_sitter::QueryCursor;

#[derive(Debug, Default, Clone)]
pub struct ScanOptions {
    pub load: LoadOptions,
    /// Only run these rule ids (empty = all).
    pub only_rules: Vec<String>,
    /// Extra OSV advisory files or folders (offline).
    pub osv_paths: Vec<PathBuf>,
    /// The full advisory base `lockpick db update` installed, verified by
    /// the caller ([`crate::osvdb::load_installed`]). `None`: only the base
    /// built into the binary (and `osv_paths`).
    pub advisory_db: Option<Arc<crate::osvdb::AdvisoryDb>>,
}

impl ScanOptions {
    pub fn new() -> Self {
        ScanOptions {
            load: LoadOptions {
                use_git: true,
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

/// A step of a scan, reported as it really happens (for progress bars).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "stage", rename_all = "kebab-case")]
pub enum Progress {
    /// Walking the folder and reading text files.
    Reading,
    /// Files read; per-file rules are about to run.
    Read { files: usize },
    /// Per-file rules (secrets, regexes, tree-sitter queries).
    Files { done: usize, total: usize },
    /// A project-wide analyzer (Supabase schema replay, OSV, ...) finished.
    Analyzer {
        rule_id: String,
        name: String,
        done: usize,
        total: usize,
    },
    /// Suppressions, de-duplication and fingerprints.
    Finishing,
}

/// Scans a folder with the bundled rules.
pub fn scan(root: &Path, opts: &ScanOptions) -> Result<Report> {
    scan_with(crate::rule::builtin_rules(), root, opts)
}

pub fn scan_with(rules: &RuleSet, root: &Path, opts: &ScanOptions) -> Result<Report> {
    scan_with_progress(rules, root, opts, &|_| {})
}

/// Like [`scan_with`], calling `progress` at every real step. The callback
/// may run on worker threads and is throttled to about 1% steps per stage.
pub fn scan_with_progress(
    rules: &RuleSet,
    root: &Path,
    opts: &ScanOptions,
    progress: &(dyn Fn(Progress) + Sync),
) -> Result<Report> {
    scan_with_control(rules, root, opts, &ScanControl::default(), progress)
}

/// How a long-running caller steers a scan: the scan cache and a stop
/// signal. `ScanControl::default()` is a plain scan.
#[derive(Debug, Default, Clone)]
pub struct ScanControl {
    /// Folder of the scan cache (C6), usually [`crate::cache::default_dir`].
    /// Files that were clean last time are not scanned again; the report is
    /// identical to a scan without cache.
    pub cache_dir: Option<PathBuf>,
    /// Set to `true` from any thread to stop the scan between files and
    /// between analyzers. The scan then returns a [`Cancelled`] error and
    /// leaves the cache as it was.
    pub cancel: Option<Arc<AtomicBool>>,
}

impl ScanControl {
    fn cancelled(&self) -> bool {
        self.cancel
            .as_ref()
            .is_some_and(|c| c.load(Ordering::Relaxed))
    }
}

/// The error of a scan stopped through [`ScanControl::cancel`]. Callers
/// tell it apart with `err.is::<Cancelled>()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cancelled;

impl std::fmt::Display for Cancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("scan cancelled")
    }
}

impl std::error::Error for Cancelled {}

/// Like [`scan_with_progress`], with a cache and a stop signal.
pub fn scan_with_control(
    rules: &RuleSet,
    root: &Path,
    opts: &ScanOptions,
    control: &ScanControl,
    progress: &(dyn Fn(Progress) + Sync),
) -> Result<Report> {
    let start = Instant::now();
    progress(Progress::Reading);
    let project = Project::load(root, &opts.load)?;
    if control.cancelled() {
        return Err(Cancelled.into());
    }
    progress(Progress::Read {
        files: project.files.len(),
    });
    let active: Vec<&CompiledRule> = rules
        .rules
        .iter()
        .filter(|r| {
            opts.only_rules.is_empty()
                || opts
                    .only_rules
                    .iter()
                    .any(|id| id.eq_ignore_ascii_case(&r.rule.id))
        })
        .collect();
    let ctx = builtin::Ctx {
        project: &project,
        osv_paths: &opts.osv_paths,
        advisory_db: opts.advisory_db.as_deref(),
    };

    let cache = control
        .cache_dir
        .as_deref()
        .and_then(|dir| ScanCache::open(dir, &project.root, &active));
    let total = project.files.len();
    let step = (total / 100).max(1);
    let done = AtomicUsize::new(0);
    let per_file: Vec<(Vec<Finding>, Option<FileKey>)> = project
        .files
        .par_iter()
        .map(|file| {
            if control.cancelled() {
                return (Vec::new(), None);
            }
            let key = cache.as_ref().map(|c| (c, c.key_of(file)));
            let out = match key {
                Some((c, k)) if c.is_clean(&k) => Vec::new(),
                _ => scan_file(file, &active),
            };
            let n = done.fetch_add(1, Ordering::Relaxed) + 1;
            if n % step == 0 || n == total {
                progress(Progress::Files { done: n, total });
            }
            let clean = key.filter(|_| out.is_empty()).map(|(_, k)| k);
            (out, clean)
        })
        .collect();
    if control.cancelled() {
        return Err(Cancelled.into());
    }
    let mut clean = Vec::new();
    let mut findings: Vec<Finding> = Vec::new();
    for (out, key) in per_file {
        findings.extend(out);
        clean.extend(key);
    }
    // A verification scan sees contents that are not on disk: it reads the
    // cache but never rewrites it.
    if let Some(c) = cache.filter(|_| opts.load.overlay.is_empty()) {
        c.save(clean);
    }

    let analyzers: Vec<(&CompiledRule, &str)> = active
        .iter()
        .flat_map(|rule| {
            rule.detectors.iter().filter_map(move |d| match d {
                CompiledDetector::Builtin { name } => Some((*rule, name.as_str())),
                _ => None,
            })
        })
        .collect();
    // Split the migrations once, up front, so the analyzers that replay
    // them share it instead of racing to build it (M-P1).
    project.sql_statements();
    // The report stats replay the migrations too: run them alongside.
    let (builtin_findings, stats) = rayon::join(
        || run_analyzers(&analyzers, &ctx, control, progress),
        || builtin::stats(&project, &active),
    );
    if control.cancelled() {
        return Err(Cancelled.into());
    }
    findings.extend(builtin_findings);

    progress(Progress::Finishing);
    let findings = finish(&project, findings);
    let rule_categories = active
        .iter()
        .map(|r| {
            (
                r.rule.id.clone(),
                Category::from_rule(&r.rule.category, &r.rule.id),
            )
        })
        .collect();
    let advisory_db = active
        .iter()
        .any(|r| {
            r.detectors.iter().any(
                |d| matches!(d, CompiledDetector::Builtin { name } if name == "osv-dependencies"),
            )
        })
        .then(|| crate::osvdb::info(opts.advisory_db.as_deref()));
    let mut notices = Vec::new();
    let supabase_rules = analyzers
        .iter()
        .any(|(_, name)| matches!(*name, "supabase-rls" | "supabase-insecure-view"));
    let skipped = if supabase_rules {
        builtin::supabase::skipped_objects(&project)
    } else {
        0
    };
    if skipped > 0 {
        notices.push(crate::model::Notice::new(
            "supabase-not-detected",
            format!(
                "The Supabase checks (SUPA-*) did not run: nothing here says the project uses Supabase, so the {skipped} table(s)/view(s) in its SQL were not checked for RLS. If it does, add `[project] supabase = true` to lockpick.toml, or scan the folder that has supabase/."
            ),
            format!(
                "As checagens do Supabase (SUPA-*) não rodaram: nada aqui diz que o projeto usa Supabase, então as {skipped} tabela(s)/view(s) do SQL não foram conferidas quanto a RLS. Se usa, ponha `[project] supabase = true` no lockpick.toml, ou varra a pasta que tem supabase/."
            ),
        ));
    }
    Ok(Report {
        root: root.display().to_string(),
        findings,
        files_scanned: project.files.len(),
        rules_run: active.len(),
        duration_ms: start.elapsed().as_millis(),
        stats,
        project: Some(project.info.clone()),
        skipped: project.skipped.clone(),
        rule_categories,
        advisory_db,
        hidden: Vec::new(),
        notices,
    })
}

/// Runs the project-wide analyzers in parallel, reporting each one.
fn run_analyzers(
    analyzers: &[(&CompiledRule, &str)],
    ctx: &builtin::Ctx,
    control: &ScanControl,
    progress: &(dyn Fn(Progress) + Sync),
) -> Vec<Finding> {
    let a_total = analyzers.len();
    let a_done = AtomicUsize::new(0);
    analyzers
        .par_iter()
        .flat_map_iter(|(rule, name)| {
            if control.cancelled() {
                return Vec::new();
            }
            let out = builtin::run(name, rule, ctx);
            progress(Progress::Analyzer {
                rule_id: rule.rule.id.clone(),
                name: name.to_string(),
                done: a_done.fetch_add(1, Ordering::Relaxed) + 1,
                total: a_total,
            });
            out
        })
        .collect()
}

/// Removes suppressed and duplicated findings, sorts and fingerprints them.
fn finish(project: &Project, mut findings: Vec<Finding>) -> Vec<Finding> {
    findings.retain(|f| {
        let Some(file) = project.file(&f.file) else {
            return true;
        };
        !is_suppressed(file, f.line, &f.rule_id)
    });
    findings.sort_by(|a, b| {
        b.severity
            .cmp(&a.severity)
            .then_with(|| a.rule_id.cmp(&b.rule_id))
            .then_with(|| a.file.cmp(&b.file))
            .then_with(|| a.line.cmp(&b.line))
            .then_with(|| a.column.cmp(&b.column))
    });
    let mut seen = HashSet::new();
    findings.retain(|f| seen.insert((f.rule_id.clone(), f.file.clone(), f.line)));
    findings.iter_mut().for_each(settle_confidence);
    fingerprint_all(project, &mut findings);
    findings
}

/// Meta keys that name what a finding is about, independent of where it
/// sits in the file. Offsets (`secret_start`, ...) and lists that shrink as
/// things get fixed (`missing`, `vars`) are left out on purpose.
const IDENTITY_KEYS: &[&str] = &[
    "schema", "table", "policy", "view", "package", "advisory", "var",
];

/// What a finding is anchored to (ADR 0001, section 1.4): `meta.anchor`,
/// else its identity keys, else the flagged line, normalized.
fn anchor(project: &Project, f: &Finding) -> String {
    if let Some(a) = f.meta.get("anchor") {
        return format!("a:{a}");
    }
    let ids: Vec<String> = IDENTITY_KEYS
        .iter()
        .filter_map(|k| f.meta.get(*k).map(|v| format!("{k}={v}")))
        .collect();
    if !ids.is_empty() {
        return format!("m:{}", ids.join("\u{1f}"));
    }
    let Some(file) = project.file(&f.file) else {
        return String::new();
    };
    let mut line = file.line_text(f.line).to_string();
    // The finding's own secret never goes into the hash.
    let span = (
        f.meta
            .get("secret_start")
            .and_then(|s| s.parse::<usize>().ok()),
        f.meta
            .get("secret_end")
            .and_then(|s| s.parse::<usize>().ok()),
    );
    if let (Some(s), Some(e)) = span {
        if let Some(value) = file.content.get(s..e) {
            for part in value.lines().filter(|p| !p.is_empty()) {
                line = line.replace(part, "\u{1f}");
            }
        }
    }
    format!("l:{}", normalize_line(&line))
}

/// Collapses whitespace and drops long opaque tokens (keys, hashes, ids), so
/// the anchor survives re-indentation and never carries a secret.
pub fn normalize_line(line: &str) -> String {
    let mut out = String::new();
    for word in line.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&drop_opaque(word));
    }
    out
}

fn drop_opaque(word: &str) -> String {
    let opaque = |c: char| c.is_ascii_alphanumeric() || "+/=_-.".contains(c);
    let mut out = String::new();
    let mut run = String::new();
    let flush = |run: &mut String, out: &mut String| {
        let letters = run.chars().any(|c| c.is_ascii_alphabetic());
        let digits = run.chars().any(|c| c.is_ascii_digit());
        if run.len() >= 16 && letters && digits {
            out.push('\u{1f}');
        } else {
            out.push_str(run);
        }
        run.clear();
    };
    for c in word.chars() {
        if opaque(c) {
            run.push(c);
        } else {
            flush(&mut run, &mut out);
            out.push(c);
        }
    }
    flush(&mut run, &mut out);
    out
}

/// Gives every finding its stable fingerprint: rule, file, anchor and the
/// occurrence among findings with the same three, in file order.
fn fingerprint_all(project: &Project, findings: &mut [Finding]) {
    let mut order: Vec<usize> = (0..findings.len()).collect();
    order.sort_by(|&a, &b| {
        let (x, y) = (&findings[a], &findings[b]);
        (&x.rule_id, &x.file, x.line, x.column).cmp(&(&y.rule_id, &y.file, y.line, y.column))
    });
    let mut seen: HashMap<(String, String, String), usize> = HashMap::new();
    for i in order {
        let a = anchor(project, &findings[i]);
        let f = &mut findings[i];
        let n = seen
            .entry((f.rule_id.clone(), f.file.clone(), a.clone()))
            .or_insert(0);
        f.fingerprint = stable_fingerprint(&f.rule_id, &f.file, &a, *n);
        *n += 1;
    }
}

/// `sha256("lockpick-fp-v2\0" rule \0 file \0 anchor \0 occurrence)`, first 128 bits.
pub fn stable_fingerprint(rule_id: &str, file: &str, anchor: &str, occurrence: usize) -> String {
    let mut h = Sha256::new();
    for part in [
        "lockpick-fp-v2",
        rule_id,
        file,
        anchor,
        &occurrence.to_string(),
    ] {
        h.update(part.as_bytes());
        h.update([0u8]);
    }
    h.finalize()[..16]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// `lockpick-ignore` (optionally followed by rule ids) on the line or the
/// line above silences a finding.
fn is_suppressed(file: &SourceFile, line: usize, rule_id: &str) -> bool {
    [line, line.saturating_sub(1)]
        .iter()
        .any(|&l| silences(file.line_text(l), rule_id))
}

/// True when `text` (one line) holds a `lockpick-ignore` that covers
/// `rule_id`: one with no rule ids, or one that names it.
pub(crate) fn silences(text: &str, rule_id: &str) -> bool {
    match text.find("lockpick-ignore") {
        None => false,
        Some(i) => {
            let rest = &text[i + "lockpick-ignore".len()..];
            let ids: Vec<&str> = rest
                .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
                .filter(|s| s.starts_with("LP-"))
                .collect();
            ids.is_empty() || ids.iter().any(|id| id.eq_ignore_ascii_case(rule_id))
        }
    }
}

/// FNV-1a, stable across platforms and versions. Not used for findings any
/// more (see [`stable_fingerprint`]); kept for callers hashing their own data.
pub fn fingerprint(parts: &[&str]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for p in parts {
        for b in p.bytes().chain([0u8]) {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
    }
    format!("{h:016x}")
}

fn scope_ok(filter: &FileFilter, file: &SourceFile) -> bool {
    match filter.scope {
        Scope::Any => true,
        Scope::Client => file.client,
        Scope::Server => !file.client,
    }
}

fn applies(filter: &FileFilter, file: &SourceFile) -> bool {
    (filter.include_bundles || !file.in_bundle)
        && (!filter.committed_only || file.committed)
        && scope_ok(filter, file)
        && filter.accepts_path(&file.rel)
        && filter.accepts_content(&file.content)
}

fn scan_file(file: &SourceFile, rules: &[&CompiledRule]) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut tree = None;
    for rule in rules {
        for d in &rule.detectors {
            match d {
                CompiledDetector::Regex {
                    filter,
                    re,
                    mask,
                    message,
                    severity,
                    once_per_file,
                    confidence,
                    why,
                } => {
                    if !applies(filter, file) {
                        continue;
                    }
                    for caps in re.captures_iter(&file.content) {
                        let m = caps.get(0).unwrap();
                        let vars: Vec<(&str, &str)> = re
                            .capture_names()
                            .flatten()
                            .filter_map(|n| caps.name(n).map(|c| (n, c.as_str())))
                            .collect();
                        let masked = mask.then(|| m.as_str());
                        let mut f = new_finding(rule, file, m.start(), masked);
                        f.severity = severity.unwrap_or(rule.rule.severity);
                        f.message = message.as_ref().map(|l| l.fill(&vars));
                        f.confidence = *confidence;
                        let shown = if *mask {
                            secrets::mask(m.as_str())
                        } else {
                            m.as_str().to_string()
                        };
                        f.why = why_lines(filter, file, f.line, &shown);
                        f.why.extend(why.as_ref().map(|l| l.fill(&vars)));
                        for (k, v) in &vars {
                            f.meta.insert(k.to_string(), v.to_string());
                        }
                        out.push(f);
                        if *once_per_file {
                            break;
                        }
                    }
                }
                CompiledDetector::Secret {
                    filter,
                    re,
                    jwt_role,
                    min_entropy,
                    severity,
                    env_name,
                    message,
                    confidence,
                    why,
                } => {
                    // Secret detectors also look inside build output.
                    if !(scope_ok(filter, file)
                        && filter.accepts_path(&file.rel)
                        && filter.accepts_content(&file.content))
                    {
                        continue;
                    }
                    for caps in re.captures_iter(&file.content) {
                        let whole = caps.get(0).unwrap();
                        let secret = caps.name("secret").unwrap_or(whole);
                        let value = secret.as_str();
                        if secrets::is_placeholder(value)
                            || (*min_entropy > 0.0 && secrets::entropy(value) < *min_entropy)
                        {
                            continue;
                        }
                        if let Some(role) = jwt_role {
                            if secrets::jwt_role(value).as_deref() != Some(role.as_str()) {
                                continue;
                            }
                        }
                        let (line, _) = file.position(secret.start());
                        let public_env = matches!(file.kind, FileKind::Env | FileKind::EnvExample)
                            && secrets::env_line_is_public(file.line_text(line));
                        // A git-ignored .env file is the right place for a secret.
                        if file.kind == FileKind::Env && !file.committed && !public_env {
                            continue;
                        }
                        let mut f = new_finding(rule, file, secret.start(), Some(value));
                        f.severity = severity.unwrap_or(rule.rule.severity);
                        f.message = message.clone();
                        f.confidence = *confidence;
                        f.why = why_lines(filter, file, f.line, &secrets::mask(value));
                        if jwt_role.is_some() {
                            f.why.push(L::new(
                                format!(
                                    "It is a signed token whose role is `{}`.",
                                    jwt_role.as_deref().unwrap_or_default()
                                ),
                                format!(
                                    "É um token assinado cujo papel (role) é `{}`.",
                                    jwt_role.as_deref().unwrap_or_default()
                                ),
                            ));
                        }
                        if *min_entropy > 0.0 {
                            f.why.push(L::new(
                                "The value is random enough to be a real key, not a placeholder.",
                                "O valor é aleatório o bastante para ser uma chave real, não um exemplo.",
                            ));
                        }
                        if public_env {
                            f.why.push(L::new(
                                "The variable name makes the framework ship it to the browser.",
                                "O nome da variável faz o framework enviá-la ao navegador.",
                            ));
                        } else if file.kind == FileKind::Env && file.committed {
                            f.why.push(L::new(
                                "This .env file is not ignored by git, so it gets committed.",
                                "Este arquivo .env não é ignorado pelo git, então vai para o repositório.",
                            ));
                        }
                        f.why.extend(why.clone());
                        if file.client || public_env {
                            f.client_exposed = true;
                            f.severity = Severity::Critical;
                        }
                        if let Some(env) = env_name {
                            f.meta.insert("env_name".into(), env.clone());
                        }
                        f.meta
                            .insert("secret_start".into(), secret.start().to_string());
                        f.meta.insert("secret_end".into(), secret.end().to_string());
                        out.push(f);
                    }
                }
                CompiledDetector::Query {
                    filter,
                    query,
                    unless,
                    message,
                    severity,
                    once_per_file,
                    confidence,
                    why,
                } => {
                    let Some(g) = file.grammar else { continue };
                    if !applies(filter, file) {
                        continue;
                    }
                    let Some(query) = query.get(g) else {
                        continue;
                    };
                    if tree.is_none() {
                        tree = lang::parse(g, &file.content);
                    }
                    let Some(t) = tree.as_ref() else { continue };
                    let report_idx = query.capture_index_for_name("report");
                    let body_idx = query.capture_index_for_name("body");
                    let unless = unless.as_ref().and_then(|u| u.get(g));
                    let mut cursor = QueryCursor::new();
                    let mut matches = cursor.matches(query, t.root_node(), file.content.as_bytes());
                    let mut seen = HashSet::new();
                    while let Some(m) = matches.next() {
                        let node = m
                            .captures()
                            .iter()
                            .find(|c| Some(c.index) == report_idx)
                            .or_else(|| m.captures().first())
                            .map(|c| c.node);
                        let Some(node) = node else { continue };
                        if let Some(u) = unless {
                            let body = m
                                .captures()
                                .iter()
                                .find(|c| Some(c.index) == body_idx)
                                .map_or(node, |c| c.node);
                            if found_inside(u, body, file.content.as_bytes()) {
                                continue;
                            }
                        }
                        if !seen.insert(node.start_byte()) {
                            continue;
                        }
                        let mut f = new_finding(rule, file, node.start_byte(), None);
                        f.severity = severity.unwrap_or(rule.rule.severity);
                        let text = &file.content[node.byte_range()];
                        f.message = message.as_ref().map(|l| l.fill(&[("report", text)]));
                        f.confidence = *confidence;
                        f.why = why_lines(filter, file, f.line, text);
                        f.why
                            .extend(why.as_ref().map(|l| l.fill(&[("report", text)])));
                        f.meta.insert("report".into(), text.to_string());
                        out.push(f);
                        if *once_per_file {
                            break;
                        }
                    }
                }
                CompiledDetector::Builtin { .. } => {}
            }
        }
    }
    out
}

/// Whether `query` matches inside `body`, every `@used` capture of the
/// match being read again later in `body`.
fn found_inside(query: &tree_sitter::Query, body: tree_sitter::Node, src: &[u8]) -> bool {
    let used = query.capture_index_for_name("used");
    let mut cursor = QueryCursor::new();
    let mut matches = cursor.matches(query, body, src);
    while let Some(m) = matches.next() {
        let ok = m
            .captures()
            .iter()
            .filter(|c| Some(c.index) == used)
            .all(|c| read_later(body, &src[c.node.byte_range()], c.node.end_byte(), src));
        if ok {
            return true;
        }
    }
    false
}

/// Whether an identifier named `name` appears in `body` after byte `after`.
fn read_later(body: tree_sitter::Node, name: &[u8], after: usize, src: &[u8]) -> bool {
    let mut walk = body.walk();
    let mut stack = vec![body];
    while let Some(n) = stack.pop() {
        if n.end_byte() <= after {
            continue;
        }
        if n.start_byte() >= after
            && matches!(n.kind(), "identifier" | "shorthand_property_identifier")
            && &src[n.byte_range()] == name
        {
            return true;
        }
        stack.extend(n.children(&mut walk));
    }
    false
}

/// Builds a finding at a byte offset, with a masked snippet as proof.
pub fn new_finding(
    rule: &CompiledRule,
    file: &SourceFile,
    byte: usize,
    secret: Option<&str>,
) -> Finding {
    let (line, column) = file.position(byte);
    Finding {
        rule_id: rule.rule.id.clone(),
        severity: rule.rule.severity,
        file: file.rel.clone(),
        line,
        column,
        snippet: snippet(file, line, column, secret),
        message: None,
        evidence: None,
        client_exposed: false,
        confidence: rule.rule.confidence,
        why: Vec::new(),
        fingerprint: String::new(),
        meta: BTreeMap::new(),
    }
}

/// Longest piece of matched code quoted in a "why" line.
const MAX_QUOTE: usize = 60;

/// First line of `text`, trimmed and cut to [`MAX_QUOTE`] characters.
fn quote(text: &str) -> String {
    let first = text
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("");
    let first = secrets::mask_all(first);
    let mut q: String = first.chars().take(MAX_QUOTE).collect();
    if first.chars().count() > MAX_QUOTE || text.trim().lines().count() > 1 {
        q.push('…');
    }
    q.replace('`', "'")
}

/// The facts behind a per-file finding: what matched and where, what else
/// the detector required in the file, and that the safeguards it looks for
/// are missing.
fn why_lines(filter: &FileFilter, file: &SourceFile, line: usize, matched: &str) -> Vec<L> {
    let q = quote(matched);
    let mut out = vec![L::new(
        format!("Line {line} has `{q}`."),
        format!("A linha {line} tem `{q}`."),
    )];
    for re in filter.must() {
        if let Some(m) = re.find(&file.content) {
            let (l, _) = file.position(m.start());
            if l == line {
                continue;
            }
            let q = quote(m.as_str());
            out.push(L::new(
                format!("The same file has `{q}` (line {l}), which this rule needs to apply."),
                format!("O mesmo arquivo tem `{q}` (linha {l}), que é o que faz a regra valer."),
            ));
        }
    }
    if filter.has_safeguards() {
        out.push(L::new(
            "None of the safeguards this rule looks for appear anywhere in the file.",
            "Nenhuma das proteções que esta regra procura aparece no arquivo.",
        ));
    }
    if file.client {
        out.push(exposure_note());
    }
    out
}

/// Paths of tests, examples, fixtures and stories: code that usually does
/// not run in production, so a finding there is less certain.
pub fn is_test_like(rel: &str) -> bool {
    const DIRS: &[&str] = &[
        "test",
        "tests",
        "__tests__",
        "__mocks__",
        "mocks",
        "spec",
        "specs",
        "e2e",
        "cypress",
        "playwright",
        "fixture",
        "fixtures",
        "example",
        "examples",
        "sample",
        "samples",
        "demo",
        "stories",
        "storybook",
        "testdata",
        "test-data",
    ];
    let lower = rel.to_ascii_lowercase();
    let mut parts: Vec<&str> = lower.split('/').collect();
    let name = parts.pop().unwrap_or("");
    parts.iter().any(|p| DIRS.contains(p))
        || [".test.", ".spec.", ".stories.", ".e2e.", "_test."]
            .iter()
            .any(|m| name.contains(m))
}

/// Confidence and "why" lines that depend on where a finding is: lower in
/// test and example code (except leaked secrets, which are real anywhere),
/// and a fallback line for analyzers that do not explain themselves.
fn settle_confidence(f: &mut Finding) {
    if f.why.is_empty() {
        if let Some(code) = f.snippet.iter().find(|s| s.highlight) {
            let q = quote(&code.text);
            if !q.is_empty() {
                f.why.push(L::new(
                    format!("Line {} has `{q}`.", f.line),
                    format!("A linha {} tem `{q}`.", f.line),
                ));
            }
        }
        if let Some(m) = &f.message {
            f.why.push(m.clone());
        }
    }
    let secret = f.meta.contains_key("secret_start");
    if !secret && is_test_like(&f.file) && f.confidence > Confidence::Low {
        f.confidence = f.confidence.lower();
        f.why.push(L::new(
            "The file looks like a test, example or fixture, so it may never run in production: confidence lowered.",
            "O arquivo parece ser de teste, exemplo ou fixture e pode nunca rodar em produção: confiança reduzida.",
        ));
    }
}

const MAX_LINE: usize = 160;

/// The flagged line plus one line of context on each side. Minified lines
/// are cut around the match; secrets are masked.
pub fn snippet(
    file: &SourceFile,
    line: usize,
    column: usize,
    secret: Option<&str>,
) -> Vec<SnippetLine> {
    let from = line.saturating_sub(1).max(1);
    let to = (line + 1).min(file.line_count());
    (from..=to)
        .map(|l| {
            let mut text = secrets::mask_all(file.line_text(l));
            if let Some(s) = secret {
                // Mask every line of a multi-line secret (e.g. a PEM key).
                for part in s.lines().filter(|p| p.len() >= 8) {
                    text = text.replace(part, &secrets::mask(part));
                }
            }
            let chars: Vec<char> = text.chars().collect();
            if chars.len() > MAX_LINE {
                let center = if l == line {
                    column.saturating_sub(1)
                } else {
                    0
                };
                let start = center
                    .saturating_sub(50)
                    .min(chars.len().saturating_sub(MAX_LINE));
                let end = (start + MAX_LINE).min(chars.len());
                let mut t: String = chars[start..end].iter().collect();
                if start > 0 {
                    t.insert(0, '…');
                }
                if end < chars.len() {
                    t.push('…');
                }
                text = t;
            }
            SnippetLine {
                line: l,
                text,
                highlight: l == line,
            }
        })
        .collect()
}

/// "This file is shipped to every visitor's browser."
pub fn exposure_note() -> L {
    L::new(
        "This code is shipped to every visitor's browser, where anyone can read it.",
        "Este código é enviado ao navegador de todo visitante, onde qualquer pessoa pode lê-lo.",
    )
}
