// SPDX-License-Identifier: AGPL-3.0-only
//! Folder watcher (D19, ADR 0002 section 3.7): the user turns it on per
//! project; Rust listens to the system's own change notifications for that
//! folder (no polling, so a quiet project costs nothing), waits until the
//! saves settle (500 ms), scans again and says what changed, in the page
//! and, when the window is in the background, with a system notification.
//!
//! - **Only chosen folders.** `watch_start` takes the canonical root that
//!   [`crate::ops::Access::check`] returned; nothing here resolves a path
//!   from the page.
//! - **Only what the scan reads.** Changes in folders the engine skips
//!   (`node_modules`, `.git`, `.lockpick`, ...), in paths a `.lockpickignore`
//!   leaves out and in the `[paths] ignore` globs of `lockpick.toml` never
//!   start a scan. Editing either file reloads the rules and scans again.
//! - **The alert** is every finding of the latest re-scan that the
//!   project's reference scan (the last one the user ran, or the re-check of
//!   a fix or an undo) did not have, minus the rules and paths
//!   `lockpick.toml` turns off. Putting the file back clears it.
//! - **History.** A re-scan whose fingerprints differ from the previous scan
//!   is saved with `kind: "watch"`; one that changes nothing is not.
//! - **No network.** Nothing here connects anywhere.

use crate::error::{localized, AppError, Code};
use crate::store::{self, Store, StoredScan};
use crate::view::{ReportView, ScanKind};
use globset::{Glob, GlobSet, GlobSetBuilder};
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use lockpick_engine::fix;
use lockpick_engine::{
    builtin_rules, scan_with_control, Cancelled, Finding, Lang, ScanControl, Severity, L,
};
use notify::{EventKind, RecursiveMode, Watcher as _};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How long the folder must stay quiet before a re-scan.
pub const DEBOUNCE: Duration = Duration::from_millis(500);
/// A folder that never stays quiet (a build writing files) is still checked
/// this often.
const MAX_WAIT: Duration = Duration::from_millis(2000);
/// A fix transaction in progress (or left by a crash) is waited for this
/// many debounce periods before the re-scan gives up until the next change.
const PENDING_RETRIES: u32 = 10;
/// The alert lists at most this many findings; the count is always exact.
const ALERT_MAX: usize = 50;

/// Folders the engine never reads (`project.rs`, `SKIP_DIRS`), plus Next's
/// build cache. Kept in step by `skipped_dirs_match_the_engine`.
const SKIP_DIRS: &[&str] = &[
    "node_modules",
    ".git",
    "target",
    ".vercel",
    ".netlify",
    ".turbo",
    ".cache",
    "coverage",
    ".venv",
    "venv",
    "__pycache__",
    "bower_components",
    ".pnpm-store",
    ".yarn",
    ".lockpick",
];

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// Waiting for changes.
    Watching,
    /// Scanning again after a change.
    Scanning,
    /// The last re-scan failed; the next change tries again.
    Error,
}

/// One finding of the alert: enough to name it, never its code.
#[derive(Clone, Debug, Serialize)]
pub struct AlertItem {
    pub fingerprint: String,
    pub rule_id: String,
    pub severity: Severity,
    pub title: L,
    pub file: String,
    pub line: usize,
    /// A fix had closed it and the re-check confirmed it: it came back.
    pub regressed: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct WatchState {
    pub project_id: String,
    pub path: String,
    /// When watching started (ms since the epoch).
    pub since: u64,
    /// The newest scan of the project, from the watcher or not.
    pub last_scan_id: Option<String>,
    pub status: Status,
    /// When the folder was last checked (ms since the epoch).
    pub checked_at: Option<u64>,
    /// New findings since the reference scan, worst first (at most 50).
    pub alert: Vec<AlertItem>,
    pub alert_total: usize,
    pub error: Option<AppError>,
}

/// `watch-update` (ADR 0002 section 4): a re-scan changed the findings.
#[derive(Serialize)]
pub struct WatchUpdate {
    pub project_id: String,
    pub scan_id: String,
    pub new: Vec<String>,
    pub gone: Vec<String>,
    pub report: ReportView,
}

#[derive(Clone, Serialize)]
pub struct Regressed {
    pub fingerprint: String,
    pub rule_id: String,
    pub file: String,
    pub line: usize,
}

/// `watch-regressed`: findings a fix had verified as gone are back.
#[derive(Serialize)]
pub struct WatchRegressed {
    pub project_id: String,
    pub scan_id: String,
    pub findings: Vec<Regressed>,
}

/// Findings that just joined the alert, for the system notification.
pub struct Notice {
    pub project_name: String,
    pub items: Vec<AlertItem>,
    /// Total of findings that just joined the alert.
    pub total: usize,
    pub lang: Lang,
}

impl Notice {
    /// Title and body of the notification. Rule id, title, file and line:
    /// never a snippet, so a secret never reaches the notification center.
    pub fn text(&self) -> (String, String) {
        let pt = self.lang == Lang::Pt;
        let back = self.items.iter().any(|i| i.regressed);
        let title = match (back, pt) {
            (true, false) => format!("A fixed hole is back in {}", self.project_name),
            (true, true) => format!("Uma brecha corrigida voltou em {}", self.project_name),
            (false, false) if self.total == 1 => format!("New hole in {}", self.project_name),
            (false, false) => format!("{} new holes in {}", self.total, self.project_name),
            (false, true) if self.total == 1 => format!("Brecha nova em {}", self.project_name),
            (false, true) => format!("{} brechas novas em {}", self.total, self.project_name),
        };
        let first = self
            .items
            .iter()
            .find(|i| i.regressed)
            .or(self.items.first());
        let mut body = first
            .map(|i| {
                format!(
                    "{} · {} · {}:{}",
                    i.rule_id,
                    i.title.get(self.lang),
                    i.file,
                    i.line
                )
            })
            .unwrap_or_default();
        if self.total > 1 {
            body.push_str(&if pt {
                format!(" (e mais {})", self.total - 1)
            } else {
                format!(" (and {} more)", self.total - 1)
            });
        }
        (title, body)
    }
}

/// Where the watcher reports. The app sends events to the page and
/// notifications to the system; tests collect them.
pub trait Sink: Send + Sync + 'static {
    fn state(&self, state: &WatchState);
    fn update(&self, update: &WatchUpdate);
    fn regressed(&self, regressed: &WatchRegressed);
    /// Called only when the user left notifications on.
    fn notify(&self, notice: &Notice);
}

/// What `lockpick.toml` and the `.lockpickignore` files say about which
/// paths and rules count. Read again whenever one of them changes.
#[derive(Default)]
pub struct Filter {
    /// `(folder relative to the root, its .lockpickignore)`.
    ignores: Vec<(PathBuf, Gitignore)>,
    /// `[paths] ignore` of lockpick.toml.
    hidden: Option<GlobSet>,
    /// `[rules] disable` of lockpick.toml.
    disabled: HashSet<String>,
}

/// The two keys of lockpick.toml the watcher uses. The file is validated by
/// the CLI; here an invalid one is ignored as a whole (the scan itself does
/// not read it either).
#[derive(Default, Deserialize)]
struct Config {
    #[serde(default)]
    rules: ConfigRules,
    #[serde(default)]
    paths: ConfigPaths,
}

#[derive(Default, Deserialize)]
struct ConfigRules {
    #[serde(default)]
    disable: Vec<String>,
}

#[derive(Default, Deserialize)]
struct ConfigPaths {
    #[serde(default)]
    ignore: Vec<String>,
}

/// What a change means to the watcher.
#[derive(Debug, PartialEq, Eq)]
pub enum Relevance {
    /// Outside what the scan reads.
    Ignore,
    /// Something the scan reads changed.
    Scan,
    /// lockpick.toml or a .lockpickignore changed: reload, then scan.
    Reload,
}

/// `path` relative to `root`, with `/`, if it is inside it.
fn rel(root: &Path, path: &Path) -> Option<String> {
    let r = path.strip_prefix(root).ok()?;
    let s = r
        .components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/");
    (!s.is_empty()).then_some(s)
}

fn skipped_dir(parts: &[&str]) -> bool {
    parts
        .iter()
        .enumerate()
        .any(|(i, p)| SKIP_DIRS.contains(p) || (*p == "cache" && i > 0 && parts[i - 1] == ".next"))
}

impl Filter {
    /// Reads `lockpick.toml` and every `.lockpickignore` under `root`
    /// (outside the skipped folders, without following links).
    pub fn load(root: &Path) -> Filter {
        let mut f = Filter::default();
        if let Ok(text) = std::fs::read_to_string(root.join("lockpick.toml")) {
            if let Ok(c) = toml::from_str::<Config>(&text) {
                f.disabled = c.rules.disable.into_iter().collect();
                let mut b = GlobSetBuilder::new();
                let mut any = false;
                for g in &c.paths.ignore {
                    if let Ok(g) = Glob::new(g) {
                        b.add(g);
                        any = true;
                    }
                }
                f.hidden = any.then(|| b.build().ok()).flatten();
            }
        }
        let walker = ignore::WalkBuilder::new(root)
            .standard_filters(false)
            .follow_links(false)
            .filter_entry(|e| {
                let name = e.file_name().to_string_lossy();
                let is_dir = e.file_type().is_some_and(|t| t.is_dir());
                !(is_dir && SKIP_DIRS.contains(&name.as_ref()))
            })
            .build();
        for e in walker.flatten() {
            if e.file_name() != ".lockpickignore" || !e.file_type().is_some_and(|t| t.is_file()) {
                continue;
            }
            let Some(dir) = e.path().parent() else {
                continue;
            };
            let mut b = GitignoreBuilder::new(dir);
            if b.add(e.path()).is_some() {
                continue;
            }
            if let (Ok(gi), Ok(d)) = (b.build(), dir.strip_prefix(root)) {
                f.ignores.push((d.to_path_buf(), gi));
            }
        }
        f
    }

    /// What a change at `path` (absolute, under `root`) means.
    pub fn relevance(&self, root: &Path, path: &Path) -> Relevance {
        let Some(rel) = rel(root, path) else {
            return Relevance::Ignore;
        };
        let parts: Vec<&str> = rel.split('/').collect();
        if skipped_dir(&parts) {
            return Relevance::Ignore;
        }
        let name = parts.last().copied().unwrap_or("");
        if rel == "lockpick.toml" || name == ".lockpickignore" {
            return Relevance::Reload;
        }
        if self.ignored(&rel) {
            return Relevance::Ignore;
        }
        if self.hidden.as_ref().is_some_and(|g| g.is_match(&rel)) {
            return Relevance::Ignore;
        }
        Relevance::Scan
    }

    /// Left out by a `.lockpickignore` (the file or a folder above it).
    fn ignored(&self, rel: &str) -> bool {
        let rel = Path::new(rel);
        self.ignores.iter().any(|(dir, gi)| {
            rel.strip_prefix(dir).is_ok_and(|sub| {
                !sub.as_os_str().is_empty()
                    && gi.matched_path_or_any_parents(sub, false).is_ignore()
            })
        })
    }

    /// The finding does not count for the alert: its rule is disabled or its
    /// file hidden by lockpick.toml.
    pub fn hides(&self, f: &Finding) -> bool {
        self.disabled.contains(&f.rule_id)
            || self.hidden.as_ref().is_some_and(|g| g.is_match(&f.file))
    }
}

/// What a project's alert is measured against.
#[derive(Default)]
struct Reference {
    /// Findings of the reference scan.
    fingerprints: HashSet<String>,
    /// Findings a fix closed and the re-check confirmed.
    verified: HashSet<String>,
    /// Findings of the newest saved scan (any kind).
    last: Option<HashSet<String>>,
    last_scan_id: Option<String>,
}

/// The latest scan the user ran (not the watcher) and the fixes it saw.
fn reference(store: &Store, project_id: &str) -> Reference {
    let mut r = Reference::default();
    let entry = store.projects().into_iter().find(|p| p.id == project_id);
    let Some(entry) = entry else {
        return r;
    };
    let fps = |s: &StoredScan| -> HashSet<String> {
        s.report
            .findings
            .iter()
            .map(|f| f.fingerprint.clone())
            .collect()
    };
    let Ok(latest) = store.load_scan(project_id, &entry.last_scan_id) else {
        return r;
    };
    r.last = Some(fps(&latest));
    r.last_scan_id = Some(latest.id.clone());
    let history = store.history(project_id).unwrap_or_default();
    // Only fixes still in force count: an undo puts the findings back.
    for s in &history {
        if s.kind == ScanKind::Fix && s.verified > 0 {
            if let Ok(full) = store.load_scan(project_id, &s.id) {
                r.verified.extend(full.verified);
            }
        }
    }
    if latest.kind != ScanKind::Watch {
        r.fingerprints = fps(&latest);
        return r;
    }
    match history.iter().find(|s| s.kind != ScanKind::Watch) {
        Some(s) => {
            if let Ok(full) = store.load_scan(project_id, &s.id) {
                r.fingerprints = fps(&full);
            }
        }
        None => r.fingerprints = fps(&latest),
    }
    r
}

enum Msg {
    Changed(Vec<PathBuf>),
    /// Check now, as if something changed (watch start).
    Check,
    Stop,
}

/// One watched project.
struct Shared {
    root: PathBuf,
    project_id: String,
    state: Mutex<WatchState>,
    reference: Mutex<Reference>,
    filter: Mutex<Filter>,
    stopped: Arc<AtomicBool>,
    /// The system watch. `stop` drops it at once, so the folder is not held
    /// open (on Windows, a watched folder cannot be deleted) while the
    /// thread finishes a scan.
    watcher: Mutex<Option<notify::RecommendedWatcher>>,
}

struct Running {
    shared: Arc<Shared>,
    tx: Sender<Msg>,
}

/// Settings every watcher reads at the moment it reports.
struct Prefs {
    notify: AtomicBool,
    lang: Mutex<Lang>,
}

/// All watched projects.
pub struct Watchers {
    store: Arc<Store>,
    sink: Arc<dyn Sink>,
    /// Scan cache (C6), private to the app: unchanged files are not
    /// scanned again.
    cache_dir: Option<PathBuf>,
    debounce: Duration,
    running: Mutex<HashMap<String, Running>>,
    prefs: Arc<Prefs>,
}

/// Windows (ReadDirectoryChangesW) and macOS (FSEvents) watch a whole tree
/// with one handle. Linux (inotify) needs one watch per folder, so there
/// only the folders the scan reads are watched, one by one.
const RECURSIVE: bool = cfg!(any(windows, target_os = "macos"));

impl Watchers {
    pub fn new(store: Arc<Store>, sink: Arc<dyn Sink>, cache_dir: Option<PathBuf>) -> Self {
        let notify = store.watch_notify();
        let lang = store.watch_lang();
        Watchers {
            store,
            sink,
            cache_dir,
            debounce: DEBOUNCE,
            running: Mutex::new(HashMap::new()),
            prefs: Arc::new(Prefs {
                notify: AtomicBool::new(notify),
                lang: Mutex::new(lang),
            }),
        }
    }

    /// Starts watching `root`, the canonical folder `Access::check` gave.
    /// Watching an already watched project returns its state.
    pub fn start(&self, root: &Path) -> anyhow::Result<WatchState> {
        let project_id = store::project_id(root);
        if let Some(r) = lock(&self.running).get(&project_id) {
            return Ok(lock(&r.shared.state).clone());
        }
        let reference = reference(&self.store, &project_id);
        let shared = Arc::new(Shared {
            root: root.to_path_buf(),
            project_id: project_id.clone(),
            state: Mutex::new(WatchState {
                project_id: project_id.clone(),
                path: root.display().to_string(),
                since: store::now_ms(),
                last_scan_id: reference.last_scan_id.clone(),
                status: Status::Watching,
                checked_at: None,
                alert: vec![],
                alert_total: 0,
                error: None,
            }),
            reference: Mutex::new(reference),
            filter: Mutex::new(Filter::load(root)),
            stopped: Arc::new(AtomicBool::new(false)),
            watcher: Mutex::new(None),
        });
        let (tx, rx) = mpsc::channel();
        let events = tx.clone();
        let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
            if let Ok(e) = res {
                if !matches!(e.kind, EventKind::Access(_)) && !e.paths.is_empty() {
                    let _ = events.send(Msg::Changed(e.paths));
                }
            }
        })
        .map_err(watch_error)?;
        if RECURSIVE {
            watcher
                .watch(root, RecursiveMode::Recursive)
                .map_err(watch_error)?;
        } else {
            add_tree(&mut watcher, &lock(&shared.filter), root, root)?;
        }
        *lock(&shared.watcher) = Some(watcher);
        let job = Job {
            shared: shared.clone(),
            store: self.store.clone(),
            sink: self.sink.clone(),
            prefs: self.prefs.clone(),
            cache_dir: self.cache_dir.clone(),
            debounce: self.debounce,
        };
        let state = lock(&shared.state).clone();
        let mut running = lock(&self.running);
        // Two starts of the same project at once: the first one stays.
        if let Some(r) = running.get(&project_id) {
            return Ok(lock(&r.shared.state).clone());
        }
        let _ = tx.send(Msg::Check);
        std::thread::Builder::new()
            .name(format!("lockpick-watch-{project_id}"))
            .spawn(move || job.run(rx))?;
        running.insert(project_id, Running { shared, tx });
        drop(running);
        self.sink.state(&state);
        Ok(state)
    }

    /// Stops watching a project. Not watched: nothing to do.
    pub fn stop(&self, project_id: &str) -> bool {
        let Some(r) = lock(&self.running).remove(project_id) else {
            return false;
        };
        r.shared.stopped.store(true, Ordering::SeqCst);
        drop(lock(&r.shared.watcher).take());
        let _ = r.tx.send(Msg::Stop);
        true
    }

    /// The project watched at this path (as `WatchState::path` has it).
    pub fn project_at(&self, path: &str) -> Option<String> {
        lock(&self.running)
            .values()
            .find(|r| lock(&r.shared.state).path == path.trim())
            .map(|r| r.shared.project_id.clone())
    }

    pub fn list(&self) -> Vec<WatchState> {
        let mut v: Vec<WatchState> = lock(&self.running)
            .values()
            .map(|r| lock(&r.shared.state).clone())
            .collect();
        v.sort_by_key(|s| s.since);
        v
    }

    pub fn set_notify(&self, enabled: bool) {
        self.prefs.notify.store(enabled, Ordering::SeqCst);
    }

    pub fn notify_enabled(&self) -> bool {
        self.prefs.notify.load(Ordering::SeqCst)
    }

    pub fn set_lang(&self, lang: Lang) {
        *lock(&self.prefs.lang) = lang;
    }

    /// The user scanned, fixed or undid: that scan is the new reference and
    /// the alert starts over.
    pub fn rebase(
        &self,
        project_id: &str,
        scan_id: &str,
        findings: &[String],
        verified: &[String],
    ) {
        let running = lock(&self.running);
        let Some(r) = running.get(project_id) else {
            return;
        };
        let fps: HashSet<String> = findings.iter().cloned().collect();
        {
            let mut reference = lock(&r.shared.reference);
            reference.fingerprints = fps.clone();
            reference.verified.extend(verified.iter().cloned());
            reference.last = Some(fps);
            reference.last_scan_id = Some(scan_id.to_string());
        }
        let state = {
            let mut s = lock(&r.shared.state);
            s.alert.clear();
            s.alert_total = 0;
            s.last_scan_id = Some(scan_id.to_string());
            s.error = None;
            s.clone()
        };
        drop(running);
        self.sink.state(&state);
    }
}

impl Drop for Watchers {
    fn drop(&mut self) {
        let ids: Vec<String> = lock(&self.running).keys().cloned().collect();
        for id in ids {
            self.stop(&id);
        }
    }
}

fn watch_error(e: notify::Error) -> anyhow::Error {
    let too_many = matches!(e.kind, notify::ErrorKind::MaxFilesWatch);
    if too_many {
        localized(
            Code::Other,
            "The system limit of watched folders was reached. Add big folders to .lockpickignore, or raise fs.inotify.max_user_watches.",
            "O limite de pastas vigiadas do sistema acabou. Coloque pastas grandes no .lockpickignore ou aumente fs.inotify.max_user_watches.",
        )
    } else {
        localized(
            Code::Other,
            format!("Could not watch this folder: {e}"),
            format!("Não foi possível vigiar esta pasta: {e}"),
        )
    }
}

/// Linux: watches `dir` and every folder under it that the scan reads.
fn add_tree(
    watcher: &mut impl notify::Watcher,
    filter: &Filter,
    root: &Path,
    dir: &Path,
) -> anyhow::Result<()> {
    let walker = ignore::WalkBuilder::new(dir)
        .standard_filters(false)
        .follow_links(false)
        .filter_entry({
            let root = root.to_path_buf();
            move |e| {
                let is_dir = e.file_type().is_some_and(|t| t.is_dir());
                is_dir
                    && rel(&root, e.path()).is_none_or(|r| {
                        let parts: Vec<&str> = r.split('/').collect();
                        !skipped_dir(&parts)
                    })
            }
        })
        .build();
    for e in walker.flatten() {
        if e.path() != root && filter.relevance(root, e.path()) == Relevance::Ignore {
            continue;
        }
        watcher
            .watch(e.path(), RecursiveMode::NonRecursive)
            .map_err(watch_error)?;
    }
    Ok(())
}

/// The thread of one watched project.
struct Job {
    shared: Arc<Shared>,
    store: Arc<Store>,
    sink: Arc<dyn Sink>,
    prefs: Arc<Prefs>,
    cache_dir: Option<PathBuf>,
    debounce: Duration,
}

impl Job {
    fn stopped(&self) -> bool {
        self.shared.stopped.load(Ordering::SeqCst)
    }

    /// Whether the changed paths matter, reloading the filter if needed.
    /// New folders are collected for Linux, where each needs its own watch.
    fn relevant(&self, paths: &[PathBuf], new_dirs: &mut Vec<PathBuf>) -> bool {
        let root = &self.shared.root;
        let mut any = false;
        for p in paths {
            let r = lock(&self.shared.filter).relevance(root, p);
            match r {
                Relevance::Ignore => {}
                Relevance::Reload => {
                    *lock(&self.shared.filter) = Filter::load(root);
                    any = true;
                }
                Relevance::Scan => {
                    if !RECURSIVE && p.is_dir() {
                        new_dirs.push(p.clone());
                    }
                    any = true;
                }
            }
        }
        any
    }

    fn run(self, rx: Receiver<Msg>) {
        let mut new_dirs = Vec::new();
        loop {
            // Idle: blocked here until something changes.
            let mut dirty = match rx.recv() {
                Ok(Msg::Changed(paths)) => self.relevant(&paths, &mut new_dirs),
                Ok(Msg::Check) => true,
                Ok(Msg::Stop) | Err(_) => return,
            };
            let mut tries = 0;
            while dirty {
                let started = Instant::now();
                let mut deadline = started + self.debounce;
                loop {
                    let now = Instant::now();
                    if now >= deadline {
                        break;
                    }
                    match rx.recv_timeout(deadline - now) {
                        Ok(Msg::Changed(paths)) => {
                            if self.relevant(&paths, &mut new_dirs) {
                                deadline = (Instant::now() + self.debounce).min(started + MAX_WAIT);
                            }
                        }
                        Ok(Msg::Check) | Err(RecvTimeoutError::Timeout) => {}
                        Ok(Msg::Stop) | Err(RecvTimeoutError::Disconnected) => return,
                    }
                }
                if self.stopped() {
                    return;
                }
                // Linux: folders created since need their own watch.
                for d in new_dirs.drain(..) {
                    let filter = lock(&self.shared.filter);
                    if let Some(w) = lock(&self.shared.watcher).as_mut() {
                        let _ = add_tree(w, &filter, &self.shared.root, &d);
                    }
                }
                // A fix is being written: wait for it to finish.
                if !fix::pending(&self.shared.root, &self.store.journals())
                    .unwrap_or_default()
                    .is_empty()
                {
                    tries += 1;
                    dirty = tries <= PENDING_RETRIES;
                    continue;
                }
                self.rescan();
                dirty = false;
            }
        }
    }

    fn set(&self, f: impl FnOnce(&mut WatchState)) {
        let state = {
            let mut s = lock(&self.shared.state);
            f(&mut s);
            s.clone()
        };
        if !self.stopped() {
            self.sink.state(&state);
        }
    }

    fn rescan(&self) {
        self.set(|s| s.status = Status::Scanning);
        let control = ScanControl {
            cache_dir: self.cache_dir.clone(),
            cancel: Some(self.shared.stopped.clone()),
        };
        let root = &self.shared.root;
        let report = scan_with_control(
            builtin_rules(),
            root,
            &crate::advisories::scan_options(),
            &control,
            &|_| {},
        );
        let mut report = match report {
            Ok(r) => r,
            Err(e) if e.is::<Cancelled>() => return,
            Err(e) => {
                let e = AppError::from(e);
                self.set(|s| {
                    s.status = Status::Error;
                    s.checked_at = Some(store::now_ms());
                    s.error = Some(e);
                });
                return;
            }
        };
        if self.stopped() {
            return;
        }
        report.root = root.display().to_string();
        let now: HashSet<String> = report
            .findings
            .iter()
            .map(|f| f.fingerprint.clone())
            .collect();
        let (alert, total, previous) = {
            let r = lock(&self.shared.reference);
            let (alert, total) = alert_of(
                &report.findings,
                &r.fingerprints,
                &r.verified,
                &lock(&self.shared.filter),
            );
            (alert, total, r.last.clone())
        };
        // A re-scan that changed the findings goes to the history.
        let mut saved = None;
        if previous.as_ref() != Some(&now) {
            let s = StoredScan {
                id: store::new_id(),
                project_id: self.shared.project_id.clone(),
                scanned_at: store::now_ms(),
                kind: ScanKind::Watch,
                rule_id: None,
                verified: vec![],
                backup_id: None,
                remote: crate::remote::of(root).map(|r| r.full_name),
                report,
            };
            if let Err(e) = self.store.save_scan(root, &s) {
                let e = AppError::from(e);
                self.set(|st| {
                    st.status = Status::Error;
                    st.checked_at = Some(store::now_ms());
                    st.error = Some(e);
                });
                return;
            }
            {
                let mut r = lock(&self.shared.reference);
                r.last = Some(now.clone());
                r.last_scan_id = Some(s.id.clone());
            }
            let previous = previous.unwrap_or_default();
            let mut new: Vec<String> = now.difference(&previous).cloned().collect();
            let mut gone: Vec<String> = previous.difference(&now).cloned().collect();
            new.sort();
            gone.sort();
            self.sink.update(&WatchUpdate {
                project_id: self.shared.project_id.clone(),
                scan_id: s.id.clone(),
                new,
                gone,
                report: crate::ops::to_view(&s, root),
            });
            saved = Some(s.id);
        }
        // Findings that just joined the alert are announced before the new
        // state, so whoever reads the state has already seen them.
        let joined: Vec<AlertItem> = {
            let st = lock(&self.shared.state);
            let before: HashSet<&str> = st.alert.iter().map(|a| a.fingerprint.as_str()).collect();
            alert
                .iter()
                .filter(|a| !before.contains(a.fingerprint.as_str()))
                .cloned()
                .collect()
        };
        if !joined.is_empty() && !self.stopped() {
            self.announce(saved.as_deref(), &joined);
        }
        self.set(|st| {
            st.status = Status::Watching;
            st.checked_at = Some(store::now_ms());
            st.error = None;
            if let Some(id) = saved {
                st.last_scan_id = Some(id);
            }
            st.alert = alert;
            st.alert_total = total;
        });
    }

    fn announce(&self, scan_id: Option<&str>, joined: &[AlertItem]) {
        let back: Vec<Regressed> = joined
            .iter()
            .filter(|a| a.regressed)
            .map(|a| Regressed {
                fingerprint: a.fingerprint.clone(),
                rule_id: a.rule_id.clone(),
                file: a.file.clone(),
                line: a.line,
            })
            .collect();
        if !back.is_empty() {
            self.sink.regressed(&WatchRegressed {
                project_id: self.shared.project_id.clone(),
                scan_id: scan_id.unwrap_or_default().to_string(),
                findings: back,
            });
        }
        if self.prefs.notify.load(Ordering::SeqCst) {
            self.sink.notify(&Notice {
                project_name: store::project_name(&self.shared.root),
                total: joined.len(),
                items: joined.to_vec(),
                lang: *lock(&self.prefs.lang),
            });
        }
    }
}

/// The findings of `report` the reference scan did not have, worst first,
/// at most [`ALERT_MAX`], and how many there are in all.
fn alert_of(
    findings: &[Finding],
    reference: &HashSet<String>,
    verified: &HashSet<String>,
    filter: &Filter,
) -> (Vec<AlertItem>, usize) {
    let rules = builtin_rules();
    let mut items: Vec<AlertItem> = findings
        .iter()
        .filter(|f| !reference.contains(&f.fingerprint) && !filter.hides(f))
        .map(|f| AlertItem {
            fingerprint: f.fingerprint.clone(),
            rule_id: f.rule_id.clone(),
            severity: f.severity,
            title: rules
                .get(&f.rule_id)
                .map(|r| r.rule.title.clone())
                .unwrap_or_else(|| L::new(f.rule_id.clone(), f.rule_id.clone())),
            file: f.file.clone(),
            line: f.line,
            regressed: verified.contains(&f.fingerprint),
        })
        .collect();
    items.sort_by(|a, b| {
        b.regressed
            .cmp(&a.regressed)
            .then(b.severity.cmp(&a.severity))
            .then_with(|| a.file.cmp(&b.file))
            .then(a.line.cmp(&b.line))
    });
    let total = items.len();
    items.truncate(ALERT_MAX);
    (items, total)
}

#[cfg(test)]
mod tests;
