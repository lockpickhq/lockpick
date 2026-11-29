// SPDX-License-Identifier: AGPL-3.0-only
//! Everything the app does, without Tauri: scan, preview a fix, write it with
//! a backup, re-check it, undo it. The commands in `lib.rs` are thin wrappers.

use crate::store::{self, Backup, BackupFile, Store, StoredScan};
use crate::view::{self, ReportView, ScanKind};
use anyhow::{bail, Result};
use lockpick_engine::{
    builtin_rules, fix, safe_fs, scan_with_progress, Progress, Report, ScanOptions, L,
};
use serde::Serialize;
use std::collections::HashSet;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// An error with a message in both languages, shown as is to the user.
#[derive(Debug)]
pub struct Localized(pub L);

impl fmt::Display for Localized {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0.en)
    }
}

impl std::error::Error for Localized {}

fn localized(en: impl Into<String>, pt: impl Into<String>) -> anyhow::Error {
    Localized(L::new(en, pt)).into()
}

/// Canonical folder path, without Windows' `\\?\` prefix.
pub fn folder(path: &str) -> Result<PathBuf> {
    let p = Path::new(path.trim());
    let Ok(c) = p.canonicalize() else {
        return Err(localized(
            format!("Folder not found: {path}"),
            format!("Pasta não encontrada: {path}"),
        ));
    };
    if !c.is_dir() {
        return Err(localized(
            "That is a file. Choose or drop the project folder.",
            "Isso é um arquivo. Escolha ou arraste a pasta do projeto.",
        ));
    }
    let s = c.display().to_string();
    Ok(match s.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC\\") => PathBuf::from(rest),
        _ => c,
    })
}

/// The folders the page may name: the ones the user picked in the system
/// dialog or dropped on the window in this session, and the ones already in
/// the history. Paths come from the page, so if it were ever compromised it
/// still could not scan or rewrite any other folder on the disk.
#[derive(Default)]
pub struct Access {
    granted: Mutex<HashSet<PathBuf>>,
}

impl Access {
    /// Records a folder the user chose (dialog or drop). Files are ignored.
    pub fn grant(&self, path: &Path) {
        if let Ok(root) = folder(&path.display().to_string()) {
            self.granted
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(root);
        }
    }

    /// The canonical folder, if the user chose it.
    pub fn check(&self, store: &Store, path: &str) -> Result<PathBuf> {
        let root = folder(path)?;
        let granted = self
            .granted
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains(&root);
        let known = || {
            store
                .projects()
                .iter()
                .any(|p| folder(&p.path).is_ok_and(|r| r == root))
        };
        if granted || known() {
            Ok(root)
        } else {
            Err(localized(
                "Choose this folder (or drop it on the window) first.",
                "Escolha esta pasta (ou arraste-a para a janela) primeiro.",
            ))
        }
    }
}

#[derive(Serialize)]
pub struct FolderInfo {
    pub path: String,
    pub name: String,
    pub project_id: String,
}

pub fn folder_info(path: &str) -> Result<FolderInfo> {
    let root = folder(path)?;
    Ok(FolderInfo {
        path: root.display().to_string(),
        name: store::project_name(&root),
        project_id: store::project_id(&root),
    })
}

fn engine_scan(root: &Path, progress: &(dyn Fn(Progress) + Sync)) -> Result<Report> {
    let mut r = scan_with_progress(builtin_rules(), root, &ScanOptions::new(), progress)?;
    r.root = root.display().to_string();
    Ok(r)
}

pub fn to_view(s: &StoredScan, root: &Path) -> ReportView {
    view::report(
        builtin_rules(),
        &s.report,
        view::Meta {
            scan_id: &s.id,
            project_id: &s.project_id,
            project_name: &store::project_name(root),
            scanned_at: s.scanned_at,
            kind: s.kind,
        },
    )
}

struct Record<'a> {
    kind: ScanKind,
    rule_id: Option<&'a str>,
    verified: Vec<String>,
    backup_id: Option<String>,
}

fn record(store: &Store, root: &Path, report: Report, r: Record) -> Result<StoredScan> {
    let s = StoredScan {
        id: store::new_id(),
        project_id: store::project_id(root),
        scanned_at: store::now_ms(),
        kind: r.kind,
        rule_id: r.rule_id.map(str::to_string),
        verified: r.verified,
        backup_id: r.backup_id,
        report,
    };
    store.save_scan(root, &s)?;
    Ok(s)
}

/// Scans a folder and saves the result in its history.
pub fn scan(store: &Store, path: &str, progress: &(dyn Fn(Progress) + Sync)) -> Result<ReportView> {
    let root = folder(path)?;
    let report = engine_scan(&root, progress)?;
    let s = record(
        store,
        &root,
        report,
        Record {
            kind: ScanKind::Scan,
            rule_id: None,
            verified: vec![],
            backup_id: None,
        },
    )?;
    Ok(to_view(&s, &root))
}

#[derive(Serialize)]
pub struct PatchView {
    pub file: String,
    pub created: bool,
    pub diff: String,
    pub added: usize,
    pub removed: usize,
}

#[derive(Serialize)]
pub struct RuleCheck {
    pub rule_id: String,
    pub before: usize,
    pub after: usize,
}

#[derive(Serialize)]
pub struct FixPreview {
    pub rule_id: String,
    /// Changes if the project changes; `apply` refuses a stale preview.
    pub token: String,
    pub patches: Vec<PatchView>,
    /// What only the user can do (rotate the key at the provider, ...).
    pub notes: Vec<L>,
    /// Re-scan with the patches applied in memory.
    pub checks: Vec<RuleCheck>,
    /// Findings the fix targets / of those, gone in the in-memory re-scan.
    pub targeted: usize,
    pub closes: usize,
}

fn token(plan: &fix::FixPlan) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for p in &plan.patches {
        parts.push(&p.file);
        parts.push(p.before.as_deref().unwrap_or("\u{0}new"));
        parts.push(&p.after);
    }
    store::hash(&parts)
}

fn known_rule(rule_id: &str) -> Result<String> {
    match builtin_rules().get(rule_id) {
        Some(r) if r.rule.autofix.is_some() => Ok(r.rule.id.clone()),
        Some(_) => Err(localized(
            format!("{rule_id} has no automatic fix yet: follow the steps under \"How to fix\"."),
            format!(
                "{rule_id} ainda não tem correção automática: siga os passos em \"Como corrigir\"."
            ),
        )),
        None => bail!("unknown rule {rule_id}"),
    }
}

fn plan_for(root: &Path, rule_id: &str) -> Result<(Report, fix::FixPlan)> {
    let before = engine_scan(root, &|_| {})?;
    let plan = fix::plan(root, &before, &[rule_id.to_string()])?;
    // Inside the project, no symlink or junction on the way (engine check).
    plan.check(root)?;
    Ok((before, plan))
}

fn fingerprints(r: &Report) -> HashSet<&str> {
    r.findings.iter().map(|f| f.fingerprint.as_str()).collect()
}

fn checks(rule_id: &str, before: &Report, after: &Report) -> Vec<RuleCheck> {
    vec![RuleCheck {
        rule_id: rule_id.to_string(),
        before: before
            .findings
            .iter()
            .filter(|f| f.rule_id == rule_id)
            .count(),
        after: after
            .findings
            .iter()
            .filter(|f| f.rule_id == rule_id)
            .count(),
    }]
}

pub fn preview(path: &str, rule_id: &str) -> Result<FixPreview> {
    let root = folder(path)?;
    let rule_id = known_rule(rule_id)?;
    let (before, plan) = plan_for(&root, &rule_id)?;
    let v = fix::verify(&root, &before, &plan, &ScanOptions::new())?;
    let still = fingerprints(&v.after);
    let patches = plan
        .patches
        .iter()
        .map(|p| {
            let diff = p.diff();
            let count = |c: char| {
                diff.lines()
                    .filter(|l| l.starts_with(c) && !l.starts_with(&format!("{c}{c}{c}")))
                    .count()
            };
            PatchView {
                file: p.file.clone(),
                created: p.before.is_none(),
                added: count('+'),
                removed: count('-'),
                diff,
            }
        })
        .collect();
    Ok(FixPreview {
        token: token(&plan),
        checks: checks(&rule_id, &before, &v.after),
        targeted: plan.targeted.len(),
        closes: plan
            .targeted
            .iter()
            .filter(|f| !still.contains(f.as_str()))
            .count(),
        notes: plan.notes.iter().map(|n| n.text.clone()).collect(),
        patches,
        rule_id,
    })
}

#[derive(Serialize)]
pub struct FixResult {
    pub report: ReportView,
    pub rule_id: String,
    pub backup_id: String,
    /// Targeted findings the re-scan from disk no longer sees.
    pub verified: Vec<String>,
    /// Targeted findings still there after the fix.
    pub still_open: Vec<String>,
    pub checks: Vec<RuleCheck>,
    pub files: Vec<String>,
}

pub fn apply(store: &Store, path: &str, rule_id: &str, expected: &str) -> Result<FixResult> {
    let root = folder(path)?;
    let rule_id = known_rule(rule_id)?;
    let (before, plan) = plan_for(&root, &rule_id)?;
    if plan.is_empty() {
        return Err(localized(
            "Nothing left to change for this rule. Scan again to refresh the report.",
            "Não há mais nada a mudar para esta regra. Varra de novo para atualizar o laudo.",
        ));
    }
    if token(&plan) != expected {
        return Err(localized(
            "The project changed since you reviewed this fix. Review the new changes before applying.",
            "O projeto mudou desde que você revisou esta correção. Revise as novas mudanças antes de aplicar.",
        ));
    }

    // Back up exactly what is on disk now, before writing anything.
    let mut files = Vec::new();
    for p in &plan.patches {
        // Never through a link: the backup must not copy a file from elsewhere.
        let before = safe_fs::read(&root, &p.file)?;
        files.push(BackupFile {
            file: p.file.clone(),
            before,
            after_hash: store::hash(&[&p.after]),
        });
    }
    let backup = Backup {
        id: store::new_id(),
        project_id: store::project_id(&root),
        root: root.display().to_string(),
        rule_id: rule_id.clone(),
        created_at: store::now_ms(),
        files,
        undone: false,
    };
    store.save_backup(&backup)?;
    plan.apply(&root)?;

    // Re-check from disk, not from memory: this is what "verified" means.
    let after = engine_scan(&root, &|_| {})?;
    let still = fingerprints(&after);
    let (verified, still_open): (Vec<String>, Vec<String>) = plan
        .targeted
        .iter()
        .cloned()
        .partition(|f| !still.contains(f.as_str()));
    let checks = checks(&rule_id, &before, &after);
    let s = record(
        store,
        &root,
        after,
        Record {
            kind: ScanKind::Fix,
            rule_id: Some(&rule_id),
            verified: verified.clone(),
            backup_id: Some(backup.id.clone()),
        },
    )?;
    Ok(FixResult {
        report: to_view(&s, &root),
        rule_id,
        backup_id: backup.id,
        verified,
        still_open,
        checks,
        files: plan.patches.iter().map(|p| p.file.clone()).collect(),
    })
}

/// Puts back the files a fix changed, then re-checks the project.
pub fn undo(store: &Store, backup_id: &str) -> Result<ReportView> {
    let mut b = store.load_backup(backup_id)?;
    if b.undone {
        return Err(localized(
            "This fix was already undone.",
            "Esta correção já foi desfeita.",
        ));
    }
    let root = folder(&b.root)?;
    let mut changed = Vec::new();
    for f in &b.files {
        let now = safe_fs::read(&root, &f.file)?;
        if now.as_deref().map(|t| store::hash(&[t])) != Some(f.after_hash.clone()) {
            changed.push(f.file.clone());
        }
    }
    if !changed.is_empty() {
        return Err(localized(
            format!(
                "These files were edited after the fix, so undoing could lose your work: {}",
                changed.join(", ")
            ),
            format!(
                "Estes arquivos foram editados depois da correção; desfazer poderia apagar seu trabalho: {}",
                changed.join(", ")
            ),
        ));
    }
    for f in &b.files {
        match &f.before {
            Some(text) => safe_fs::write(&root, &f.file, text)?,
            None => safe_fs::remove(&root, &f.file)?,
        }
    }
    b.undone = true;
    store.save_backup(&b)?;
    let report = engine_scan(&root, &|_| {})?;
    let s = record(
        store,
        &root,
        report,
        Record {
            kind: ScanKind::Undo,
            rule_id: Some(&b.rule_id),
            verified: vec![],
            backup_id: None,
        },
    )?;
    Ok(to_view(&s, &root))
}

/// A saved scan, with the facts of its fix if it was one.
#[derive(Serialize)]
pub struct Loaded {
    pub report: ReportView,
    pub verified: Vec<String>,
    pub backup_id: Option<String>,
    pub undone: bool,
    pub rule_id: Option<String>,
}

pub fn load(store: &Store, project_id: &str, scan_id: &str) -> Result<Loaded> {
    let s = store.load_scan(project_id, scan_id)?;
    let root = PathBuf::from(&s.report.root);
    let undone = s
        .backup_id
        .as_deref()
        .and_then(|b| store.load_backup(b).ok())
        .is_some_and(|b| b.undone);
    Ok(Loaded {
        report: to_view(&s, &root),
        verified: s.verified.clone(),
        backup_id: s.backup_id.clone(),
        undone,
        rule_id: s.rule_id.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn copy_dir(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for e in std::fs::read_dir(from).unwrap().flatten() {
            let p = e.path();
            let t = to.join(e.file_name());
            if p.is_dir() {
                copy_dir(&p, &t);
            } else {
                std::fs::copy(&p, &t).unwrap();
            }
        }
    }

    fn example() -> (tempfile::TempDir, String) {
        let tmp = tempfile::tempdir().unwrap();
        let src = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../examples/next-supabase-vulnerable");
        let dst = tmp.path().join("shop");
        copy_dir(&src, &dst);
        (tmp, dst.display().to_string())
    }

    #[test]
    fn scan_fix_verify_undo() {
        let (tmp, path) = example();
        let store = Store::new(tmp.path().join("data"));

        let stages = std::sync::Mutex::new(Vec::new());
        let r = scan(&store, &path, &|p| stages.lock().unwrap().push(p)).unwrap();
        assert!(r.findings.iter().any(|f| f.rule_id == "LP-STRIPE-001"));
        let stages = stages.into_inner().unwrap();
        assert_eq!(stages.first(), Some(&Progress::Reading));
        assert_eq!(stages.last(), Some(&Progress::Finishing));
        let finding = r
            .findings
            .iter()
            .find(|f| f.rule_id == "LP-STRIPE-001")
            .unwrap();
        assert!(!finding.attack.pt.is_empty() && !finding.attack.en.is_empty());

        let p = preview(&path, "LP-STRIPE-001").unwrap();
        assert!(!p.patches.is_empty());
        assert!(p.closes > 0);
        assert!(apply(&store, &path, "LP-STRIPE-001", "stale").is_err());

        let route = Path::new(&path).join("app/api/webhooks/stripe/route.ts");
        let original = std::fs::read_to_string(&route).unwrap();
        let done = apply(&store, &path, "LP-STRIPE-001", &p.token).unwrap();
        assert!(!done.verified.is_empty());
        assert!(done.still_open.is_empty());
        assert_eq!(done.checks[0].after, 0);
        assert_ne!(std::fs::read_to_string(&route).unwrap(), original);

        let back = undo(&store, &done.backup_id).unwrap();
        assert_eq!(std::fs::read_to_string(&route).unwrap(), original);
        assert!(back.findings.iter().any(|f| f.rule_id == "LP-STRIPE-001"));
        assert!(undo(&store, &done.backup_id).is_err());

        let last = store.load_scan(&r.project_id, &back.scan_id);
        assert!(last.is_ok(), "{:#}", last.err().unwrap());
        let hist = store.history(&r.project_id).unwrap();
        assert_eq!(hist.len(), 3);
        let loaded = load(&store, &r.project_id, &done.report.scan_id).unwrap();
        assert_eq!(loaded.verified, done.verified);
        assert!(loaded.undone);
    }

    #[test]
    fn undo_refuses_over_later_edits() {
        let (tmp, path) = example();
        let store = Store::new(tmp.path().join("data"));
        let p = preview(&path, "LP-STRIPE-001").unwrap();
        let done = apply(&store, &path, "LP-STRIPE-001", &p.token).unwrap();
        let route = Path::new(&path).join("app/api/webhooks/stripe/route.ts");
        std::fs::write(&route, "// edited by hand\n").unwrap();
        let err = undo(&store, &done.backup_id).unwrap_err();
        assert!(err.downcast_ref::<Localized>().is_some());
    }

    /// The page can only name folders the user chose or already scanned.
    #[test]
    fn ipc_paths_are_limited_to_chosen_folders() {
        let (tmp, path) = example();
        let store = Store::new(tmp.path().join("data"));
        let access = Access::default();
        let other = tmp.path().join("other");
        std::fs::create_dir_all(&other).unwrap();
        assert!(access.check(&store, &path).is_err());
        assert!(access.check(&store, &other.display().to_string()).is_err());
        access.grant(Path::new(&path));
        assert!(access.check(&store, &path).is_ok());
        assert!(access.check(&store, &format!("{path}/app")).is_err());
        assert!(access.check(&store, &other.display().to_string()).is_err());
        // Scanned before: in the history, so allowed in a new session too.
        scan(&store, &path, &|_| {}).unwrap();
        assert!(Access::default().check(&store, &path).is_ok());
    }

    /// A2: a symlink planted where the fix writes is refused, and the
    /// backup does not copy the link's target.
    #[test]
    fn fix_refuses_planted_symlinks() {
        let (tmp, path) = example();
        let store = Store::new(tmp.path().join("data"));
        let victim = tmp.path().join("victim");
        std::fs::write(&victim, "keep").unwrap();
        let env = Path::new(&path).join(".env.example");
        let _ = std::fs::remove_file(&env);
        #[cfg(unix)]
        let linked = std::os::unix::fs::symlink(&victim, &env).is_ok();
        #[cfg(windows)]
        let linked = std::os::windows::fs::symlink_file(&victim, &env).is_ok();
        if !linked {
            return;
        }
        let err = preview(&path, "LP-STRIPE-001").err().unwrap();
        assert!(format!("{err:#}").contains("symlink"), "{err:#}");
        assert!(apply(&store, &path, "LP-STRIPE-001", "any").is_err());
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "keep");
    }

    #[test]
    fn rejects_rules_without_fixer_and_files() {
        let (_tmp, path) = example();
        assert!(preview(&path, "LP-SUPA-002").is_err());
        assert!(folder(&format!("{path}/package.json")).is_err());
    }

    /// Records real engine output for the browser preview used to capture
    /// screenshots: `cargo test write_demo_fixture -- --ignored`.
    #[test]
    #[ignore]
    fn write_demo_fixture() {
        let (tmp, path) = example();
        let store = Store::new(tmp.path().join("data"));
        let events = std::sync::Mutex::new(Vec::new());
        let first = scan(&store, &path, &|p| events.lock().unwrap().push(p)).unwrap();
        let preview_stripe = preview(&path, "LP-STRIPE-001").unwrap();
        let preview_rls = preview(&path, "LP-SUPA-001").unwrap();
        let fixed = apply(&store, &path, "LP-STRIPE-001", &preview_stripe.token).unwrap();
        let history = store.history(&first.project_id).unwrap();
        let projects = store.projects();
        let v = serde_json::json!({
            "root": path,
            "progress": events.into_inner().unwrap(),
            "report": first,
            "previews": { "LP-STRIPE-001": preview_stripe, "LP-SUPA-001": preview_rls },
            "fix": fixed,
            "history": history,
            "projects": projects,
            "info": {
                "rules": builtin_rules().rules.len(),
                "advisories": lockpick_engine::bundled_advisories(),
            },
        });
        let text = serde_json::to_string_pretty(&v)
            .unwrap()
            .replace(&path.replace('\\', "\\\\"), "~/projects/shop")
            .replace(&path, "~/projects/shop");
        let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/demo/fixture.json");
        std::fs::write(out, text + "\n").unwrap();
    }
}
