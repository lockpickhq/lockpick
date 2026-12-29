// SPDX-License-Identifier: AGPL-3.0-only
//! Everything the app does, without Tauri: scan, preview a fix, write it in
//! one transaction with an undo backup, re-check it, undo it. The commands in
//! `lib.rs` are thin wrappers.

use crate::advisories;
use crate::error::{cancelled, localized, Code};
use crate::store::{self, Backup, BackupFile, Store, StoredScan};
use crate::view::{self, ReportView, ScanKind};
use anyhow::{bail, Result};
use lockpick_engine::fix::{self, ApplyOptions, FixProgress, Patch, Pending, Recovered};
use lockpick_engine::{
    builtin_rules, output, safe_fs, scan_with_progress, Lang, Progress, Report, L,
};
use serde::Serialize;
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Canonical folder path, without Windows' `\\?\` prefix.
pub fn folder(path: &str) -> Result<PathBuf> {
    let p = Path::new(path.trim());
    // A NUL byte or an empty path never names a folder the user chose.
    if path.trim().is_empty() || path.contains('\0') {
        return Err(localized(
            Code::NotFound,
            "Folder not found.",
            "Pasta não encontrada.",
        ));
    }
    let Ok(c) = p.canonicalize() else {
        return Err(localized(
            Code::NotFound,
            format!("Folder not found: {path}"),
            format!("Pasta não encontrada: {path}"),
        ));
    };
    if !c.is_dir() {
        return Err(localized(
            Code::NotAFolder,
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

/// The folders the page may name (D27): the ones the user picked in the
/// system dialog, dropped on the window or on the app icon in this session,
/// the copy of the example made for them, and the ones already in the
/// history that still exist. Paths come from the page, so if it were ever
/// compromised it still could not scan or rewrite any other folder.
#[derive(Default)]
pub struct Access {
    granted: Mutex<HashSet<PathBuf>>,
    examples: Mutex<HashSet<PathBuf>>,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// A whole disk, the home folder or a folder above it (`C:\Users`,
/// `/home`), the system folder, or the top of Documents, Desktop, Downloads
/// or OneDrive is never a project: granting one would open every project
/// under it at once (PR13-7).
pub fn too_broad(root: &Path) -> bool {
    if root.parent().is_none() {
        return true;
    }
    let canon = |p: PathBuf| folder(&p.display().to_string()).ok();
    let homes: Vec<PathBuf> = [
        std::env::home_dir(),
        std::env::var_os("USERPROFILE").map(PathBuf::from),
    ]
    .into_iter()
    .flatten()
    .filter_map(canon)
    .collect();
    // The home folder and every folder above it.
    if homes.iter().any(|h| h.starts_with(root)) {
        return true;
    }
    let mut broad: Vec<PathBuf> = [
        "SystemRoot",
        "OneDrive",
        "OneDriveConsumer",
        "OneDriveCommercial",
    ]
    .iter()
    .filter_map(std::env::var_os)
    .map(PathBuf::from)
    .collect();
    for h in &homes {
        for sub in ["Documents", "Desktop", "Downloads", "OneDrive"] {
            broad.push(h.join(sub));
        }
    }
    broad.into_iter().filter_map(canon).any(|b| b == root)
}

fn too_broad_error() -> anyhow::Error {
    localized(
        Code::NotAuthorized,
        "Choose the project folder itself, not a whole disk, your home folder or the system folder.",
        "Escolha a pasta do projeto, não um disco inteiro, a sua pasta pessoal ou a pasta do sistema.",
    )
}

impl Access {
    /// Records a folder the user chose. Files and folders that are
    /// [`too_broad`] are ignored. Returns the canonical folder when granted.
    pub fn grant(&self, path: &Path) -> Option<PathBuf> {
        let root = folder(&path.display().to_string()).ok()?;
        if too_broad(&root) {
            return None;
        }
        lock(&self.granted).insert(root.clone());
        Some(root)
    }

    /// Grants `root`, the canonical folder the user was asked about (S5),
    /// only if it still resolves to itself: a link changed after the
    /// question grants nothing.
    pub fn grant_exact(&self, root: &Path) -> Option<PathBuf> {
        let now = folder(&root.display().to_string()).ok()?;
        if now != root || too_broad(&now) {
            return None;
        }
        lock(&self.granted).insert(now.clone());
        Some(now)
    }

    /// A repository downloaded from GitHub (DK5): its folder, made by the app.
    pub fn grant_remote(&self, root: PathBuf) {
        lock(&self.granted).insert(root);
    }

    fn grant_example(&self, root: PathBuf) {
        lock(&self.examples).insert(root.clone());
        lock(&self.granted).insert(root);
    }

    pub fn is_example(&self, root: &Path) -> bool {
        lock(&self.examples).contains(root)
    }

    /// The canonical folder, if the user chose it. Not a folder inside it:
    /// a project is always its whole root.
    pub fn check(&self, store: &Store, path: &str) -> Result<PathBuf> {
        let root = folder(path)?;
        if too_broad(&root) {
            return Err(too_broad_error());
        }
        let granted = lock(&self.granted).contains(&root);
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
                Code::NotAuthorized,
                "Choose this folder (or drop it on the window) first.",
                "Escolha esta pasta (ou arraste-a para a janela) primeiro.",
            ))
        }
    }
}

#[derive(Clone, Serialize)]
pub struct FolderInfo {
    pub path: String,
    pub name: String,
    pub project_id: String,
    /// Fixes a crash left half written; `tx_recover` puts them back once
    /// the user confirms the list (S1).
    pub pending_tx: Vec<String>,
    /// A fix journal of Lockpick 0.3 or earlier inside the project: never
    /// read (it can be forged), the page tells the user (S1).
    pub legacy_tx: bool,
    /// The copy of the bundled example made by `open_example`.
    pub example: bool,
    /// A repository downloaded from GitHub (DK5): which one, and the commit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remote: Option<crate::remote::RemoteInfo>,
}

/// A project's name on screen: a downloaded repository's `owner/name`
/// (DK5), else its folder's name.
pub fn display_name(root: &Path) -> String {
    crate::remote::of(root)
        .map(|r| r.full_name)
        .unwrap_or_else(|| store::project_name(root))
}

pub fn folder_info(store: &Store, root: &Path, example: bool) -> Result<FolderInfo> {
    let root = folder(&root.display().to_string())?;
    Ok(FolderInfo {
        path: root.display().to_string(),
        name: display_name(&root),
        project_id: store::project_id(&root),
        // A project we cannot list is no reason to refuse opening it.
        pending_tx: fix::pending(&root, &store.journals())
            .unwrap_or_default()
            .into_iter()
            .map(|p| p.tx_id)
            .collect(),
        legacy_tx: !fix::legacy_in_project(&root).is_empty(),
        example,
        remote: crate::remote::of(&root),
    })
}

/// The example app, built into the binary by `build.rs`.
mod example {
    include!(concat!(env!("OUT_DIR"), "/example.rs"));
}

/// Copies the bundled example to a new temporary folder and grants only
/// that folder (D1). It never reads or writes a folder of the user's.
pub fn open_example(store: &Store, access: &Access) -> Result<FolderInfo> {
    let base = std::env::temp_dir();
    let mut n = 0u32;
    let dir = loop {
        let dir = base.join(format!("lockpick-example-{}-{n}", store::new_id()));
        match std::fs::create_dir(&dir) {
            Ok(()) => break dir,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && n < 100 => n += 1,
            Err(e) => return Err(e.into()),
        }
    };
    let dir = folder(&dir.display().to_string())?;
    for (rel, bytes) in example::FILES {
        safe_fs::check_rel(rel)?;
        let target = dir.join(rel);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&target, bytes)?;
    }
    access.grant_example(dir.clone());
    folder_info(store, &dir, true)
}

fn engine_scan(root: &Path, progress: &(dyn Fn(Progress) + Sync)) -> Result<Report> {
    let mut r = scan_with_progress(builtin_rules(), root, &advisories::scan_options(), progress)?;
    r.root = root.display().to_string();
    Ok(r)
}

pub fn to_view(s: &StoredScan, root: &Path) -> ReportView {
    let mut out = view::report(
        builtin_rules(),
        &s.report,
        view::Meta {
            scan_id: &s.id,
            project_id: &s.project_id,
            project_name: &display_name(root),
            scanned_at: s.scanned_at,
            kind: s.kind,
        },
    );
    // A plan that cannot be made (folder gone) leaves the rules' word.
    if let Ok(plan) = fix::plan(root, &s.report, &[]) {
        view::only_planned(&mut out, builtin_rules(), &s.report, &plan.targeted);
    }
    out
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
        remote: crate::remote::of(root).map(|r| r.full_name),
        report,
    };
    store.save_scan(root, &s)?;
    Ok(s)
}

/// Scans a folder and saves the result in its history, unless the scan was
/// cancelled meanwhile: then nothing is saved.
/// `root` is the canonical folder [`Access::check`] returned: never resolved
/// again from the page's string.
pub fn scan(
    store: &Store,
    root: &Path,
    progress: &(dyn Fn(Progress) + Sync),
    is_cancelled: &dyn Fn() -> bool,
) -> Result<ReportView> {
    let report = engine_scan(root, progress)?;
    if is_cancelled() {
        return Err(cancelled());
    }
    let before = last_scan(store, root);
    let s = record(
        store,
        root,
        report,
        Record {
            kind: ScanKind::Scan,
            rule_id: None,
            verified: vec![],
            backup_id: None,
        },
    )?;
    let mut view = to_view(&s, root);
    if let Some(before) = before {
        view.retest = fix::prompt::retest(root, &before.report, &s.report);
    }
    Ok(view)
}

/// The project's latest saved scan, for the re-check of a new one (N1).
fn last_scan(store: &Store, root: &Path) -> Option<StoredScan> {
    let id = store::project_id(root);
    let entry = store.projects().into_iter().find(|p| p.id == id)?;
    store.load_scan(&id, &entry.last_scan_id).ok()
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
pub struct ConflictView {
    pub file: String,
    pub rules: Vec<String>,
}

#[derive(Serialize)]
pub struct FixPreview {
    pub rule_id: String,
    /// [`fix::FixPlan::token`]: changes if the project changes, and `apply`
    /// refuses a stale preview.
    pub token: String,
    pub patches: Vec<PatchView>,
    /// What only the user can do (rotate the key at the provider, ...).
    pub notes: Vec<L>,
    /// Re-scan with the patches applied in memory.
    pub checks: Vec<RuleCheck>,
    /// Findings the fix targets / of those, gone in the in-memory re-scan.
    pub targeted: usize,
    pub closes: usize,
    /// Two rules changing the same lines: `apply` refuses until resolved.
    pub conflicts: Vec<ConflictView>,
}

fn known_rule(rule_id: &str) -> Result<String> {
    // Rule ids look like `LP-SUPA-001`: refuse anything else before work.
    if rule_id.is_empty()
        || rule_id.len() > 32
        || !rule_id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-')
    {
        bail!("unknown rule");
    }
    match builtin_rules().get(rule_id) {
        Some(r) if r.rule.autofix.is_some() => Ok(r.rule.id.clone()),
        Some(_) => Err(localized(
            Code::NoAutofix,
            format!("{rule_id} has no automatic fix yet: follow the steps under \"How to fix\"."),
            format!(
                "{rule_id} ainda não tem correção automática: siga os passos em \"Como corrigir\"."
            ),
        )),
        None => bail!("unknown rule {rule_id}"),
    }
}

fn conflict_error(plan: &fix::FixPlan) -> Option<anyhow::Error> {
    let c = plan.conflicts.first()?;
    let rules = c.rules.join(", ");
    Some(localized(
        Code::Conflict,
        format!(
            "{}: the fixes of {rules} change the same lines. Fix one rule at a time.",
            c.file
        ),
        format!(
            "{}: as correções de {rules} mudam as mesmas linhas. Corrija uma regra por vez.",
            c.file
        ),
    ))
}

/// Files the plan would write that are not UTF-8 text: never rewritten.
fn not_utf8(root: &Path, plan: &fix::FixPlan) -> Result<Option<anyhow::Error>> {
    for p in &plan.patches {
        let bytes = safe_fs::read_bytes(root, &p.file)?;
        if bytes.is_some_and(|b| std::str::from_utf8(&b).is_err()) {
            return Ok(Some(localized(
                Code::NotUtf8,
                format!(
                    "{} is not UTF-8 text, so Lockpick will not rewrite it. Fix it by hand.",
                    p.file
                ),
                format!(
                    "{} não é texto UTF-8, então o Lockpick não o reescreve. Corrija à mão.",
                    p.file
                ),
            )));
        }
    }
    Ok(None)
}

fn plan_for(root: &Path, rule_id: &str) -> Result<(Report, fix::FixPlan)> {
    let before = engine_scan(root, &|_| {})?;
    let plan = fix::plan(root, &before, &[rule_id.to_string()])?;
    if let Some(e) = not_utf8(root, &plan)? {
        return Err(e);
    }
    if plan.conflicts.is_empty() {
        // Inside the project, no symlink or junction on the way, unchanged
        // since planned (engine check).
        plan.check(root)?;
    }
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

pub fn preview(root: &Path, rule_id: &str) -> Result<FixPreview> {
    let rule_id = known_rule(rule_id)?;
    let (before, plan) = plan_for(root, &rule_id)?;
    let v = fix::verify(root, &before, &plan, &advisories::scan_options())?;
    let still = fingerprints(&v.after);
    let patches = plan
        .patches
        .iter()
        .map(|p| patch_view(p, &plan.secrets))
        .collect();
    Ok(FixPreview {
        token: plan.token(),
        checks: checks(&rule_id, &before, &v.after),
        targeted: plan.targeted.len(),
        closes: plan
            .targeted
            .iter()
            .filter(|f| !still.contains(f.as_str()))
            .count(),
        notes: plan.notes.iter().map(|n| n.text.clone()).collect(),
        conflicts: plan
            .conflicts
            .iter()
            .map(|c| ConflictView {
                file: c.file.clone(),
                rules: c.rules.clone(),
            })
            .collect(),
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

fn stale() -> anyhow::Error {
    localized(
        Code::StalePlan,
        "The project changed since you reviewed this fix. Review the new changes before applying.",
        "O projeto mudou desde que você revisou esta correção. Revise as novas mudanças antes de aplicar.",
    )
}

fn pending_error(store: &Store, root: &Path) -> Result<()> {
    if fix::pending(root, &store.journals())?.is_empty() {
        return Ok(());
    }
    Err(localized(
        Code::PendingTx,
        "A fix was interrupted in this project. Put its files back first.",
        "Uma correção foi interrompida neste projeto. Restaure os arquivos dela primeiro.",
    ))
}

/// Writes the fix the user reviewed (the plan must still have `expected` as
/// its token) in one engine transaction, after saving a backup for undo.
pub fn apply(
    store: &Store,
    root: &Path,
    rule_id: &str,
    expected: &str,
    progress: &(dyn Fn(FixProgress) + Sync),
) -> Result<FixResult> {
    // A token is 32 lowercase hex characters (FixPlan::token).
    if expected.len() != 32
        || !expected
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    {
        return Err(stale());
    }
    let root = root.to_path_buf();
    let rule_id = known_rule(rule_id)?;
    pending_error(store, &root)?;
    let (before, plan) = plan_for(&root, &rule_id)?;
    if plan.is_empty() {
        return Err(localized(
            Code::StalePlan,
            "Nothing left to change for this rule. Scan again to refresh the report.",
            "Não há mais nada a mudar para esta regra. Varra de novo para atualizar o laudo.",
        ));
    }
    if plan.token() != expected {
        return Err(stale());
    }
    if let Some(e) = conflict_error(&plan) {
        return Err(e);
    }

    // The undo backup holds exactly what the plan was made from (checked
    // against the disk above), saved before anything is written.
    let backup = Backup {
        id: store::new_id(),
        project_id: store::project_id(&root),
        root: root.display().to_string(),
        rule_id: rule_id.clone(),
        created_at: store::now_ms(),
        files: plan
            .patches
            .iter()
            .map(|p| BackupFile {
                file: p.file.clone(),
                before: p.before.clone(),
                after_hash: store::hash(&[&p.after]),
            })
            .collect(),
        undone: false,
    };
    store.save_backup(&backup)?;
    let opts = ApplyOptions {
        expected_token: Some(expected.to_string()),
        backup: false,
        journals: Some(store.journals()),
        ..Default::default()
    };
    if let Err(e) = plan.apply_tx(&root, &opts, progress) {
        // Undo must never point at a fix that did not happen.
        let _ = store.remove_backup(&backup.id);
        return Err(e);
    }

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

/// One file of "Fix all" (DK3): its diff and the rules whose fixes it holds.
#[derive(Serialize)]
pub struct FixAllPatch {
    #[serde(flatten)]
    pub patch: PatchView,
    pub rules: Vec<String>,
}

#[derive(Serialize)]
pub struct NoteView {
    pub rule_id: String,
    pub text: L,
}

/// "Fix all" (DK3): every automatic fix of the project, or the rules the
/// user kept, planned together and checked by a re-scan in memory.
#[derive(Serialize)]
pub struct FixAllPreview {
    /// [`fix::FixPlan::token`] of exactly this selection; empty when there
    /// is nothing to write.
    pub token: String,
    /// The rules this plan holds.
    pub rules: Vec<String>,
    pub patches: Vec<FixAllPatch>,
    /// What only the user can do (rotate the key at the provider, ...).
    pub notes: Vec<NoteView>,
    pub before: view::ScorecardView,
    /// The score of the re-scan with the plan written: not an estimate.
    pub predicted: view::ScorecardView,
    /// Findings gone once it is written / left for the user, by hand.
    pub closes: usize,
    pub manual: usize,
    /// A fix that would leave its finding open or open a new one, or two
    /// rules on the same lines: `fix_all_apply` refuses while any is there.
    pub still_open: Vec<String>,
    pub introduced: Vec<String>,
    pub conflicts: Vec<ConflictView>,
    pub ready: bool,
}

/// A patch as the page sees it: the diff with every secret the plan moves
/// hidden (S2). The page asks for one with `fix_reveal`, by index.
fn patch_view(p: &Patch, secrets: &[String]) -> PatchView {
    let diff = p.diff_masked(secrets);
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
}

/// The rules the user kept, checked. `None` is every rule with a fix;
/// `Some` and empty is nothing (an empty engine selection would mean all).
fn selection(rules: Option<Vec<String>>) -> Result<Option<fix::Selection>> {
    let Some(rules) = rules else {
        return Ok(Some(fix::Selection::default()));
    };
    if rules.len() > 256 {
        bail!("too many rules");
    }
    let mut ids = rules
        .iter()
        .map(|r| known_rule(r))
        .collect::<Result<Vec<_>>>()?;
    ids.sort();
    ids.dedup();
    Ok((!ids.is_empty()).then_some(fix::Selection {
        rules: ids,
        fingerprints: vec![],
    }))
}

/// The plan of the rules kept, or `None` (with the scan) when none is.
fn plan_all_for(root: &Path, rules: Option<Vec<String>>) -> Result<(Report, Option<fix::FixAll>)> {
    let sel = selection(rules)?;
    let before = engine_scan(root, &|_| {})?;
    let Some(sel) = sel else {
        return Ok((before, None));
    };
    let all = fix::plan_all_selection(root, &before, &sel, &advisories::scan_options(), &|_| {})?;
    if let Some(e) = not_utf8(root, &all.plan)? {
        return Err(e);
    }
    if all.plan.conflicts.is_empty() {
        all.plan.check(root)?;
    }
    Ok((before, Some(all)))
}

pub fn preview_all(root: &Path, rules: Option<Vec<String>>) -> Result<FixAllPreview> {
    let (before, all) = plan_all_for(root, rules)?;
    let Some(all) = all else {
        let card = before.scorecard();
        return Ok(FixAllPreview {
            token: String::new(),
            rules: vec![],
            patches: vec![],
            notes: vec![],
            before: card.clone().into(),
            predicted: card.into(),
            closes: 0,
            manual: before.findings.len(),
            still_open: vec![],
            introduced: vec![],
            conflicts: vec![],
            ready: false,
        });
    };
    let plan = &all.plan;
    let rules: BTreeSet<String> = plan
        .patches
        .iter()
        .flat_map(|p| p.rules.iter().cloned())
        .collect();
    Ok(FixAllPreview {
        token: if plan.is_empty() {
            String::new()
        } else {
            plan.token()
        },
        rules: rules.into_iter().collect(),
        patches: plan
            .patches
            .iter()
            .map(|p| FixAllPatch {
                patch: patch_view(p, &plan.secrets),
                rules: p.rules.iter().cloned().collect(),
            })
            .collect(),
        notes: plan
            .notes
            .iter()
            .map(|n| NoteView {
                rule_id: n.rule_id.clone(),
                text: n.text.clone(),
            })
            .collect(),
        before: all.before.clone().into(),
        predicted: all.predicted.clone().into(),
        closes: all.closed.len(),
        manual: all.manual.len(),
        conflicts: plan
            .conflicts
            .iter()
            .map(|c| ConflictView {
                file: c.file.clone(),
                rules: c.rules.clone(),
            })
            .collect(),
        ready: all.ready(),
        still_open: all.still_open.clone(),
        introduced: all.introduced.clone(),
    })
}

/// One secret a reviewed plan hides in its diff (S2), when the user asks to
/// see it. The plan is made again and must still be the one reviewed (same
/// token): `rule_id` for a one-rule fix, `rules` for "Fix all".
pub fn reveal(
    root: &Path,
    rule_id: Option<&str>,
    rules: Option<Vec<String>>,
    expected: &str,
    index: usize,
) -> Result<String> {
    let plan = match rule_id {
        Some(r) => {
            let rule_id = known_rule(r)?;
            plan_for(root, &rule_id)?.1
        }
        None => reviewed_plan(root, rules, expected)?.plan,
    };
    if plan.token() != expected {
        return Err(stale());
    }
    plan.secrets.get(index).cloned().ok_or_else(stale)
}

/// The "Fix all" plan the user reviewed, made again for the same rules and
/// checked: the same token, no conflict, the re-scan in memory passed.
/// Before it is written to disk ([`apply_all`]) or sent to GitHub as a pull
/// request (DK6).
pub fn reviewed_plan(
    root: &Path,
    rules: Option<Vec<String>>,
    expected: &str,
) -> Result<fix::FixAll> {
    if expected.len() != 32
        || !expected
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    {
        return Err(stale());
    }
    let (_, all) = plan_all_for(root, rules)?;
    let Some(all) = all.filter(|a| !a.plan.is_empty()) else {
        return Err(localized(
            Code::StalePlan,
            "Nothing left to change. Scan again to refresh the report.",
            "Não há mais nada a mudar. Varra de novo para atualizar o laudo.",
        ));
    };
    if all.plan.token() != expected {
        return Err(stale());
    }
    if let Some(e) = conflict_error(&all.plan) {
        return Err(e);
    }
    if !all.ready() {
        return Err(localized(
            Code::Other,
            "The check before writing did not pass: a fix would leave its problem open or open a new one. Fix those rules one at a time.",
            "A conferência antes de gravar não passou: uma correção deixaria o problema aberto ou abriria outro. Corrija essas regras uma por vez.",
        ));
    }
    Ok(all)
}

/// Writes the "Fix all" plan the user reviewed (the same rules, still with
/// `expected` as its token) in one engine transaction: all of it or, if
/// anything fails or the app is killed on the way, none of it (the journal
/// puts the files back on the next start). The undo backup is saved first,
/// like [`apply`].
pub fn apply_all(
    store: &Store,
    root: &Path,
    rules: Option<Vec<String>>,
    expected: &str,
    progress: &(dyn Fn(FixProgress) + Sync),
) -> Result<FixResult> {
    if expected.len() != 32
        || !expected
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    {
        return Err(stale());
    }
    let root = root.to_path_buf();
    pending_error(store, &root)?;
    let all = reviewed_plan(&root, rules, expected)?;
    let plan = &all.plan;
    let label = plan
        .patches
        .iter()
        .flat_map(|p| p.rules.iter().map(String::as_str))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>()
        .join(",");

    let backup = Backup {
        id: store::new_id(),
        project_id: store::project_id(&root),
        root: root.display().to_string(),
        rule_id: label.clone(),
        created_at: store::now_ms(),
        files: plan
            .patches
            .iter()
            .map(|p| BackupFile {
                file: p.file.clone(),
                before: p.before.clone(),
                after_hash: store::hash(&[&p.after]),
            })
            .collect(),
        undone: false,
    };
    store.save_backup(&backup)?;
    let opts = ApplyOptions {
        expected_token: Some(expected.to_string()),
        backup: false,
        journals: Some(store.journals()),
        ..Default::default()
    };
    if let Err(e) = plan.apply_tx(&root, &opts, progress) {
        // Undo must never point at a fix that did not happen.
        let _ = store.remove_backup(&backup.id);
        return Err(e);
    }

    // Re-check from disk, not from memory: this is what "verified" means.
    let after = engine_scan(&root, &|_| {})?;
    let still = fingerprints(&after);
    let (verified, still_open): (Vec<String>, Vec<String>) = plan
        .targeted
        .iter()
        .cloned()
        .partition(|f| !still.contains(f.as_str()));
    let s = record(
        store,
        &root,
        after,
        Record {
            kind: ScanKind::Fix,
            rule_id: Some(&label),
            verified: verified.clone(),
            backup_id: Some(backup.id.clone()),
        },
    )?;
    Ok(FixResult {
        report: to_view(&s, &root),
        rule_id: label,
        backup_id: backup.id,
        verified,
        still_open,
        checks: vec![],
        files: plan.patches.iter().map(|p| p.file.clone()).collect(),
    })
}

/// DK10: scans again to find the finding (it may be gone: the check then
/// uses the value read earlier in this session, if any).
pub fn leak_check(
    root: &Path,
    seen: &crate::leak::Seen,
    fingerprint: &str,
) -> Result<crate::leak::LeakCheck> {
    if fingerprint.is_empty()
        || fingerprint.len() > 128
        || !fingerprint.bytes().all(|c| c.is_ascii_alphanumeric())
    {
        bail!("unknown finding");
    }
    let report = engine_scan(root, &|_| {})?;
    let f = report
        .findings
        .iter()
        .find(|f| f.fingerprint == fingerprint && crate::leak::is_leak(&f.rule_id));
    crate::leak::check(root, seen, f, fingerprint)
}

/// Puts back the files a fix changed, in one engine transaction, then
/// re-checks the project. The backup's folder must be one the user chose.
pub fn undo(store: &Store, access: &Access, backup_id: &str) -> Result<ReportView> {
    let mut b = store.load_backup(backup_id)?;
    if b.undone {
        return Err(localized(
            Code::Other,
            "This fix was already undone.",
            "Esta correção já foi desfeita.",
        ));
    }
    let root = access.check(store, &b.root)?;
    pending_error(store, &root)?;
    let mut changed = Vec::new();
    let mut plan = fix::FixPlan::default();
    let mut created = Vec::new();
    for f in &b.files {
        let now = safe_fs::read(&root, &f.file)?;
        // Already as before the fix: an earlier undo got this far.
        if now == f.before {
            continue;
        }
        if now.as_deref().map(|t| store::hash(&[t])) != Some(f.after_hash.clone()) {
            changed.push(f.file.clone());
            continue;
        }
        match &f.before {
            Some(text) => plan.patches.push(Patch {
                file: f.file.clone(),
                before: now,
                after: text.clone(),
                rules: BTreeSet::from([b.rule_id.clone()]),
            }),
            None => created.push(f.file.clone()),
        }
    }
    if !changed.is_empty() {
        return Err(localized(
            Code::EditedSince,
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
    plan.patches.sort_by(|a, b| a.file.cmp(&b.file));
    if !plan.is_empty() {
        let opts = ApplyOptions {
            journals: Some(store.journals()),
            ..Default::default()
        };
        plan.apply_tx(&root, &opts, &|_| {})?;
    }
    // Files the fix created hold nothing of the user's: removed after the
    // rewrites went through, each one checked again just before.
    for f in b.files.iter().filter(|f| created.contains(&f.file)) {
        let now = safe_fs::read(&root, &f.file)?;
        if now.as_deref().map(|t| store::hash(&[t])) == Some(f.after_hash.clone()) {
            safe_fs::remove(&root, &f.file)?;
        }
    }
    // An undone fix cannot be undone again: keep no copy of the old files.
    b.undone = true;
    for f in &mut b.files {
        f.before = None;
    }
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

/// What recovering the fixes a crash left half written would do (S1).
pub fn tx_pending(store: &Store, root: &Path) -> Result<Vec<Pending>> {
    fix::pending(root, &store.journals())
}

/// Undoes fixes a crash left half written (engine `fix::recover`), exactly
/// as `confirmed` (what the user saw and said yes to) says.
pub fn tx_recover(store: &Store, root: &Path, confirmed: &[Pending]) -> Result<Vec<Recovered>> {
    fix::recover(root, &store.journals(), confirmed).map_err(|e| {
        if e.to_string().contains("look at it again") {
            localized(
                Code::PendingTx,
                "The interrupted fix changed since it was shown. Look at it again before recovering.",
                "A correção interrompida mudou desde que foi mostrada. Veja de novo antes de recuperar.",
            )
        } else {
            e
        }
    })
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

/// A saved scan as a file to hand over: extension, dialog label and bytes.
/// The HTML and PDF are rendered by lockpick-report, the same renderer as
/// `lockpick report`, so the app and the CLI give the same document.
pub fn export(
    s: &StoredScan,
    format: &str,
    lang: Lang,
) -> Result<(&'static str, &'static str, Vec<u8>)> {
    let rules = builtin_rules();
    let pretty = |v: serde_json::Value| -> Result<Vec<u8>> {
        Ok((serde_json::to_string_pretty(&v)? + "\n").into_bytes())
    };
    let document = || {
        let opts = lockpick_report::Options {
            project: Some(store::project_name(Path::new(&s.report.root))),
            date: lockpick_report::Date::from_unix(s.scanned_at / 1000),
            ..Default::default()
        };
        (output::to_report(&s.report, rules, lang), opts)
    };
    Ok(match format {
        "sarif" => (
            "sarif",
            "SARIF 2.1.0",
            pretty(output::to_sarif(&s.report, rules, lang))?,
        ),
        "json" => (
            "json",
            "JSON",
            pretty(output::to_json(&s.report, rules, lang))?,
        ),
        "html" => {
            let (doc, opts) = document();
            (
                "html",
                "HTML",
                lockpick_report::html(&doc, &opts)?.into_bytes(),
            )
        }
        "pdf" => {
            let (doc, opts) = document();
            ("pdf", "PDF", lockpick_report::pdf(&doc, &opts)?)
        }
        other => bail!("unknown format {other}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::Localized;

    #[test]
    fn exports_render_the_saved_scan() {
        let (tmp, path) = example();
        let store = Store::new(tmp.path().join("data"));
        let r = scan(&store, &root(&path), &|_| {}, &|| false).unwrap();
        let s = store.load_scan(&r.project_id, &r.scan_id).unwrap();
        let (ext, _, html) = export(&s, "html", Lang::Pt).unwrap();
        assert_eq!(ext, "html");
        let html = String::from_utf8(html).unwrap();
        assert!(html.starts_with("<!doctype html>"));
        assert!(!html.contains("<script"));
        assert!(html.contains("LP-STRIPE-001") && html.contains("shop"));
        let (ext, _, pdf) = export(&s, "pdf", Lang::En).unwrap();
        assert_eq!(ext, "pdf");
        assert!(pdf.starts_with(b"%PDF-"));
        let (_, _, json) = export(&s, "json", Lang::En).unwrap();
        assert!(serde_json::from_slice::<serde_json::Value>(&json).is_ok());
        assert!(export(&s, "docx", Lang::En).is_err());
    }

    /// The screens count "automatic fix" the way "Fix all" closes findings.
    #[test]
    fn autofix_means_fix_all_writes_it() {
        let (tmp, path) = example();
        let store = Store::new(tmp.path().join("data"));
        let r = scan(&store, &root(&path), &|_| {}, &|| false).unwrap();
        let all = preview_all(&root(&path), None).unwrap();
        assert_eq!(r.findings.iter().filter(|f| f.autofix).count(), all.closes);
        // The key already in .env gets no patch, so it is not "automatic"...
        let env = r
            .findings
            .iter()
            .find(|f| f.rule_id == "LP-SEC-001")
            .unwrap();
        assert!(!env.autofix);
        // ...and still comes with the text for the user's AI.
        assert!(env.ai_prompt.is_some());
    }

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

    fn root(path: &str) -> PathBuf {
        folder(path).unwrap()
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
        let access = Access::default();
        access.grant(Path::new(&path));

        let stages = std::sync::Mutex::new(Vec::new());
        let r = scan(
            &store,
            &root(&path),
            &|p| stages.lock().unwrap().push(p),
            &|| false,
        )
        .unwrap();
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

        let p = preview(&root(&path), "LP-STRIPE-001").unwrap();
        assert!(!p.patches.is_empty());
        assert!(p.closes > 0);
        assert!(apply(&store, &root(&path), "LP-STRIPE-001", "stale", &|_| {}).is_err());

        let route = Path::new(&path).join("app/api/webhooks/stripe/route.ts");
        let original = std::fs::read_to_string(&route).unwrap();
        let done = apply(&store, &root(&path), "LP-STRIPE-001", &p.token, &|_| {}).unwrap();
        assert!(!done.verified.is_empty());
        assert!(done.still_open.is_empty());
        assert_eq!(done.checks[0].after, 0);
        assert_ne!(std::fs::read_to_string(&route).unwrap(), original);

        let back = undo(&store, &access, &done.backup_id).unwrap();
        assert_eq!(std::fs::read_to_string(&route).unwrap(), original);
        assert!(back.findings.iter().any(|f| f.rule_id == "LP-STRIPE-001"));
        assert!(undo(&store, &access, &done.backup_id).is_err());
        // The undone backup no longer holds the original files.
        let kept = store.load_backup(&done.backup_id).unwrap();
        assert!(kept.undone && kept.files.iter().all(|f| f.before.is_none()));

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
        let access = Access::default();
        access.grant(Path::new(&path));
        let p = preview(&root(&path), "LP-STRIPE-001").unwrap();
        let done = apply(&store, &root(&path), "LP-STRIPE-001", &p.token, &|_| {}).unwrap();
        let route = Path::new(&path).join("app/api/webhooks/stripe/route.ts");
        std::fs::write(&route, "// edited by hand\n").unwrap();
        let err = undo(&store, &access, &done.backup_id).err().unwrap();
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
        scan(&store, &root(&path), &|_| {}, &|| false).unwrap();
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
        let err = preview(&root(&path), "LP-STRIPE-001").err().unwrap();
        assert!(format!("{err:#}").contains("symlink"), "{err:#}");
        assert!(apply(&store, &root(&path), "LP-STRIPE-001", "any", &|_| {}).is_err());
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "keep");
    }

    #[test]
    fn rejects_rules_without_fixer_and_files() {
        let (_tmp, path) = example();
        assert!(preview(&root(&path), "LP-SUPA-002").is_err());
        assert!(folder(&format!("{path}/package.json")).is_err());
    }

    /// D27: undo goes through the same folder check as everything else.
    #[test]
    fn undo_needs_a_chosen_folder() {
        let (tmp, path) = example();
        let store = Store::new(tmp.path().join("data"));
        let p = preview(&root(&path), "LP-STRIPE-001").unwrap();
        let done = apply(&store, &root(&path), "LP-STRIPE-001", &p.token, &|_| {}).unwrap();
        // A backup that points at a folder neither chosen nor in the history.
        let other = tmp.path().join("other");
        std::fs::create_dir_all(&other).unwrap();
        let mut b = store.load_backup(&done.backup_id).unwrap();
        b.root = other.display().to_string();
        store.save_backup(&b).unwrap();
        let err = undo(&store, &Access::default(), &done.backup_id)
            .err()
            .unwrap();
        assert_eq!(
            err.downcast_ref::<Localized>().unwrap().code,
            Code::NotAuthorized
        );
        // And forgetting the project deletes its backups.
        let gone = store.forget(&done.report.project_id).unwrap();
        assert_eq!(gone.backups, 1);
        assert!(store.load_backup(&done.backup_id).is_err());
    }

    #[test]
    fn stale_token_and_progress() {
        let (tmp, path) = example();
        let store = Store::new(tmp.path().join("data"));
        let p = preview(&root(&path), "LP-STRIPE-001").unwrap();
        assert_eq!(p.token.len(), 32);
        assert!(p.conflicts.is_empty());
        let err = apply(
            &store,
            &root(&path),
            "LP-STRIPE-001",
            "0".repeat(32).as_str(),
            &|_| {},
        )
        .err()
        .unwrap();
        assert_eq!(
            err.downcast_ref::<Localized>().unwrap().code,
            Code::StalePlan
        );
        // Nothing saved for a fix that did not happen.
        assert!(store.backup_count() == 0);
        let stages = Mutex::new(Vec::new());
        apply(&store, &root(&path), "LP-STRIPE-001", &p.token, &|s| {
            stages.lock().unwrap().push(s)
        })
        .unwrap();
        let stages = stages.into_inner().unwrap();
        assert_eq!(stages.first(), Some(&FixProgress::Checking));
        assert_eq!(stages.last(), Some(&FixProgress::Committed));
        assert_eq!(store.backup_count(), 1);
    }

    /// A journal left by a crash blocks new fixes until the user confirms
    /// its recovery (S1). It lives in the app's data folder, never in the
    /// project.
    #[test]
    fn pending_transactions_are_reported_and_recovered() {
        let (tmp, path) = example();
        let store = Store::new(tmp.path().join("data"));
        let dir = root(&path);
        let folder = store.journals().folder_of(&dir).unwrap();
        assert!(folder.starts_with(tmp.path().join("data")));
        std::fs::create_dir_all(&folder).unwrap();
        // One that does not open (changed, or another key): never used.
        std::fs::write(folder.join("20260101-1-0.lpj"), "LPB2 forged").unwrap();
        assert_eq!(
            folder_info(&store, &dir, false).unwrap().pending_tx.len(),
            1
        );
        let p = preview(&root(&path), "LP-STRIPE-001").unwrap();
        let err = apply(&store, &root(&path), "LP-STRIPE-001", &p.token, &|_| {})
            .err()
            .unwrap();
        assert_eq!(
            err.downcast_ref::<Localized>().unwrap().code,
            Code::PendingTx
        );
        let shown = tx_pending(&store, &dir).unwrap();
        assert!(shown[0].damaged);
        // Only what was shown is recovered.
        assert!(tx_recover(&store, &dir, &[]).is_err());
        tx_recover(&store, &dir, &shown).unwrap();
        assert!(folder_info(&store, &dir, false)
            .unwrap()
            .pending_tx
            .is_empty());
        apply(&store, &root(&path), "LP-STRIPE-001", &p.token, &|_| {}).unwrap();
        assert!(!dir.join(".lockpick/tx").exists());
    }

    /// S2: no preview the page gets holds a secret the fix moves; the page
    /// asks for one by index, with the token it reviewed.
    #[test]
    fn previews_never_carry_the_secrets() {
        let (_tmp, path) = example();
        let dir = root(&path);
        let before = engine_scan(&dir, &|_| {}).unwrap();
        let plan = fix::plan(&dir, &before, &[]).unwrap();
        assert!(!plan.secrets.is_empty());
        let all = preview_all(&dir, None).unwrap();
        let mut shown = serde_json::to_string(&all).unwrap();
        for f in &before.findings {
            if let Ok(p) = preview(&dir, &f.rule_id) {
                shown.push_str(&serde_json::to_string(&p).unwrap());
            }
        }
        for s in &plan.secrets {
            assert!(!shown.contains(s.as_str()), "a preview holds {s:.8}…");
        }
        assert!(shown.contains("\u{E000}secret:0:"));
        let all_plan = fix::plan_all(&dir, &before, &advisories::scan_options(), &|_| {})
            .unwrap()
            .plan;
        assert_eq!(
            reveal(&dir, None, None, &all.token, 0).unwrap(),
            all_plan.secrets[0]
        );
        // Another token, or an index past the list: refused.
        assert!(reveal(&dir, None, None, &"0".repeat(32), 0).is_err());
        assert!(reveal(&dir, None, None, &all.token, 999).is_err());
    }

    /// A 0.3 journal in the project is never read: it blocks nothing,
    /// recovers nothing, and the page is told (S1).
    #[test]
    fn journals_in_the_project_are_ignored_and_reported() {
        let (tmp, path) = example();
        let store = Store::new(tmp.path().join("data"));
        let dir = root(&path);
        std::fs::create_dir_all(dir.join(".lockpick/tx")).unwrap();
        std::fs::write(
            dir.join(".lockpick/tx/1-1-1.json"),
            r#"{"format":1,"id":"1-1-1","state":"pending","files":[{"file":"package.json","before":"{}","after_sha256":"00","tmp":".env"}]}"#,
        )
        .unwrap();
        let info = folder_info(&store, &dir, false).unwrap();
        assert!(info.legacy_tx);
        assert!(info.pending_tx.is_empty());
        let p = preview(&dir, "LP-STRIPE-001").unwrap();
        apply(&store, &dir, "LP-STRIPE-001", &p.token, &|_| {}).unwrap();
    }

    /// DK3: "Fix all" closes every fixable finding of the example in one
    /// transaction, predicts the score the re-scan then gives, and refuses a
    /// stale review or a selection it did not plan.
    #[test]
    fn fix_all_closes_what_it_predicts() {
        let (tmp, path) = example();
        let store = Store::new(tmp.path().join("data"));
        let p = preview_all(&root(&path), None).unwrap();
        assert!(p.ready, "conflicts {:?}", p.conflicts.len());
        assert!(p.rules.len() >= 3, "{:?}", p.rules);
        assert!(p.patches.iter().all(|x| !x.rules.is_empty()));
        assert!(p.predicted.overall > p.before.overall);
        // Rejecting a rule is a new plan with its own token.
        let fewer: Vec<String> = p.rules[1..].to_vec();
        let q = preview_all(&root(&path), Some(fewer.clone())).unwrap();
        assert_ne!(q.token, p.token);
        assert!(!q.rules.contains(&p.rules[0]));
        assert!(preview_all(&root(&path), Some(vec![]))
            .unwrap()
            .patches
            .is_empty());
        let err = apply_all(&store, &root(&path), Some(fewer), &p.token, &|_| {})
            .err()
            .unwrap();
        assert_eq!(
            err.downcast_ref::<Localized>().unwrap().code,
            Code::StalePlan
        );

        let done = apply_all(&store, &root(&path), None, &p.token, &|_| {}).unwrap();
        assert!(done.still_open.is_empty(), "{:?}", done.still_open);
        assert_eq!(done.report.score, p.predicted.overall.unwrap());
        // Undo puts every file back.
        let access = Access::default();
        access.grant(Path::new(&path));
        let back = undo(&store, &access, &done.backup_id).unwrap();
        assert_eq!(back.score, p.before.overall.unwrap());
    }

    /// DK3: a failure in the middle of writing leaves every file as it was.
    #[test]
    fn fix_all_failing_midway_changes_nothing() {
        let (tmp, path) = example();
        let store = Store::new(tmp.path().join("data"));
        let dir = root(&path);
        let before = engine_scan(&dir, &|_| {}).unwrap();
        let all = fix::plan_all(&dir, &before, &advisories::scan_options(), &|_| {}).unwrap();
        assert!(all.plan.patches.len() > 1);
        let snapshot: Vec<_> = all
            .plan
            .patches
            .iter()
            .map(|p| safe_fs::read(&dir, &p.file).unwrap())
            .collect();
        let opts = ApplyOptions {
            fault: Some(fix::tx::Fault::FailAfterRenames(1)),
            journals: Some(store.journals()),
            ..Default::default()
        };
        assert!(all.plan.apply_tx(&dir, &opts, &|_| {}).is_err());
        for (p, was) in all.plan.patches.iter().zip(snapshot) {
            assert_eq!(safe_fs::read(&dir, &p.file).unwrap(), was, "{}", p.file);
        }
    }

    #[test]
    fn cancelled_scans_are_not_saved() {
        let (tmp, path) = example();
        let store = Store::new(tmp.path().join("data"));
        let err = scan(&store, &root(&path), &|_| {}, &|| true).err().unwrap();
        assert_eq!(
            err.downcast_ref::<Localized>().unwrap().code,
            Code::Cancelled
        );
        assert!(store.projects().is_empty());
    }

    /// D1: the example is a fresh copy, granted alone, never a user folder.
    #[test]
    fn example_is_a_fresh_granted_copy() {
        let tmp = tempfile::tempdir().unwrap();
        let store = Store::new(tmp.path().join("data"));
        let access = Access::default();
        let a = open_example(&store, &access).unwrap();
        let b = open_example(&store, &access).unwrap();
        assert_ne!(a.path, b.path);
        assert!(a.example);
        assert!(access.is_example(Path::new(&a.path)));
        assert!(access.check(&store, &a.path).is_ok());
        assert!(Path::new(&a.path).join("package.json").is_file());
        let r = scan(&store, &root(&a.path), &|_| {}, &|| false).unwrap();
        assert!(r.findings.iter().any(|f| f.rule_id == "LP-STRIPE-001"));
        // Its parent (the temp folder) is not granted.
        let parent = Path::new(&a.path).parent().unwrap().display().to_string();
        assert!(Access::default()
            .check(&Store::new(tmp.path().join("d2")), &parent)
            .is_err());
        for p in [&a.path, &b.path] {
            std::fs::remove_dir_all(p).unwrap();
        }
    }

    /// PR13-7: a whole disk or the home folder is never granted.
    #[test]
    fn broad_folders_are_never_projects() {
        let tmp = tempfile::tempdir().unwrap();
        let store = Store::new(tmp.path().join("data"));
        let access = Access::default();
        let disk = std::path::Path::new(if cfg!(windows) { "C:\\" } else { "/" });
        assert!(access.grant(disk).is_none());
        assert!(access.check(&store, &disk.display().to_string()).is_err());
        if let Some(home) = std::env::home_dir() {
            assert!(access.grant(&home).is_none());
            // Above the home folder, and the top of Documents.
            assert!(access.grant(home.parent().unwrap()).is_none());
            let docs = home.join("Documents");
            if docs.is_dir() {
                assert!(access.grant(&docs).is_none());
            }
            // A project inside the home folder is fine.
            let project = tempfile::tempdir_in(&home).unwrap();
            assert!(access.grant(project.path()).is_some());
            let err = access
                .check(&store, &home.display().to_string())
                .err()
                .unwrap();
            assert_eq!(
                err.downcast_ref::<Localized>().unwrap().code,
                Code::NotAuthorized
            );
        }
    }

    /// PR13-6: malformed rule ids and tokens are refused before any work.
    #[test]
    fn malformed_rule_ids_and_tokens() {
        let (tmp, path) = example();
        let store = Store::new(tmp.path().join("data"));
        assert!(preview(&root(&path), &"A".repeat(33)).is_err());
        assert!(preview(&root(&path), "../LP-STRIPE-001").is_err());
        for token in ["", "zz", &"G".repeat(32), &"a".repeat(33)] {
            let err = apply(&store, &root(&path), "LP-STRIPE-001", token, &|_| {})
                .err()
                .unwrap();
            assert_eq!(
                err.downcast_ref::<Localized>().unwrap().code,
                Code::StalePlan
            );
        }
    }

    /// PR13-5: an undo cut short after the rewrites finishes on retry.
    #[test]
    fn undo_resumes_after_a_partial_run() {
        let (tmp, path) = example();
        let store = Store::new(tmp.path().join("data"));
        let access = Access::default();
        access.grant(Path::new(&path));
        let p = preview(&root(&path), "LP-STRIPE-001").unwrap();
        let done = apply(&store, &root(&path), "LP-STRIPE-001", &p.token, &|_| {}).unwrap();
        // Put one rewritten file back by hand, as a crashed undo would.
        let b = store.load_backup(&done.backup_id).unwrap();
        let first = b.files.iter().find(|f| f.before.is_some()).unwrap();
        std::fs::write(
            Path::new(&path).join(&first.file),
            first.before.as_ref().unwrap(),
        )
        .unwrap();
        undo(&store, &access, &done.backup_id).unwrap();
        for f in &b.files {
            let now = std::fs::read_to_string(Path::new(&path).join(&f.file)).ok();
            assert_eq!(now, f.before);
        }
    }

    /// Records real engine output for the browser preview used to capture
    /// screenshots: `cargo test write_demo_fixture -- --ignored`.
    #[test]
    #[ignore]
    fn write_demo_fixture() {
        let (tmp, path) = example();
        let store = Store::new(tmp.path().join("data"));
        let events = std::sync::Mutex::new(Vec::new());
        let first = scan(
            &store,
            &root(&path),
            &|p| events.lock().unwrap().push(p),
            &|| false,
        )
        .unwrap();
        let preview_stripe = preview(&root(&path), "LP-STRIPE-001").unwrap();
        let preview_rls = preview(&root(&path), "LP-SUPA-001").unwrap();
        let fix_all = preview_all(&root(&path), None).unwrap();
        let fixed = apply(
            &store,
            &root(&path),
            "LP-STRIPE-001",
            &preview_stripe.token,
            &|_| {},
        )
        .unwrap();
        let history = store.history(&first.project_id).unwrap();
        let projects = store.projects();
        let v = serde_json::json!({
            "root": path,
            "progress": events.into_inner().unwrap(),
            "report": first,
            "previews": { "LP-STRIPE-001": preview_stripe, "LP-SUPA-001": preview_rls },
            "fix_all": fix_all,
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
