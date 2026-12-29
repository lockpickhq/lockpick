// SPDX-License-Identifier: AGPL-3.0-only
//! Scan history and fix backups, as plain JSON files in the app's data
//! folder. Nothing here ever leaves the machine. The folder and every file
//! in it are the user's only (S6: `0700` and `0600` on Linux and macOS;
//! Windows keeps them under the user's profile).

use crate::vault::{owner_only, KeyStore, Vault};
use crate::view::ScanKind;
use anyhow::{bail, Context, Result};
use lockpick_engine::{Lang, Report, Severity};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// FNV-1a, enough to name a folder after a path or to compare contents.
pub fn hash(parts: &[&str]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for p in parts {
        for b in p.bytes().chain([0xff]) {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    }
    format!("{h:016x}")
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProjectEntry {
    pub id: String,
    pub path: String,
    pub name: String,
    pub last_scan_id: String,
    pub last_scan_at: u64,
    pub last_grade: String,
    pub last_score: u32,
    pub last_open: usize,
    /// Worst severity of the last scan and how many findings have it (0.3,
    /// for the start screen's list); absent in entries saved before.
    #[serde(default)]
    pub last_worst: Option<Severity>,
    #[serde(default)]
    pub last_worst_count: usize,
    /// `owner/name` of a GitHub repository scanned from its download (DK5):
    /// its folder is temporary, so opening it again downloads it again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote: Option<String>,
}

#[derive(Serialize, Deserialize)]
pub struct StoredScan {
    pub id: String,
    pub project_id: String,
    pub scanned_at: u64,
    pub kind: ScanKind,
    /// Rule the fix was for (kind = fix / undo).
    #[serde(default)]
    pub rule_id: Option<String>,
    /// Findings the fix closed and the re-check confirmed gone.
    #[serde(default)]
    pub verified: Vec<String>,
    /// Backup that can undo the fix (kind = fix).
    #[serde(default)]
    pub backup_id: Option<String>,
    /// See [`ProjectEntry::remote`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote: Option<String>,
    pub report: Report,
}

#[derive(Serialize)]
pub struct ScanSummary {
    pub id: String,
    pub scanned_at: u64,
    pub kind: ScanKind,
    pub rule_id: Option<String>,
    pub verified: usize,
    pub score: u32,
    pub grade: &'static str,
    pub open: usize,
    pub critical: usize,
    pub high: usize,
    /// Score per category, in scorecard order (empty for a folder with
    /// nothing to scan).
    pub categories: Vec<CategoryPoint>,
}

#[derive(Serialize)]
pub struct CategoryPoint {
    pub id: &'static str,
    pub score: u32,
    pub tenths: u32,
}

#[derive(Serialize)]
pub struct ForgetResult {
    pub scans: usize,
    pub backups: usize,
}

#[derive(Serialize, Deserialize)]
pub struct BackupFile {
    pub file: String,
    /// The original content, `None` when the fix created the file.
    pub before: Option<String>,
    /// Hash of what the fix wrote, to refuse an undo over later edits.
    pub after_hash: String,
}

#[derive(Serialize, Deserialize)]
pub struct Backup {
    pub id: String,
    pub project_id: String,
    pub root: String,
    pub rule_id: String,
    pub created_at: u64,
    pub files: Vec<BackupFile>,
    #[serde(default)]
    pub undone: bool,
}

pub struct Store {
    dir: PathBuf,
    lock: Mutex<()>,
    vault: Arc<Vault>,
}

/// Backups older than this are deleted, unless the user picks another
/// period (1-365 days).
pub const DEFAULT_RETENTION_DAYS: u32 = 30;
const DAY_MS: u64 = 24 * 60 * 60 * 1000;
/// Scans kept per project; older ones are deleted (S6). The user can pick
/// another number in [`HISTORY_LIMITS`].
pub const DEFAULT_HISTORY_LIMIT: u32 = 500;
pub const HISTORY_LIMITS: std::ops::RangeInclusive<u32> = 10..=10_000;

#[derive(Serialize, Deserialize)]
struct Settings {
    #[serde(default = "default_retention")]
    backup_days: u32,
    /// The user's answer for each network feature (D26), by id. A feature
    /// missing here was never asked about and stays off.
    #[serde(default)]
    net: BTreeMap<String, bool>,
    #[serde(default)]
    update_channel: UpdateChannel,
    /// Projects the user is watching (D19), by id: watched again at start.
    #[serde(default)]
    watched: BTreeSet<String>,
    /// System notifications from the watcher (on unless turned off).
    #[serde(default = "yes")]
    watch_notify: bool,
    /// Language of those notifications, the page's.
    #[serde(default)]
    watch_lang: Lang,
    /// The last scan of each project the tray warned about ("the grade got
    /// worse"), by project id: a restart never warns about it again.
    #[serde(default)]
    tray_warned: BTreeMap<String, String>,
    /// Scans kept per project (S6).
    #[serde(default = "default_history_limit")]
    history_limit: u32,
}

fn default_history_limit() -> u32 {
    DEFAULT_HISTORY_LIMIT
}

fn yes() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            backup_days: DEFAULT_RETENTION_DAYS,
            net: BTreeMap::new(),
            update_channel: UpdateChannel::default(),
            watched: BTreeSet::new(),
            watch_notify: true,
            watch_lang: Lang::default(),
            tray_warned: BTreeMap::new(),
            history_limit: DEFAULT_HISTORY_LIMIT,
        }
    }
}

/// Which releases the updater follows (D23).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UpdateChannel {
    #[default]
    Stable,
    Beta,
}

fn default_retention() -> u32 {
    DEFAULT_RETENTION_DAYS
}

/// What the Settings screen shows about backups (ADR 0002, 3.4).
#[derive(Debug, Serialize)]
pub struct BackupStatus {
    /// Always true: there is no unencrypted mode.
    pub encrypted: bool,
    pub key_store: KeyStore,
    /// Why the keychain is not used, when it is not (S4): Settings shows
    /// "backups without the keychain".
    pub keychain_error: Option<String>,
    pub retention_days: u32,
    /// Scans kept per project (S6).
    pub history_limit: u32,
    pub count: usize,
    pub bytes: u64,
}

/// Creates `dir` and its missing parents, each one the user's only.
fn private_dirs(dir: &Path) -> Result<()> {
    if dir.is_dir() {
        return Ok(());
    }
    if let Some(parent) = dir.parent() {
        private_dirs(parent)?;
    }
    match fs::create_dir(dir) {
        Ok(()) => owner_only(dir),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(e) => Err(e).with_context(|| format!("creating {}", dir.display())),
    }
}

fn write_json(path: &Path, v: &impl Serialize) -> Result<()> {
    if let Some(d) = path.parent() {
        private_dirs(d)?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(v)?)?;
    owner_only(&tmp)?;
    fs::rename(&tmp, path).with_context(|| format!("writing {}", path.display()))
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T> {
    let bytes = fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    Ok(serde_json::from_slice(&bytes)?)
}

/// Ids are generated by us; refuse anything that could walk out of a folder.
/// At most 64 of `[A-Za-z0-9-]`, and never a name Windows reserves.
fn check_id(id: &str) -> Result<()> {
    let reserved = {
        let stem = id.split('.').next().unwrap_or("").to_ascii_uppercase();
        matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || ((stem.starts_with("COM") || stem.starts_with("LPT"))
                && stem.len() == 4
                && stem.as_bytes()[3].is_ascii_digit())
    };
    if id.is_empty()
        || id.len() > 64
        || reserved
        || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        bail!("invalid id");
    }
    Ok(())
}

impl Store {
    /// A store whose backup key is a file in `dir` (tests).
    #[cfg(test)]
    pub fn new(dir: PathBuf) -> Self {
        Store::with_vault(dir.clone(), Vault::file_only(dir))
    }

    pub fn with_vault(dir: PathBuf, vault: Vault) -> Self {
        // The data folder holds scans (paths, findings) and backups: the
        // user's only, also when it was made by an older version (S6).
        let _ =
            fs::create_dir_all(&dir).and_then(|()| owner_only(&dir).map_err(std::io::Error::other));
        Store {
            dir,
            lock: Mutex::new(()),
            vault: Arc::new(vault),
        }
    }

    /// Where fix journals go (S1): this folder, never the project, sealed
    /// with the backup key.
    pub fn journals(&self) -> lockpick_engine::fix::Journals {
        lockpick_engine::fix::Journals::new(self.dir.join("tx"), self.vault.clone())
    }

    fn projects_file(&self) -> PathBuf {
        self.dir.join("projects.json")
    }

    fn scan_file(&self, project: &str, scan: &str) -> Result<PathBuf> {
        check_id(project)?;
        check_id(scan)?;
        Ok(self
            .dir
            .join("history")
            .join(project)
            .join(format!("{scan}.json")))
    }

    pub fn projects(&self) -> Vec<ProjectEntry> {
        let mut v: Vec<ProjectEntry> = read_json(&self.projects_file()).unwrap_or_default();
        v.sort_by_key(|p| std::cmp::Reverse(p.last_scan_at));
        v
    }

    pub fn save_scan(&self, root: &Path, scan: &StoredScan) -> Result<()> {
        let _g = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        write_json(&self.scan_file(&scan.project_id, &scan.id)?, scan)?;
        let mut projects: Vec<ProjectEntry> = read_json(&self.projects_file()).unwrap_or_default();
        let (score, grade) = scan.report.score();
        let last_worst = scan.report.findings.iter().map(|f| f.severity).max();
        let entry = ProjectEntry {
            id: scan.project_id.clone(),
            path: root.display().to_string(),
            name: scan.remote.clone().unwrap_or_else(|| project_name(root)),
            last_scan_id: scan.id.clone(),
            last_scan_at: scan.scanned_at,
            last_grade: grade.to_string(),
            last_score: score,
            last_open: scan.report.findings.len(),
            last_worst,
            last_worst_count: scan
                .report
                .findings
                .iter()
                .filter(|f| Some(f.severity) == last_worst)
                .count(),
            remote: scan.remote.clone(),
        };
        match projects.iter_mut().find(|p| p.id == entry.id) {
            Some(p) => *p = entry,
            None => projects.push(entry),
        }
        write_json(&self.projects_file(), &projects)?;
        self.trim_history(&scan.project_id, self.settings().history_limit);
        Ok(())
    }

    /// Keeps the newest `limit` scans of a project (S6). Errors are not
    /// fatal: the next scan trims again.
    fn trim_history(&self, project: &str, limit: u32) {
        if check_id(project).is_err() {
            return;
        }
        let dir = self.dir.join("history").join(project);
        let mut scans: Vec<(u64, PathBuf)> = fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "json"))
            // Scan ids start with their time ([`new_id`]): no file is read.
            .map(|p| {
                let at = p
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .and_then(|s| s.split('-').next())
                    .and_then(|ms| ms.parse::<u64>().ok())
                    .unwrap_or(0);
                (at, p)
            })
            .collect();
        let keep = limit.max(*HISTORY_LIMITS.start()) as usize;
        if scans.len() <= keep {
            return;
        }
        scans.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
        for (_, p) in scans.drain(keep..) {
            let _ = fs::remove_file(p);
        }
    }

    /// How many scans to keep per project (S6); trims every project now.
    pub fn set_history_limit(&self, limit: u32) -> Result<()> {
        if !HISTORY_LIMITS.contains(&limit) {
            bail!(
                "keep between {} and {} scans per project",
                HISTORY_LIMITS.start(),
                HISTORY_LIMITS.end()
            );
        }
        self.edit_settings(|s| s.history_limit = limit)?;
        for p in self.projects() {
            self.trim_history(&p.id, limit);
        }
        Ok(())
    }

    pub fn load_scan(&self, project: &str, scan: &str) -> Result<StoredScan> {
        read_json(&self.scan_file(project, scan)?)
    }

    pub fn history(&self, project: &str) -> Result<Vec<ScanSummary>> {
        check_id(project)?;
        let dir = self.dir.join("history").join(project);
        let mut out = Vec::new();
        for e in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let p = e.path();
            if p.extension().is_none_or(|x| x != "json") {
                continue;
            }
            let Ok(s) = read_json::<StoredScan>(&p) else {
                continue;
            };
            let (score, grade) = s.report.score();
            out.push(ScanSummary {
                id: s.id,
                scanned_at: s.scanned_at,
                kind: s.kind,
                rule_id: s.rule_id,
                verified: s.verified.len(),
                score,
                grade,
                open: s.report.findings.len(),
                critical: s.report.count(lockpick_engine::Severity::Critical),
                high: s.report.count(lockpick_engine::Severity::High),
                categories: s
                    .report
                    .scorecard()
                    .categories
                    .into_iter()
                    .map(|c| CategoryPoint {
                        id: c.category.as_str(),
                        score: c.score,
                        tenths: c.tenths,
                    })
                    .collect(),
            });
        }
        out.sort_by_key(|s| std::cmp::Reverse(s.scanned_at));
        Ok(out)
    }

    /// Forgets a project: its scans and the backups of its fixes.
    pub fn forget(&self, project: &str) -> Result<ForgetResult> {
        check_id(project)?;
        let _g = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let dir = self.dir.join("history").join(project);
        let scans = fs::read_dir(&dir).map(|d| d.count()).unwrap_or(0);
        if dir.exists() {
            fs::remove_dir_all(&dir)?;
        }
        let mut backups = 0;
        for (path, b) in self.backups() {
            if b.project_id == project {
                fs::remove_file(&path)?;
                backups += 1;
            }
        }
        let mut projects: Vec<ProjectEntry> = read_json(&self.projects_file()).unwrap_or_default();
        projects.retain(|p| p.id != project);
        write_json(&self.projects_file(), &projects)?;
        Ok(ForgetResult { scans, backups })
    }

    fn backup_dir(&self) -> PathBuf {
        self.dir.join("backups")
    }

    /// Sealed backup files (`.lpb`) and v0.1 plain ones (`.json`), with ids.
    fn backup_files(&self) -> Vec<(String, PathBuf)> {
        fs::read_dir(self.backup_dir())
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter_map(|p| {
                let ext = p.extension()?.to_str()?;
                if ext != "lpb" && ext != "json" {
                    return None;
                }
                let id = p.file_stem()?.to_str()?.to_string();
                check_id(&id).ok()?;
                Some((id, p))
            })
            .collect()
    }

    /// Every backup that can be read, with its file.
    fn backups(&self) -> Vec<(PathBuf, Backup)> {
        self.backup_files()
            .into_iter()
            .filter_map(|(id, p)| self.read_backup(&id, &p).ok().map(|b| (p, b)))
            .collect()
    }

    #[cfg(test)]
    pub fn backup_count(&self) -> usize {
        self.backups().len()
    }

    pub fn remove_backup(&self, id: &str) -> Result<()> {
        check_id(id)?;
        for ext in ["lpb", "json"] {
            let p = self.backup_dir().join(format!("{id}.{ext}"));
            if p.exists() {
                fs::remove_file(p)?;
            }
        }
        Ok(())
    }

    fn read_backup(&self, id: &str, path: &Path) -> Result<Backup> {
        let bytes = fs::read(path).with_context(|| format!("reading {}", path.display()))?;
        let plain = if Vault::is_sealed(&bytes) {
            self.vault.open(id, &bytes)?
        } else {
            bytes // v0.1, until migrate_backups seals it
        };
        let b: Backup = serde_json::from_slice(&plain)?;
        if b.id != id {
            bail!("backup {id} holds another backup");
        }
        Ok(b)
    }

    /// Saves a backup sealed with the vault key, readable only by the user.
    pub fn save_backup(&self, b: &Backup) -> Result<()> {
        check_id(&b.id)?;
        let dir = self.backup_dir();
        fs::create_dir_all(&dir)?;
        owner_only(&dir)?;
        let sealed = self.vault.seal(&b.id, &serde_json::to_vec(b)?)?;
        let path = dir.join(format!("{}.lpb", b.id));
        let tmp = path.with_extension("tmp");
        fs::write(&tmp, sealed)?;
        owner_only(&tmp)?;
        fs::rename(&tmp, &path).with_context(|| format!("writing {}", path.display()))?;
        // A v0.1 copy in clear text must not outlive the sealed one.
        let plain = dir.join(format!("{}.json", b.id));
        if plain.exists() {
            fs::remove_file(plain)?;
        }
        Ok(())
    }

    pub fn load_backup(&self, id: &str) -> Result<Backup> {
        check_id(id)?;
        for ext in ["lpb", "json"] {
            let p = self.backup_dir().join(format!("{id}.{ext}"));
            if p.exists() {
                return self.read_backup(id, &p);
            }
        }
        bail!("backup {id} not found")
    }

    /// Seals the clear-text backups v0.1 left. Returns how many.
    pub fn migrate_backups(&self) -> Result<usize> {
        let mut n = 0;
        for (id, p) in self.backup_files() {
            if p.extension().is_some_and(|x| x == "json") {
                let b = self.read_backup(&id, &p)?;
                self.save_backup(&b)?;
                n += 1;
            }
        }
        Ok(n)
    }

    fn settings(&self) -> Settings {
        read_json(&self.dir.join("settings.json")).unwrap_or_default()
    }

    fn edit_settings(&self, f: impl FnOnce(&mut Settings)) -> Result<()> {
        let _g = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut s = self.settings();
        f(&mut s);
        write_json(&self.dir.join("settings.json"), &s)
    }

    /// The user's answer for a network feature; `None` if never asked.
    pub fn net_choice(&self, id: &str) -> Option<bool> {
        self.settings().net.get(id).copied()
    }

    pub fn set_net_choice(&self, id: &str, enabled: bool) -> Result<()> {
        self.edit_settings(|s| {
            s.net.insert(id.to_string(), enabled);
        })
    }

    pub fn update_channel(&self) -> UpdateChannel {
        self.settings().update_channel
    }

    pub fn set_update_channel(&self, channel: UpdateChannel) -> Result<()> {
        self.edit_settings(|s| s.update_channel = channel)
    }

    /// Projects watched when the app last closed (D19).
    pub fn watched(&self) -> Vec<String> {
        self.settings().watched.into_iter().collect()
    }

    pub fn set_watched(&self, project: &str, on: bool) -> Result<()> {
        check_id(project)?;
        self.edit_settings(|s| {
            if on {
                s.watched.insert(project.to_string());
            } else {
                s.watched.remove(project);
            }
        })
    }

    pub fn watch_notify(&self) -> bool {
        self.settings().watch_notify
    }

    pub fn watch_lang(&self) -> Lang {
        self.settings().watch_lang
    }

    pub fn set_watch_notify(&self, enabled: bool, lang: Option<Lang>) -> Result<()> {
        self.edit_settings(|s| {
            s.watch_notify = enabled;
            if let Some(l) = lang {
                s.watch_lang = l;
            }
        })
    }

    /// Marks `scan` as the project's scan the tray warned about. False when it
    /// already was: the caller does not warn again.
    pub fn mark_tray_warned(&self, project: &str, scan: &str) -> Result<bool> {
        check_id(project)?;
        let mut first = false;
        self.edit_settings(|s| {
            if s.tray_warned.get(project).map(String::as_str) != Some(scan) {
                s.tray_warned.insert(project.to_string(), scan.to_string());
                first = true;
            }
        })?;
        Ok(first)
    }

    pub fn set_watch_lang(&self, lang: Lang) -> Result<()> {
        if self.watch_lang() == lang {
            return Ok(());
        }
        self.edit_settings(|s| s.watch_lang = lang)
    }

    pub fn set_retention(&self, days: u32) -> Result<()> {
        if !(1..=365).contains(&days) {
            bail!("keep backups between 1 and 365 days");
        }
        self.edit_settings(|s| s.backup_days = days)
    }

    /// Deletes backups older than the retention period. One that cannot be
    /// opened (another key, damaged) goes by its file date. Returns how many
    /// were deleted.
    pub fn purge_backups(&self, now: u64) -> Result<usize> {
        let limit = now.saturating_sub(u64::from(self.settings().backup_days) * DAY_MS);
        let mut n = 0;
        for (id, p) in self.backup_files() {
            let created = match self.read_backup(&id, &p) {
                Ok(b) => b.created_at,
                Err(_) => fs::metadata(&p)
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map_or(now, |d| d.as_millis() as u64),
            };
            // One file that cannot be deleted (open elsewhere, permissions)
            // does not keep the others: the next hourly round retries it.
            if created < limit && fs::remove_file(&p).is_ok() {
                n += 1;
            }
        }
        Ok(n)
    }

    pub fn backup_status(&self) -> Result<BackupStatus> {
        let files = self.backup_files();
        let vault = self.vault.status()?;
        Ok(BackupStatus {
            encrypted: true,
            key_store: vault.key_store,
            keychain_error: vault.keychain_error,
            retention_days: self.settings().backup_days,
            history_limit: self.settings().history_limit,
            count: files.len(),
            bytes: files
                .iter()
                .filter_map(|(_, p)| fs::metadata(p).ok())
                .map(|m| m.len())
                .sum(),
        })
    }
}

pub fn project_id(root: &Path) -> String {
    let p = root.display().to_string();
    // Windows and macOS paths are case-insensitive by default.
    if cfg!(any(windows, target_os = "macos")) {
        hash(&[&p.to_lowercase()])
    } else {
        hash(&[&p])
    }
}

/// The folder's name. The example app lives in a numbered temporary folder,
/// which is no name to read.
pub fn project_name(root: &Path) -> String {
    match root.file_name().map(|n| n.to_string_lossy()) {
        Some(n) if n.starts_with("lockpick-example-") => "demo-shop".into(),
        Some(n) => n.into_owned(),
        None => root.display().to_string(),
    }
}

pub fn new_id() -> String {
    use std::sync::atomic::{AtomicU32, Ordering};
    static N: AtomicU32 = AtomicU32::new(0);
    format!(
        "{}-{:04}",
        now_ms(),
        N.fetch_add(1, Ordering::Relaxed) % 10_000
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_cannot_escape() {
        assert!(check_id("1732700000000-0001").is_ok());
        assert!(check_id("../etc").is_err());
        assert!(check_id("a/b").is_err());
        assert!(check_id("").is_err());
        assert!(check_id(&"a".repeat(64)).is_ok());
        assert!(check_id(&"a".repeat(65)).is_err());
        for bad in ["CON", "nul", "COM1", "lpt9", "AUX"] {
            assert!(check_id(bad).is_err(), "{bad}");
        }
        assert!(check_id("COMA").is_ok());
    }

    fn backup(id: &str, at: u64) -> Backup {
        Backup {
            id: id.into(),
            project_id: "p".into(),
            root: "/x".into(),
            rule_id: "LP-SEC-001".into(),
            created_at: at,
            files: vec![BackupFile {
                file: ".env".into(),
                before: Some("OPENAI_API_KEY=sk-proj-secret".into()),
                after_hash: "h".into(),
            }],
            undone: false,
        }
    }

    /// D28: no backup rests in clear text; v0.1 ones are sealed on open.
    /// S6: the history keeps the newest scans per project, as many as the
    /// user picked; the data folder and its files are the user's only.
    #[test]
    fn history_is_capped_and_private() {
        let tmp = tempfile::tempdir().unwrap();
        let project = tmp.path().join("app");
        fs::create_dir(&project).unwrap();
        let store = Store::new(tmp.path().join("data"));
        let report = lockpick_engine::scan(&project, &lockpick_engine::ScanOptions::new()).unwrap();
        let id = project_id(&project);
        store.set_history_limit(10).unwrap();
        assert!(store.set_history_limit(9).is_err());
        assert!(store.set_history_limit(10_001).is_err());
        for i in 0..15u64 {
            let scan = StoredScan {
                id: format!("{}-{i:04}", 1_700_000_000_000 + i),
                project_id: id.clone(),
                scanned_at: 1_700_000_000_000 + i,
                kind: ScanKind::Scan,
                rule_id: None,
                verified: vec![],
                backup_id: None,
                remote: None,
                report: report.clone(),
            };
            store.save_scan(&project, &scan).unwrap();
        }
        let kept = store.history(&id).unwrap();
        assert_eq!(kept.len(), 10);
        assert_eq!(kept[0].scanned_at, 1_700_000_000_014);
        assert_eq!(kept[9].scanned_at, 1_700_000_000_005);
        assert_eq!(store.backup_status().unwrap().history_limit, 10);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(&tmp.path().join("data")), 0o700);
            assert_eq!(mode(&tmp.path().join("data/projects.json")), 0o600);
            assert_eq!(mode(&tmp.path().join("data/history")), 0o700);
        }
    }

    #[test]
    fn backups_are_sealed_and_migrated() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().to_path_buf());
        store.save_backup(&backup("1-0001", now_ms())).unwrap();
        let file = dir.path().join("backups/1-0001.lpb");
        let raw = fs::read(&file).unwrap();
        assert!(!String::from_utf8_lossy(&raw).contains("sk-proj"));
        let back = store.load_backup("1-0001").unwrap();
        assert_eq!(
            back.files[0].before.as_deref(),
            Some("OPENAI_API_KEY=sk-proj-secret")
        );

        // A v0.1 backup in clear text.
        let old = dir.path().join("backups/2-0001.json");
        fs::write(
            &old,
            serde_json::to_vec(&backup("2-0001", now_ms())).unwrap(),
        )
        .unwrap();
        assert!(store.load_backup("2-0001").is_ok());
        assert_eq!(store.migrate_backups().unwrap(), 1);
        assert!(!old.exists());
        assert!(dir.path().join("backups/2-0001.lpb").exists());
        assert_eq!(store.load_backup("2-0001").unwrap().id, "2-0001");

        // A sealed file renamed to another id does not open.
        fs::copy(&file, dir.path().join("backups/3-0001.lpb")).unwrap();
        assert!(store.load_backup("3-0001").is_err());

        let st = store.backup_status().unwrap();
        assert!(st.encrypted);
        assert_eq!(st.key_store, KeyStore::File);
        assert_eq!(st.retention_days, DEFAULT_RETENTION_DAYS);
        assert_eq!(st.count, 3);
    }

    #[test]
    fn old_backups_are_purged() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().to_path_buf());
        let now = 100 * DAY_MS;
        store
            .save_backup(&backup("1-0001", now - 31 * DAY_MS))
            .unwrap();
        store
            .save_backup(&backup("1-0002", now - 29 * DAY_MS))
            .unwrap();
        assert_eq!(store.purge_backups(now).unwrap(), 1);
        assert!(store.load_backup("1-0001").is_err());
        assert!(store.load_backup("1-0002").is_ok());
        store.set_retention(7).unwrap();
        assert_eq!(store.purge_backups(now).unwrap(), 1);
        assert!(store.set_retention(0).is_err());
        assert!(store.set_retention(366).is_err());
        assert_eq!(store.backup_status().unwrap().retention_days, 7);
    }

    #[test]
    fn hash_is_stable() {
        assert_eq!(hash(&["abc"]), hash(&["abc"]));
        assert_ne!(hash(&["ab", "c"]), hash(&["a", "bc"]));
    }

    /// QA 0.3.1: the tray warns once per scan, also after a restart.
    #[test]
    fn tray_warning_is_remembered() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().to_path_buf());
        assert!(store.mark_tray_warned("p1", "s1").unwrap());
        assert!(!store.mark_tray_warned("p1", "s1").unwrap());
        let again = Store::new(dir.path().to_path_buf());
        assert!(!again.mark_tray_warned("p1", "s1").unwrap(), "restart");
        assert!(again.mark_tray_warned("p1", "s2").unwrap(), "a new scan");
        assert!(
            again.mark_tray_warned("p2", "s1").unwrap(),
            "another project"
        );
        assert!(again.mark_tray_warned("../x", "s1").is_err());
    }
}
