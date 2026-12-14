// SPDX-License-Identifier: AGPL-3.0-only
//! Suggested patches for common findings, verified by re-scanning.
//!
//! Fixers never touch the disk on their own: they build a [`FixPlan`] (new
//! file contents). The caller can show the diff, re-scan with the plan as an
//! overlay to prove the findings close, and only then write it, in one
//! transaction (see [`tx`]): every file changes, or none does.

use crate::i18n::L;
use crate::lang::{self, Grammar};
use crate::model::{Finding, Report};
use crate::project::{FileKind, LoadOptions, Project};
use crate::rule::builtin_rules;
use crate::safe_fs;
use crate::scan::{scan, ScanOptions};
use crate::secrets;
use anyhow::{bail, Context, Result};
use regex::Regex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub mod all;
pub mod journal;
pub mod tx;
pub use all::{plan_all, plan_all_selection, FixAll};
pub use journal::{legacy_in_project, Journals, KeyUnavailable, Sealer};
pub use tx::{
    pending, recover, Applied, ApplyOptions, FixProgress, Pending, Recovered, PENDING_MESSAGE,
};

/// "Ask your AI to fix it" (N1): the text for the AI, and the re-check.
pub mod prompt;

#[derive(Debug, Clone)]
pub struct Patch {
    pub file: String,
    /// `None` when the patch creates the file.
    pub before: Option<String>,
    pub after: String,
    pub rules: BTreeSet<String>,
}

impl Patch {
    /// Unified diff, like `git diff`. It holds every line it changes in
    /// full, secrets included: never send it to a page or a log as is (see
    /// [`Patch::diff_masked`]).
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

/// Starts and ends a hidden secret in [`Patch::diff_masked`]: Unicode
/// private-use characters, which no source file of a project holds.
pub const HIDDEN_OPEN: char = '\u{E000}';
pub const HIDDEN_CLOSE: char = '\u{E001}';

impl Patch {
    /// The diff as shown to the user (S2): every value in `secrets` (the
    /// plan's [`FixPlan::secrets`]) becomes `\u{E000}secret:<index>:<chars>\u{E001}`,
    /// which the screen shows as "hidden value (N characters)" and can ask
    /// Rust to reveal by index; any other known key format or sensitive
    /// `NAME=value` is masked for good ([`secrets::mask_all`]).
    pub fn diff_masked(&self, secrets: &[String]) -> String {
        let mut out = String::new();
        // The marker characters never come from a file: a repository cannot
        // write a marker of its own and have the page show a secret there.
        let plain = |s: &str| s.replace([HIDDEN_OPEN, HIDDEN_CLOSE], "\u{FFFD}");
        for line in self.diff().split_inclusive('\n') {
            let mut l = plain(line);
            for (i, s) in secrets.iter().enumerate() {
                let s = plain(s);
                if l.contains(s.as_str()) {
                    let marker = format!(
                        "{HIDDEN_OPEN}secret:{i}:{}{HIDDEN_CLOSE}",
                        s.chars().count()
                    );
                    l = l.replace(s.as_str(), &marker);
                }
            }
            let (body, end) = match l.strip_suffix('\n') {
                Some(b) => (b.to_string(), "\n"),
                None => (l, ""),
            };
            // The +/-/space of a diff line is not part of the text: masking
            // reads `NAME=value` from the start of the line.
            let marked = ['+', '-', ' '].into_iter().find(|c| {
                body.starts_with(*c) && !body.starts_with("+++") && !body.starts_with("---")
            });
            match marked {
                Some(c) => {
                    out.push(c);
                    out.push_str(&secrets::mask_all(&body[1..]));
                }
                None => out.push_str(&secrets::mask_all(&body)),
            }
            out.push_str(end);
        }
        out
    }
}

/// Something the user still has to do by hand (rotate a key, redeploy...).
#[derive(Debug, Clone)]
pub struct Note {
    pub rule_id: String,
    pub text: L,
}

/// Two rules rewrote the same lines of a file. The plan is coherent (each
/// fixer saw the other's result), but one rule's change cannot be taken
/// without the other's, so the plan is not applied until this is resolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    pub file: String,
    pub rules: Vec<String>,
}

/// What a batch fixes: rules, single findings, or both (their union). Both
/// empty: everything that has an automatic fix.
#[derive(Debug, Clone, Default)]
pub struct Selection {
    pub rules: Vec<String>,
    pub fingerprints: Vec<String>,
}

impl Selection {
    fn wants(&self, f: &Finding) -> bool {
        (self.rules.is_empty() && self.fingerprints.is_empty())
            || self
                .rules
                .iter()
                .any(|r| r.eq_ignore_ascii_case(&f.rule_id))
            || self.fingerprints.contains(&f.fingerprint)
    }
}

#[derive(Debug, Default)]
pub struct FixPlan {
    /// One per file, sorted by path.
    pub patches: Vec<Patch>,
    pub notes: Vec<Note>,
    /// Fingerprints of the findings the plan addresses.
    pub targeted: Vec<String>,
    pub conflicts: Vec<Conflict>,
    /// Secret values the patches move out of the code (a key replaced by
    /// `process.env.X`, the value of a renamed variable), longest first:
    /// [`Patch::diff_masked`] hides them from the screen (S2).
    pub secrets: Vec<String>,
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

    /// One token for the whole plan: a hash of every patch's file, content
    /// before and content after. The user approves a token; applying with
    /// it fails if the plan changed in between.
    pub fn token(&self) -> String {
        let mut h = Sha256::new();
        h.update(b"lockpick-fix-v1");
        for p in &self.patches {
            h.update([0]);
            h.update(p.file.as_bytes());
            match &p.before {
                Some(b) => {
                    h.update([0, 1]);
                    h.update(b.as_bytes());
                }
                None => h.update([0, 2]),
            }
            h.update([0]);
            h.update(p.after.as_bytes());
        }
        h.finalize()[..16]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    /// Checks that every patch can be written: no conflict, the path stays
    /// inside the project with no symlink or junction on the way, the file
    /// is UTF-8 text, and it is still byte for byte what the plan was made
    /// from.
    pub fn check(&self, root: &Path) -> Result<()> {
        if let Some(c) = self.conflicts.first() {
            bail!(
                "{}: the fixes of {} change the same lines; fix one rule at a time",
                c.file,
                c.rules.join(" and ")
            );
        }
        for p in &self.patches {
            safe_fs::check(root, &p.file)?;
            let now = safe_fs::read_bytes(root, &p.file)?;
            if now
                .as_deref()
                .is_some_and(|b| std::str::from_utf8(b).is_err())
            {
                bail!(
                    "{} is not UTF-8 text, so Lockpick will not rewrite it; fix it by hand",
                    p.file
                );
            }
            if now.as_deref() != p.before.as_deref().map(str::as_bytes) {
                bail!("{} changed since the fix was planned; run it again", p.file);
            }
        }
        Ok(())
    }

    /// Writes every patch in one transaction ([`FixPlan::apply_tx`]). No
    /// backup: see [`FixPlan::apply_with_backup`].
    pub fn apply(&self, root: &Path) -> Result<()> {
        self.apply_tx(root, &ApplyOptions::default(), &|_| {})
            .map(|_| ())
    }

    /// Like [`FixPlan::apply`], saving what is on disk to
    /// `.lockpick/backups/<id>.json` first. Returns the backup id; [`undo`]
    /// puts the files back.
    pub fn apply_with_backup(&self, root: &Path) -> Result<String> {
        let opts = ApplyOptions {
            backup: true,
            ..Default::default()
        };
        let applied = self.apply_tx(root, &opts, &|_| {})?;
        Ok(applied.backup_id.unwrap_or_default())
    }
}

/// Where `lockpick fix` keeps its backups, relative to the project root.
pub const BACKUP_DIR: &str = ".lockpick/backups";

#[derive(Debug, Serialize, Deserialize)]
struct BackupFile {
    file: String,
    /// `None`: the fix created the file.
    before: Option<String>,
    after: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct Backup {
    id: String,
    files: Vec<BackupFile>,
    #[serde(default)]
    undone: bool,
}

pub(crate) fn save_backup(root: &Path, plan: &FixPlan) -> Result<String> {
    // Backups hold the original files, secrets included: keep them out of git.
    if safe_fs::read(root, ".lockpick/.gitignore")?.is_none() {
        safe_fs::write(
            root,
            ".lockpick/.gitignore",
            "*
",
        )?;
    }
    let stamp = utc_stamp();
    let mut n = 0;
    let id = loop {
        let id = if n == 0 {
            stamp.to_string()
        } else {
            format!("{stamp}-{n}")
        };
        if safe_fs::read(root, &format!("{BACKUP_DIR}/{id}.json"))?.is_none() {
            break id;
        }
        n += 1;
    };
    let b = Backup {
        id: id.clone(),
        files: plan
            .patches
            .iter()
            .map(|p| BackupFile {
                file: p.file.clone(),
                before: p.before.clone(),
                after: p.after.clone(),
            })
            .collect(),
        undone: false,
    };
    safe_fs::write(
        root,
        &format!("{BACKUP_DIR}/{id}.json"),
        &serde_json::to_string_pretty(&b)?,
    )?;
    Ok(id)
}

/// Undoes the most recent `lockpick fix` that is not undone yet, refusing if
/// a file it wrote was edited since. Returns the backup id and the files put
/// back, or `None` when there is nothing to undo.
pub fn undo(root: &Path) -> Result<Option<(String, Vec<String>)>> {
    safe_fs::check(root, &format!("{BACKUP_DIR}/x.json"))?;
    let dir = root.join(BACKUP_DIR);
    let mut ids: Vec<String> = match std::fs::read_dir(&dir) {
        Ok(rd) => rd
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                let id = name.strip_suffix(".json")?;
                id.bytes()
                    .all(|c| c.is_ascii_digit() || c == b'-')
                    .then(|| id.to_string())
            })
            .collect(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).context("reading .lockpick/backups"),
    };
    // Newest first: same-second backups get a "-N" suffix.
    ids.sort_by_key(|id| {
        let (a, b) = id.split_once('-').unwrap_or((id, "0"));
        (a.parse::<u64>().unwrap_or(0), b.parse::<u64>().unwrap_or(0))
    });
    for id in ids.into_iter().rev() {
        let rel = format!("{BACKUP_DIR}/{id}.json");
        let Some(text) = safe_fs::read(root, &rel)? else {
            continue;
        };
        let mut b: Backup =
            serde_json::from_str(&text).with_context(|| format!("reading {rel}"))?;
        if b.undone {
            continue;
        }
        let mut changed = Vec::new();
        for f in &b.files {
            if safe_fs::read(root, &f.file)?.as_deref() != Some(f.after.as_str()) {
                changed.push(f.file.clone());
            }
        }
        if !changed.is_empty() {
            bail!(
                "these files were edited after the fix, so undoing it could lose your work: {}",
                changed.join(", ")
            );
        }
        for f in &b.files {
            match &f.before {
                Some(text) => safe_fs::write(root, &f.file, text)?,
                None => safe_fs::remove(root, &f.file)?,
            }
        }
        b.undone = true;
        safe_fs::write(root, &rel, &serde_json::to_string_pretty(&b)?)?;
        return Ok(Some((id, b.files.into_iter().map(|f| f.file).collect())));
    }
    Ok(None)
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
    /// Per file, the lines (of its current text) each rule changed.
    touched: BTreeMap<String, BTreeMap<String, BTreeSet<usize>>>,
    /// Per file, rules that changed the same lines.
    conflicts: BTreeMap<String, BTreeSet<String>>,
    /// See [`FixPlan::secrets`].
    secrets: BTreeSet<String>,
}

impl<'a> Work<'a> {
    fn get(&self, rel: &str) -> Option<String> {
        self.files
            .get(rel)
            .map(|(_, cur, _)| cur.clone())
            .or_else(|| self.project.file(rel).map(|f| f.content.clone()))
    }

    fn set(&mut self, rel: &str, content: String, rule: &str) {
        let prev = self.get(rel).unwrap_or_default();
        self.track(rel, &prev, &content, rule);
        let original = self.project.file(rel).map(|f| f.content.clone());
        let entry = self
            .files
            .entry(rel.to_string())
            .or_insert_with(|| (original, String::new(), BTreeSet::new()));
        entry.1 = content;
        entry.2.insert(rule.to_string());
    }

    /// Records which lines `rule` changed going from `prev` to `next`, and a
    /// conflict when it rewrote lines another rule had changed.
    fn track(&mut self, rel: &str, prev: &str, next: &str, rule: &str) {
        let diff = similar::TextDiff::from_lines(prev, next);
        let ops = diff.ops();
        let marks = self.touched.entry(rel.to_string()).or_default();
        let mut clashed = Vec::new();
        for (other, lines) in marks.iter_mut() {
            let mut kept = BTreeSet::new();
            for &l in lines.iter() {
                let moved = ops.iter().find_map(|op| match *op {
                    similar::DiffOp::Equal {
                        old_index,
                        new_index,
                        len,
                    } if (old_index..old_index + len).contains(&l) => {
                        Some(new_index + l - old_index)
                    }
                    _ => None,
                });
                match moved {
                    Some(n) => {
                        kept.insert(n);
                    }
                    None if other != rule => clashed.push(other.clone()),
                    None => {}
                }
            }
            *lines = kept;
        }
        let mine = marks.entry(rule.to_string()).or_default();
        for op in ops {
            if matches!(
                op.tag(),
                similar::DiffTag::Insert | similar::DiffTag::Replace
            ) {
                mine.extend(op.new_range());
            }
        }
        if !clashed.is_empty() {
            let c = self.conflicts.entry(rel.to_string()).or_default();
            c.extend(clashed);
            c.insert(rule.to_string());
        }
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
    let sel = Selection {
        rules: only_rules.to_vec(),
        fingerprints: Vec::new(),
    };
    plan_selection(root, report, &sel)
}

/// Builds one plan for a batch: several rules, hand-picked findings, or both.
pub fn plan_selection(root: &Path, report: &Report, sel: &Selection) -> Result<FixPlan> {
    let project = Project::load(root, &LoadOptions::default())?;
    let mut work = Work {
        project: &project,
        files: BTreeMap::new(),
        touched: BTreeMap::new(),
        conflicts: BTreeMap::new(),
        secrets: BTreeSet::new(),
    };
    let mut notes = Vec::new();
    let mut targeted = Vec::new();
    let rules = builtin_rules();

    let mut by_fixer: BTreeMap<&str, Vec<&Finding>> = BTreeMap::new();
    for f in report.findings.iter().filter(|f| sel.wants(f)) {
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

    let conflicts = work
        .conflicts
        .iter()
        .map(|(file, rules)| Conflict {
            file: file.clone(),
            rules: rules.iter().cloned().collect(),
        })
        .collect();
    let patches = work
        .files
        .into_iter()
        .filter(|(_, (before, after, _))| before.as_deref() != Some(after.as_str()))
        .map(|(file, (before, after, rules))| Patch {
            after: match &before {
                Some(b) => keep_conventions(b, after),
                None => after,
            },
            file,
            before,
            rules,
        })
        .collect();
    // Short values (`true`, a port) are not secrets, and would hide
    // unrelated text.
    let mut secrets: Vec<String> = work
        .secrets
        .into_iter()
        .filter(|s| s.chars().count() >= 8)
        .collect();
    secrets.sort_by_key(|s| std::cmp::Reverse(s.len()));
    Ok(FixPlan {
        patches,
        notes,
        targeted,
        conflicts,
        secrets,
    })
}

/// Gives a patched file the BOM and line endings of the original, so a fix
/// never leaves a CRLF file with LF lines mixed in.
fn keep_conventions(before: &str, after: String) -> String {
    const BOM: char = '\u{feff}';
    let mut out = after;
    if before.starts_with(BOM) && !out.starts_with(BOM) {
        // An insert at offset 0 lands before the BOM: move the BOM back up.
        if let Some(i) = out.find(BOM) {
            out.remove(i);
        }
        out.insert(0, BOM);
    }
    let crlf = before.matches("\r\n").count();
    let lf = before.matches('\n').count();
    if crlf > 0 && crlf * 2 >= lf {
        out = out.replace("\r\n", "\n").replace('\n', "\r\n");
    }
    out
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
            work.secrets.insert(text[s..e].to_string());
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
            // The value moves with the renamed variable: both lines of the
            // diff hold it.
            if matches!(file.kind, FileKind::Env | FileKind::EnvExample) {
                let value = Regex::new(&format!(
                    r#"(?m)^\s*(?:export\s+)?{}\s*=\s*["\x27]?([^"\x27\s#]+)"#,
                    regex::escape(&var)
                ))
                .unwrap();
                for c in value.captures_iter(&text) {
                    work.secrets.insert(c[1].to_string());
                }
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

pub(crate) fn civil_from_days(z: i64) -> (i64, u32, u32) {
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

/// A name that can go into generated SQL: no control characters (a newline
/// would end a `--` comment), no quotes, at most Postgres' 63 bytes.
fn sql_name_ok(name: &str) -> bool {
    !name.is_empty() && name.len() <= 63 && !name.chars().any(|c| c.is_control() || c == '"')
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
        // The start of today (UTC), after the newest migration: the same plan,
        // and so the same token, from the preview to the apply a moment later
        // (a stamp to the second made every reviewed plan stale).
        let stamp = (utc_stamp() / 1_000_000 * 1_000_000).max(latest + 1);
        let rel = format!("{prefix}{stamp}_lockpick_enable_rls.sql");
        let mut sql = String::from(
            "-- Generated by `lockpick fix` (LP-SUPA-001). Review it, then apply it\n\
             -- with `supabase db push` (or paste it into the Supabase SQL editor).\n\
             --\n\
             -- Row Level Security makes Postgres check a policy for every row, so the\n\
             -- public anon key can no longer read or change data it does not own.\n\
             -- Your server code using the service_role key is not affected.\n",
        );
        let mut wrote = false;
        for f in fs {
            let (Some(schema), Some(table)) = (f.meta.get("schema"), f.meta.get("table")) else {
                continue;
            };
            let owner = f.meta.get("owner_column");
            if ![schema, table]
                .into_iter()
                .chain(owner)
                .all(|n| sql_name_ok(n))
            {
                notes.push(Note {
                    rule_id: f.rule_id.clone(),
                    text: L::new(
                        format!("{}:{}: the table name has characters that are not safe to put in SQL, so no migration was written for it. Enable RLS on it by hand.", f.file, f.line),
                        format!("{}:{}: o nome da tabela tem caracteres que não são seguros em SQL, então nenhuma migration foi gerada para ela. Ligue o RLS nela à mão.", f.file, f.line),
                    ),
                });
                continue;
            }
            wrote = true;
            let full = format!("{}.{}", ident(schema), ident(table));
            sql.push_str(&format!(
                "\nalter table {full} enable row level security;\n"
            ));
            match owner {
                Some(owner) => {
                    // Only quoted identifiers, never raw names, in the SQL and its comments.
                    let col = ident(owner);
                    let me = "(select auth.uid())";
                    let policy = |cmd: &str| {
                        format!(
                            "\"{}\"",
                            format!("{table}_owner_{cmd}").replace('"', "\"\"")
                        )
                    };
                    sql.push_str(&format!("\n-- Signed-in users can only see and change their own rows ({col} = their user id).\n"));
                    sql.push_str(&format!("create policy {} on {full}\n  for select to authenticated using ({me} = {col});\n", policy("select")));
                    sql.push_str(&format!("create policy {} on {full}\n  for insert to authenticated with check ({me} = {col});\n", policy("insert")));
                    sql.push_str(&format!("create policy {} on {full}\n  for update to authenticated using ({me} = {col}) with check ({me} = {col});\n", policy("update")));
                    sql.push_str(&format!("create policy {} on {full}\n  for delete to authenticated using ({me} = {col});\n", policy("delete")));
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
        if !wrote {
            continue;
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

    /// S2: the diff a screen gets never holds the secrets the plan moves.
    #[test]
    fn masked_diffs_hide_the_secrets_the_plan_moves() {
        let key = "sk_live_abcdefghijklmnop1234";
        let p = Patch {
            file: "src/pay.ts".into(),
            before: Some(format!("const k = \"{key}\";\nconst x = 1;\n")),
            after: "const k = process.env.STRIPE_SECRET_KEY!;\nconst x = 1;\n".into(),
            rules: BTreeSet::new(),
        };
        let d = p.diff_masked(&[key.to_string()]);
        assert!(!d.contains(key), "{d}");
        assert!(
            d.contains("-const k = \"\u{E000}secret:0:28\u{E001}\";"),
            "{d}"
        );
        assert!(
            d.contains("+const k = process.env.STRIPE_SECRET_KEY!;"),
            "{d}"
        );
        assert_eq!(p.diff().lines().count(), d.lines().count());
        // Not in the list, but a sensitive `NAME=value` on a diff line: masked
        // for good.
        let env = Patch {
            file: ".env".into(),
            before: Some("STRIPE_SECRET_KEY=whsecretvalue123456\nDEBUG=true\n".into()),
            after: "DEBUG=true\n".into(),
            rules: BTreeSet::new(),
        };
        let d = env.diff_masked(&[]);
        assert!(!d.contains("whsecretvalue123456"), "{d}");
        assert!(d.contains(" DEBUG=true"), "{d}");
        // A file cannot carry a marker of its own.
        let forged = Patch {
            file: "a.ts".into(),
            before: Some("x\n".into()),
            after: format!("x // \u{E000}secret:0:28\u{E001}\nconst k = \"{key}\";\n"),
            rules: BTreeSet::new(),
        };
        let d = forged.diff_masked(&[key.to_string()]);
        assert_eq!(d.matches('\u{E000}').count(), 1, "{d}");
        assert!(d.contains("// \u{FFFD}secret:0:28\u{FFFD}"), "{d}");
        assert!(!d.contains(key), "{d}");
    }

    #[test]
    fn dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_000), (2024, 10, 4));
        assert!(utc_stamp() > 20_240_000_000_000);
    }

    #[test]
    fn keeps_bom_and_crlf() {
        let k = |b: &str, a: &str| keep_conventions(b, a.to_string());
        assert_eq!(k("a\r\nb\r\n", "a\r\nx\nb\r\n"), "a\r\nx\r\nb\r\n");
        assert_eq!(k("a\nb\n", "a\nx\nb\n"), "a\nx\nb\n");
        assert_eq!(k("\u{feff}a\n", "h\n\u{feff}a\n"), "\u{feff}h\na\n");
        assert_eq!(
            k("\u{feff}a\r\n", "\u{feff}a\r\nB=\n"),
            "\u{feff}a\r\nB=\r\n"
        );
    }

    #[test]
    fn two_rules_on_the_same_lines_conflict() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("x.ts"), "a\nb\nc\n").unwrap();
        let project = Project::load(tmp.path(), &LoadOptions::default()).unwrap();
        let mut work = Work {
            project: &project,
            files: BTreeMap::new(),
            touched: BTreeMap::new(),
            conflicts: BTreeMap::new(),
            secrets: BTreeSet::new(),
        };
        work.set("x.ts", "a\nB\nc\n".into(), "LP-A-001");
        // Another line, and lines inserted above: no conflict.
        work.set("x.ts", "a\nB\nC\n".into(), "LP-B-001");
        work.set("x.ts", "top\na\nB\nC\n".into(), "LP-C-001");
        // The same rule again on its own line: still fine.
        work.set("x.ts", "top\na\nB2\nC\n".into(), "LP-A-001");
        assert!(work.conflicts.is_empty());
        // A third rule rewrites the line LP-A-001 changed.
        work.set("x.ts", "top\na\nBB\nC\n".into(), "LP-D-001");
        let c = &work.conflicts["x.ts"];
        assert_eq!(c.iter().collect::<Vec<_>>(), ["LP-A-001", "LP-D-001"]);
    }

    #[test]
    fn selection_takes_rules_and_findings() {
        let f = |rule: &str, fp: &str| Finding {
            rule_id: rule.into(),
            severity: crate::Severity::High,
            file: "a".into(),
            line: 1,
            column: 1,
            snippet: Vec::new(),
            message: None,
            evidence: None,
            client_exposed: false,
            confidence: Default::default(),
            why: Vec::new(),
            fingerprint: fp.into(),
            meta: BTreeMap::new(),
        };
        let all = Selection::default();
        assert!(all.wants(&f("LP-X-001", "1")));
        let sel = Selection {
            rules: vec!["lp-x-001".into()],
            fingerprints: vec!["9".into()],
        };
        assert!(sel.wants(&f("LP-X-001", "1")));
        assert!(sel.wants(&f("LP-Y-001", "9")));
        assert!(!sel.wants(&f("LP-Y-001", "1")));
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
