// SPDX-License-Identifier: AGPL-3.0-only
//! Lockpick desktop: the same engine as the CLI, behind the commands of
//! ADR 0002. Scans and fixes run on this machine; the only connections the
//! app can make are the update check and "Update base" (`advisories`),
//! through `net`, each when the user turns it on (D26). The folder watcher
//! (D19, `watch`) is local too.

mod advisories;
mod ask;
mod browser;
pub mod confirm;
mod error;
mod freshness;
mod github;
mod leak;
mod net;
mod ops;
mod pull;
mod remote;
mod store;
mod tray;
mod update;
mod vault;
mod view;
mod watch;

use crate::advisories::{DbStatus, DbUpdate};
use crate::confirm::{Confirmer, Question};
use crate::error::{cancelled, localized, AppError, Code};
use crate::net::{FeatureId, Net, NetFeature};
use crate::ops::{Access, FixAllPreview, FixPreview, FixResult, FolderInfo, Loaded};
use crate::store::{BackupStatus, ForgetResult, ProjectEntry, ScanSummary, Store, UpdateChannel};
use crate::update::{UpdateInfo, UpdateProgress, Updates};
use crate::vault::{KeyStore, Vault};
use crate::view::ReportView;
use crate::watch::{Notice, WatchRegressed, WatchState, WatchUpdate, Watchers};
use lockpick_engine::fix::{FixProgress, Recovered};
use lockpick_engine::{builtin_rules, Lang, Progress};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::ipc::{Channel, JavaScriptChannelId};
use tauri::{
    AppHandle, DragDropEvent, Emitter, Manager, Runtime, State, Webview, WebviewEvent,
    WebviewWindow,
};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_notification::NotificationExt;

type Res<T> = Result<T, AppError>;
type Db<'a> = State<'a, Arc<Store>>;
type Granted<'a> = State<'a, Arc<Access>>;
type Network<'a> = State<'a, Arc<Net>>;
type Watching<'a> = State<'a, Arc<Watchers>>;
type Hub<'a> = State<'a, github::Shared>;
type Leaks<'a> = State<'a, Arc<leak::Seen>>;
type Asker<'a> = State<'a, Confirmer>;

/// Asks the user in a system dialog (see `confirm`), off the UI thread.
async fn ask(confirmer: &Confirmer, q: Question, lang: Lang) -> bool {
    let c = confirmer.0.clone();
    tauri::async_runtime::spawn_blocking(move || c.ask(&q, lang))
        .await
        .unwrap_or(false)
}

/// Turning on a network feature is the user's call, asked by Rust (S6): a
/// switch that is already on is not asked about again.
async fn confirm_network(
    confirmer: &Confirmer,
    net: &Net,
    store: &Store,
    id: FeatureId,
) -> Res<()> {
    if net.enabled(id) {
        return Ok(());
    }
    let hosts: Vec<String> = id.hosts().iter().map(|h| h.to_string()).collect();
    if ask(
        confirmer,
        confirm::network_on(&id.title(), &hosts),
        store.watch_lang(),
    )
    .await
    {
        return Ok(());
    }
    Err(AppError::from(localized(
        Code::Cancelled,
        "Not turned on: nothing connected.",
        "Não foi ligado: nada conectou.",
    )))
}

/// Runs blocking work (scans, disk) off the UI thread.
async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> anyhow::Result<T> + Send + 'static,
) -> Res<T> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| AppError::from(anyhow::anyhow!("{e}")))?
        .map_err(AppError::from)
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The scan in progress, so `cancel_scan` can stop waiting for it.
#[derive(Default)]
struct Scans {
    current: Mutex<Option<Arc<Cancel>>>,
}

#[derive(Default)]
struct Cancel {
    flag: AtomicBool,
    notify: tokio::sync::Notify,
}

/// Window start-up (D29) and folders the app was opened with (D24), held
/// until the page says it can listen.
struct Startup {
    started: Instant,
    ready: AtomicBool,
    queued: Mutex<Vec<FolderInfo>>,
}

/// When the process started, as close to `main` as the library gets.
static STARTED: OnceLock<Instant> = OnceLock::new();

#[tauri::command]
async fn pick_folder<R: Runtime>(
    app: AppHandle<R>,
    db: Db<'_>,
    access: Granted<'_>,
) -> Res<Option<FolderInfo>> {
    let (store, access) = (db.inner().clone(), access.inner().clone());
    blocking(move || {
        let Some(picked) = app.dialog().file().blocking_pick_folder() else {
            return Ok(None);
        };
        let path = picked.into_path()?;
        let root = access.grant(&path).unwrap_or(path);
        ops::folder_info(&store, &root, false).map(Some)
    })
    .await
}

#[tauri::command]
async fn inspect_folder(db: Db<'_>, access: Granted<'_>, path: String) -> Res<FolderInfo> {
    let (store, access) = (db.inner().clone(), access.inner().clone());
    blocking(move || {
        let root = access.check(&store, &path)?;
        ops::folder_info(&store, &root, access.is_example(&root))
    })
    .await
}

#[tauri::command]
async fn open_example(db: Db<'_>, access: Granted<'_>) -> Res<FolderInfo> {
    let (store, access) = (db.inner().clone(), access.inner().clone());
    blocking(move || ops::open_example(&store, &access)).await
}

/// The scan the user just ran (or the re-check of a fix or an undo) is the
/// new reference of the project's watcher, if it is watched (D19).
fn rebase(watchers: &Watchers, view: &ReportView, verified: &[String]) {
    let findings: Vec<String> = view
        .findings
        .iter()
        .map(|f| f.fingerprint.clone())
        .collect();
    watchers.rebase(&view.project_id, &view.scan_id, &findings, verified);
}

#[tauri::command]
async fn scan_project(
    db: Db<'_>,
    access: Granted<'_>,
    scans: State<'_, Scans>,
    watchers: Watching<'_>,
    path: String,
    on_progress: Channel<Progress>,
) -> Res<ReportView> {
    let (store, access) = (db.inner().clone(), access.inner().clone());
    let cancel = Arc::new(Cancel::default());
    *lock(&scans.current) = Some(cancel.clone());
    let flag = cancel.clone();
    let work = blocking(move || {
        let root = access.check(&store, &path)?;
        let stopped = || flag.flag.load(Ordering::Relaxed);
        ops::scan(
            &store,
            &root,
            &|p| {
                if !stopped() {
                    let _ = on_progress.send(p);
                }
            },
            &stopped,
        )
    });
    // The engine cannot stop halfway yet: a cancelled scan answers now and
    // finishes in the background without saving anything.
    let out = tokio::select! {
        r = work => r,
        _ = cancel.notify.notified() => Err(AppError::from(cancelled())),
    };
    let mut current = lock(&scans.current);
    if current.as_ref().is_some_and(|c| Arc::ptr_eq(c, &cancel)) {
        *current = None;
    }
    drop(current);
    if let Ok(view) = &out {
        rebase(&watchers, view, &[]);
    }
    out
}

#[tauri::command]
fn cancel_scan(scans: State<'_, Scans>) {
    if let Some(c) = lock(&scans.current).take() {
        c.flag.store(true, Ordering::Relaxed);
        c.notify.notify_one();
    }
}

#[tauri::command]
fn list_projects(db: Db<'_>) -> Vec<ProjectEntry> {
    db.projects()
}

#[tauri::command]
async fn list_history(
    db: Db<'_>,
    project_id: String,
    limit: Option<usize>,
    before: Option<u64>,
) -> Res<Vec<ScanSummary>> {
    let store = db.inner().clone();
    blocking(move || {
        let all = store.history(&project_id)?;
        Ok(all
            .into_iter()
            .filter(|s| before.is_none_or(|b| s.scanned_at < b))
            .take(limit.unwrap_or(usize::MAX))
            .collect())
    })
    .await
}

#[tauri::command]
async fn load_scan(db: Db<'_>, project_id: String, scan_id: String) -> Res<Loaded> {
    let store = db.inner().clone();
    blocking(move || ops::load(&store, &project_id, &scan_id)).await
}

#[tauri::command]
async fn forget_project(
    db: Db<'_>,
    watchers: Watching<'_>,
    project_id: String,
) -> Res<ForgetResult> {
    let (store, watchers) = (db.inner().clone(), watchers.inner().clone());
    blocking(move || {
        let r = store.forget(&project_id)?;
        watchers.stop(&project_id);
        store.set_watched(&project_id, false)?;
        Ok(r)
    })
    .await
}

#[tauri::command]
async fn fix_preview(
    db: Db<'_>,
    access: Granted<'_>,
    path: String,
    rule_id: String,
) -> Res<FixPreview> {
    let (store, access) = (db.inner().clone(), access.inner().clone());
    blocking(move || {
        let root = access.check(&store, &path)?;
        ops::preview(&root, &rule_id)
    })
    .await
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn fix_apply<R: Runtime>(
    webview: Webview<R>,
    db: Db<'_>,
    access: Granted<'_>,
    watchers: Watching<'_>,
    path: String,
    rule_id: String,
    token: String,
    on_progress: Option<JavaScriptChannelId>,
) -> Res<FixResult> {
    let (store, access) = (db.inner().clone(), access.inner().clone());
    let channel: Option<Channel<FixProgress>> = on_progress.map(|c| c.channel_on(webview));
    let res = blocking(move || {
        let root = access.check(&store, &path)?;
        ops::apply(&store, &root, &rule_id, &token, &|p| {
            if let Some(c) = &channel {
                let _ = c.send(p);
            }
        })
    })
    .await?;
    rebase(&watchers, &res.report, &res.verified);
    Ok(res)
}

/// "Fix all" (DK3): `rules` are the ones the user kept, none for every
/// rule with an automatic fix.
#[tauri::command]
async fn fix_all_preview(
    db: Db<'_>,
    access: Granted<'_>,
    path: String,
    rules: Option<Vec<String>>,
) -> Res<FixAllPreview> {
    let (store, access) = (db.inner().clone(), access.inner().clone());
    blocking(move || {
        let root = access.check(&store, &path)?;
        ops::preview_all(&root, rules)
    })
    .await
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn fix_all_apply<R: Runtime>(
    webview: Webview<R>,
    db: Db<'_>,
    access: Granted<'_>,
    watchers: Watching<'_>,
    path: String,
    rules: Option<Vec<String>>,
    token: String,
    on_progress: Option<JavaScriptChannelId>,
) -> Res<FixResult> {
    let (store, access) = (db.inner().clone(), access.inner().clone());
    let channel: Option<Channel<FixProgress>> = on_progress.map(|c| c.channel_on(webview));
    let res = blocking(move || {
        let root = access.check(&store, &path)?;
        ops::apply_all(&store, &root, rules, &token, &|p| {
            if let Some(c) = &channel {
                let _ = c.send(p);
            }
        })
    })
    .await?;
    rebase(&watchers, &res.report, &res.verified);
    Ok(res)
}

/// GitHub (DK4): connected or not, and as whom. No network.
#[tauri::command]
async fn github_status(gh: Hub<'_>, net: Network<'_>) -> Res<github::GithubStatus> {
    let (gh, net) = (gh.inner().clone(), net.inner().clone());
    blocking(move || Ok(gh.status(&net))).await
}

/// Starts the device flow: the code the user types on github.com. Turns
/// the `github` switch on (the user asked to connect).
#[tauri::command]
async fn github_connect(
    gh: Hub<'_>,
    net: Network<'_>,
    db: Db<'_>,
    confirmer: Asker<'_>,
) -> Res<github::DeviceCode> {
    confirm_network(&confirmer, &net, &db, FeatureId::Github).await?;
    Ok(gh.start(&net).await?)
}

/// Waits for the user to enter the code, then keeps the token in the
/// keychain. Ends with `cancelled` on `github_cancel`.
#[tauri::command]
async fn github_wait(gh: Hub<'_>, net: Network<'_>) -> Res<github::GithubStatus> {
    Ok(gh.wait(&net).await?)
}

#[tauri::command]
fn github_cancel(gh: Hub<'_>) {
    gh.cancel();
}

#[tauri::command]
async fn github_disconnect(gh: Hub<'_>, net: Network<'_>) -> Res<github::GithubStatus> {
    let (gh, net) = (gh.inner().clone(), net.inner().clone());
    blocking(move || gh.disconnect(&net)).await
}

#[tauri::command]
async fn github_repos(gh: Hub<'_>, net: Network<'_>) -> Res<github::RepoList> {
    Ok(gh.repos(&net).await?)
}

/// DK5: downloads the newest commit of a repository's default branch into
/// a temporary folder of the app's (no git: its tarball, unpacked by hand)
/// and grants that folder, for `scan_project`. `full_name` is `owner/name`
/// or the repository's github.com address; a public one needs no
/// connection.
#[tauri::command]
async fn github_fetch(
    gh: Hub<'_>,
    net: Network<'_>,
    db: Db<'_>,
    access: Granted<'_>,
    full_name: String,
) -> Res<FolderInfo> {
    let full_name = remote::parse_repo(&full_name).ok_or_else(remote::not_a_repo)?;
    let (root, _) = remote::fetch(&gh, &net, &full_name).await?;
    access.grant_remote(root.clone());
    let store = db.inner().clone();
    blocking(move || ops::folder_info(&store, &root, false)).await
}

/// Opens one of GitHub's pages, by name: `device`, `install`,
/// `authorizations`, or `pull` with the repository and the number.
#[tauri::command]
async fn github_open(page: String, repo: Option<String>, number: Option<u64>) -> Res<()> {
    blocking(move || browser::open(&github::page(&page, repo.as_deref(), number)?)).await
}

/// DK6: the "Fix all" plan the user reviewed on a downloaded repository,
/// checked like `fix_all_apply` (same rules, same `token`, no conflict, the
/// re-scan passed), opened as a pull request on GitHub instead of written
/// to the folder.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn github_open_pr(
    gh: Hub<'_>,
    net: Network<'_>,
    db: Db<'_>,
    access: Granted<'_>,
    path: String,
    rules: Option<Vec<String>>,
    token: String,
    lang: Lang,
) -> Res<pull::PullResult> {
    let (store, access) = (db.inner().clone(), access.inner().clone());
    let (all, info) = blocking(move || {
        let root = access.check(&store, &path)?;
        let info = remote::of(&root).ok_or_else(|| {
            error::localized(
                error::Code::Other,
                "This project is not a repository downloaded from GitHub in this session. Scan it from the GitHub screen first.",
                "Este projeto não é um repositório baixado do GitHub nesta sessão. Varra pela tela do GitHub primeiro.",
            )
        })?;
        Ok((ops::reviewed_plan(&root, rules, &token)?, info))
    })
    .await?;
    Ok(pull::open(&gh, &net, &info, &all, lang).await?)
}

/// Leaked key assistant (DK10): is the value of the finding `fingerprint`
/// still in the project's files and git history? The value stays in Rust.
#[tauri::command]
async fn leak_check(
    db: Db<'_>,
    access: Granted<'_>,
    seen: Leaks<'_>,
    path: String,
    fingerprint: String,
) -> Res<leak::LeakCheck> {
    let (store, access, seen) = (
        db.inner().clone(),
        access.inner().clone(),
        seen.inner().clone(),
    );
    blocking(move || {
        let root = access.check(&store, &path)?;
        ops::leak_check(&root, &seen, &fingerprint)
    })
    .await
}

/// Opens a provider's key page (DK10) in the system browser: only the URLs
/// of leak/providers.json, named by provider id.
#[tauri::command]
async fn open_provider(id: String) -> Res<()> {
    blocking(move || leak::open(&id)).await
}

#[tauri::command]
async fn fix_undo(
    db: Db<'_>,
    access: Granted<'_>,
    watchers: Watching<'_>,
    backup_id: String,
) -> Res<ReportView> {
    let (store, access) = (db.inner().clone(), access.inner().clone());
    let view = blocking(move || ops::undo(&store, &access, &backup_id)).await?;
    rebase(&watchers, &view, &[]);
    Ok(view)
}

/// Starts watching a chosen folder (D19). The choice is kept: the project
/// is watched again the next time the app opens.
#[tauri::command]
async fn watch_start(
    db: Db<'_>,
    access: Granted<'_>,
    watchers: Watching<'_>,
    path: String,
    lang: Option<Lang>,
) -> Res<WatchState> {
    let (store, access, watchers) = (
        db.inner().clone(),
        access.inner().clone(),
        watchers.inner().clone(),
    );
    blocking(move || {
        let root = access.check(&store, &path)?;
        // A downloaded repository (DK5) is a temporary copy: nothing edits
        // it, and it is gone when the app closes.
        if remote::of(&root).is_some() {
            return Err(error::localized(
                error::Code::NotAuthorized,
                "A repository downloaded from GitHub is a temporary copy, so it is not watched. Scan it again to see new commits.",
                "Um repositório baixado do GitHub é uma cópia temporária, então não é vigiado. Varra de novo para ver os commits novos.",
            ));
        }
        if let Some(l) = lang {
            watchers.set_lang(l);
            store.set_watch_lang(l)?;
        }
        let state = watchers.start(&root)?;
        store.set_watched(&state.project_id, true)?;
        Ok(state)
    })
    .await
}

/// Stops watching. Stopping touches no file, so a folder that is gone (or
/// no longer chosen) can still be stopped by the path the watcher shows.
#[tauri::command]
async fn watch_stop(
    db: Db<'_>,
    access: Granted<'_>,
    watchers: Watching<'_>,
    path: String,
) -> Res<()> {
    let (store, access, watchers) = (
        db.inner().clone(),
        access.inner().clone(),
        watchers.inner().clone(),
    );
    blocking(move || {
        let id = match access.check(&store, &path) {
            Ok(root) => Some(store::project_id(&root)),
            Err(_) => watchers.project_at(&path),
        };
        if let Some(id) = id {
            watchers.stop(&id);
            store.set_watched(&id, false)?;
        }
        Ok(())
    })
    .await
}

#[tauri::command]
fn watch_list(watchers: Watching<'_>) -> Vec<WatchState> {
    watchers.list()
}

/// System notifications from the watcher, on or off, in the page's language.
#[tauri::command]
async fn watch_set_notify(
    db: Db<'_>,
    watchers: Watching<'_>,
    enabled: bool,
    lang: Option<Lang>,
) -> Res<()> {
    let (store, watchers) = (db.inner().clone(), watchers.inner().clone());
    blocking(move || {
        store.set_watch_notify(enabled, lang)?;
        watchers.set_notify(enabled);
        if let Some(l) = lang {
            watchers.set_lang(l);
        }
        Ok(())
    })
    .await
}

#[tauri::command]
fn watch_get_notify(watchers: Watching<'_>) -> bool {
    watchers.notify_enabled()
}

/// The main window is focused and not minimized: the page itself shows what
/// a system notification would say.
fn in_front<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.get_webview_window("main")
        .is_some_and(|w| w.is_focused().unwrap_or(false) && !w.is_minimized().unwrap_or(false))
}

/// The watcher's reports, as page events and system notifications.
struct AppSink<R: Runtime> {
    app: AppHandle<R>,
}

impl<R: Runtime> watch::Sink for AppSink<R> {
    fn state(&self, state: &WatchState) {
        let _ = self.app.emit_to("main", "watch-state", state);
    }

    fn update(&self, update: &WatchUpdate) {
        let _ = self.app.emit_to("main", "watch-update", update);
        // The tray follows the watcher too: a re-scan in the background that
        // makes the grade worse is the case it exists for.
        if let Some(store) = self.app.try_state::<Arc<Store>>() {
            let lang = store.watch_lang();
            tray::show(&self.app, &store, &update.project_id, &update.scan_id, lang);
        }
    }

    fn regressed(&self, regressed: &WatchRegressed) {
        let _ = self.app.emit_to("main", "watch-regressed", regressed);
    }

    /// Only while the window is in the background: in front, the page
    /// already shows the alert.
    fn notify(&self, notice: &Notice) {
        if in_front(&self.app) {
            return;
        }
        let (title, body) = notice.text();
        let _ = self
            .app
            .notification()
            .builder()
            .title(title)
            .body(body)
            .show();
    }
}

/// Watches again the projects the user was watching (D19), if their folder
/// is still a project of the history.
fn resume_watching(store: &Store, access: &Access, watchers: &Watchers) {
    let projects = store.projects();
    for id in store.watched() {
        let Some(p) = projects.iter().find(|p| p.id == id) else {
            continue;
        };
        if let Ok(root) = access.check(store, &p.path) {
            let _ = watchers.start(&root);
        }
    }
}

/// Puts back the files of fixes a crash left half written (S1). Rust lists
/// what it will put back in a system dialog and recovers only that, once the
/// user says yes: the page alone cannot make it touch a file.
#[tauri::command]
async fn tx_recover(
    db: Db<'_>,
    access: Granted<'_>,
    confirmer: Asker<'_>,
    path: String,
    lang: Lang,
) -> Res<Vec<Recovered>> {
    let (store, access) = (db.inner().clone(), access.inner().clone());
    let (root, pending) = {
        let (store, access) = (store.clone(), access.clone());
        blocking(move || {
            let root = access.check(&store, &path)?;
            let pending = ops::tx_pending(&store, &root)?;
            Ok((root, pending))
        })
        .await?
    };
    if pending.is_empty() {
        return Ok(Vec::new());
    }
    if !ask(&confirmer, confirm::recover(&pending), lang).await {
        return Err(AppError::from(localized(
            Code::Cancelled,
            "Nothing was put back. The interrupted fix waits until you recover it.",
            "Nada foi restaurado. A correção interrompida espera até você recuperar.",
        )));
    }
    blocking(move || ops::tx_recover(&store, &root, &pending)).await
}

/// One secret a reviewed fix hides in its diff (S2), when the user clicks
/// "show". The plan is made again and must still have `token`.
#[tauri::command]
async fn fix_reveal(
    db: Db<'_>,
    access: Granted<'_>,
    path: String,
    rule_id: Option<String>,
    rules: Option<Vec<String>>,
    token: String,
    index: u32,
) -> Res<String> {
    let (store, access) = (db.inner().clone(), access.inner().clone());
    blocking(move || {
        let root = access.check(&store, &path)?;
        ops::reveal(&root, rule_id.as_deref(), rules, &token, index as usize)
    })
    .await
}

/// How many scans to keep per project (S6).
#[tauri::command]
async fn history_set_limit(db: Db<'_>, limit: u32) -> Res<BackupStatus> {
    let store = db.inner().clone();
    blocking(move || {
        store.set_history_limit(limit)?;
        store.backup_status()
    })
    .await
}

/// Saves a report where the user chooses, through the system dialog. The
/// page never picks the path and never sends the document: Rust renders it
/// from the saved scan (HTML and PDF by lockpick-report).
#[tauri::command]
async fn export_report<R: Runtime>(
    app: AppHandle<R>,
    db: Db<'_>,
    project_id: String,
    scan_id: String,
    format: String,
    lang: Lang,
) -> Res<Option<String>> {
    let store = db.inner().clone();
    blocking(move || {
        let s = store.load_scan(&project_id, &scan_id)?;
        let (ext, label, body) = ops::export(&s, &format, lang)?;
        let name = store::project_name(Path::new(&s.report.root));
        let Some(dest) = app
            .dialog()
            .file()
            .add_filter(label, &[ext])
            .set_file_name(format!("lockpick-{name}-{}.{ext}", s.id))
            .blocking_save_file()
        else {
            return Ok(None);
        };
        let dest = dest.into_path()?;
        std::fs::write(&dest, body)?;
        Ok(Some(dest.display().to_string()))
    })
    .await
}

/// System print dialog, where "Save as PDF" lives on every platform.
#[tauri::command]
fn print_report<R: Runtime>(window: WebviewWindow<R>) -> Res<()> {
    window
        .print()
        .map_err(|e| AppError::from(anyhow::anyhow!("{e}")))
}

#[tauri::command]
async fn backup_status(db: Db<'_>) -> Res<BackupStatus> {
    let store = db.inner().clone();
    blocking(move || store.backup_status()).await
}

#[tauri::command]
async fn backup_set_retention(db: Db<'_>, days: u32) -> Res<BackupStatus> {
    let store = db.inner().clone();
    blocking(move || {
        store.set_retention(days)?;
        store.purge_backups(store::now_ms())?;
        store.backup_status()
    })
    .await
}

/// Every network feature, on or off, and where it may connect (D26).
#[tauri::command]
fn privacy_list(net: Network<'_>) -> Vec<NetFeature> {
    net.list()
}

#[tauri::command]
async fn privacy_set(
    net: Network<'_>,
    db: Db<'_>,
    confirmer: Asker<'_>,
    id: FeatureId,
    enabled: bool,
) -> Res<Vec<NetFeature>> {
    if enabled {
        confirm_network(&confirmer, &net, &db, id).await?;
    }
    let net = net.inner().clone();
    blocking(move || net.set(id, enabled)).await
}

#[tauri::command]
async fn update_check<R: Runtime>(
    app: AppHandle<R>,
    net: Network<'_>,
    db: Db<'_>,
    updates: State<'_, Arc<Updates>>,
) -> Res<Option<UpdateInfo>> {
    Ok(update::check(&app, &net, &db, &updates).await?)
}

#[tauri::command]
async fn update_install<R: Runtime>(
    app: AppHandle<R>,
    net: Network<'_>,
    db: Db<'_>,
    updates: State<'_, Arc<Updates>>,
    confirmer: Asker<'_>,
    on_progress: Channel<UpdateProgress>,
) -> Res<()> {
    let lang = db.watch_lang();
    Ok(update::install(&app, &net, &updates, &confirmer, lang, on_progress).await?)
}

/// The advisory base the scans use (F7).
#[tauri::command]
async fn db_status() -> Res<DbStatus> {
    blocking(|| Ok(advisories::status())).await
}

/// "Update base": through the `advisory-db` switch, same checks as
/// `lockpick db update`.
#[tauri::command]
async fn db_update(net: Network<'_>) -> Res<DbUpdate> {
    Ok(advisories::update(&net).await?)
}

#[tauri::command]
async fn update_set_channel(db: Db<'_>, channel: UpdateChannel) -> Res<()> {
    let store = db.inner().clone();
    blocking(move || store.set_update_channel(channel)).await
}

/// Seals v0.1 backups and deletes expired ones (D28). Errors are not fatal:
/// the next round tries again.
fn tend_backups(store: &Store) {
    let _ = store.migrate_backups();
    let _ = store.purge_backups(store::now_ms());
}

#[derive(Serialize)]
struct AppInfo {
    version: &'static str,
    engine: &'static str,
    rules: usize,
    advisories: usize,
    /// From the start of the process to this call (D29).
    startup_ms: u64,
    /// The build's date, and whether it is old enough to suggest a newer
    /// one (X9). From the clock only: no request.
    #[serde(flatten)]
    freshness: freshness::Freshness,
}

/// The tray shows this scan's grade, and warns once when it is worse than the
/// scan before it (0.3.1). The page calls it whenever it shows a report; the
/// tray reads the grades from the history, not from the page.
#[tauri::command]
async fn tray_show<R: Runtime>(
    app: AppHandle<R>,
    db: Db<'_>,
    project_id: String,
    scan_id: String,
    lang: Lang,
) -> Res<()> {
    let store = db.inner().clone();
    blocking(move || {
        tray::show(&app, &store, &project_id, &scan_id, lang);
        Ok(())
    })
    .await
}

/// "Ask Lockpick" (0.3.1): the built-in rules in the shape of the site's chat,
/// so the same chat core answers in the window, offline.
#[tauri::command]
fn chat_rules(lang: Lang) -> Vec<ask::ChatRule> {
    ask::rules(lang)
}

#[tauri::command]
fn app_info(startup: State<'_, Startup>) -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        engine: lockpick_engine::VERSION,
        rules: builtin_rules().rules.len(),
        advisories: lockpick_engine::bundled_advisories(),
        startup_ms: startup.started.elapsed().as_millis() as u64,
        freshness: freshness::now(),
    }
}

/// Shows the main window and gives it the focus.
fn reveal<R: Runtime>(app: &AppHandle<R>) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// The page painted its first content (D29): show the window, then hand it
/// the folders the app was opened with (D24).
#[tauri::command]
fn window_ready<R: Runtime>(app: AppHandle<R>, startup: State<'_, Startup>) {
    if !startup.ready.swap(true, Ordering::SeqCst) {
        reveal(&app);
    }
    for info in lock(&startup.queued).drain(..) {
        let _ = app.emit_to("main", "open-folder", info);
    }
    // Backups whose key is in a file, not the keychain: the page warns once.
    let store = app.state::<Arc<Store>>().inner().clone();
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let status = store.backup_status();
        if let Ok(BackupStatus {
            key_store: KeyStore::File,
            count: 1..,
            ..
        }) = status
        {
            let _ = handle.emit_to(
                "main",
                "backup-warning",
                serde_json::json!({ "key_store": "file" }),
            );
        }
    });
}

/// What the title bar's own buttons ask of the window (DK1). The page has
/// no window permission: these four are the whole list.
#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
enum WindowAction {
    Minimize,
    ToggleMaximize,
    Close,
    /// Mouse down on the empty part of the title bar.
    Drag,
}

#[tauri::command]
fn window_control<R: Runtime>(window: WebviewWindow<R>, action: WindowAction) -> Res<()> {
    let done = match action {
        WindowAction::Minimize => window.minimize(),
        WindowAction::ToggleMaximize => match window.is_maximized() {
            Ok(true) => window.unmaximize(),
            _ => window.maximize(),
        },
        WindowAction::Close => window.close(),
        WindowAction::Drag => window.start_dragging(),
    };
    done.map_err(|e| AppError::from(anyhow::anyhow!("{e}")))
}

/// Folders among the arguments the app was started with (or that a second
/// launch passed on); anything that is not a folder is ignored.
fn folders_in(args: &[String], cwd: &Path) -> Vec<PathBuf> {
    args.iter()
        .filter(|a| !a.is_empty() && !a.starts_with('-'))
        .map(|a| {
            let p = PathBuf::from(a);
            if p.is_absolute() {
                p
            } else {
                cwd.join(p)
            }
        })
        .filter(|p| p.is_dir())
        .take(8)
        .collect()
}

/// Opens the folders the app was started with. Any program can start it
/// with a folder, so Rust asks the user first, in a system dialog (S5):
/// nothing is granted, scanned or saved before the yes. Runs off the main
/// thread (the dialog waits for the user).
fn open_args<R: Runtime>(app: &AppHandle<R>, args: &[String], cwd: &Path) {
    let folders = folders_in(args, cwd);
    if folders.is_empty() {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let confirmer = app.state::<Confirmer>().inner().clone();
        let store = app.state::<Arc<Store>>().inner().clone();
        let access = app.state::<Arc<Access>>().inner().clone();
        for p in folders {
            // The question names the folder that would be granted, links and
            // `..` resolved: the user never says yes to one name and grants
            // another. Disks and the home folder are never asked about.
            let Ok(root) = ops::folder(&p.display().to_string()) else {
                continue;
            };
            if ops::too_broad(&root) {
                continue;
            }
            let q = confirm::open_folder(&root.display().to_string());
            if !confirmer.0.ask(&q, store.watch_lang()) {
                continue;
            }
            let Some(root) = access.grant_exact(&root) else {
                continue;
            };
            let Ok(info) = ops::folder_info(&store, &root, false) else {
                continue;
            };
            let startup = app.state::<Startup>();
            if startup.ready.load(Ordering::SeqCst) {
                let _ = app.emit_to("main", "open-folder", info);
            } else {
                lock(&startup.queued).push(info);
            }
        }
    });
}

/// The app on top of `base`, opened with `args` (the folders among them are
/// granted, D24). `run` passes a builder with the single-instance plugin
/// first and the process arguments; tests pass the mock runtime's.
pub fn builder<R: Runtime>(base: tauri::Builder<R>, args: Vec<String>) -> tauri::Builder<R> {
    let started = *STARTED.get_or_init(Instant::now);
    base.plugin(tauri_plugin_dialog::init())
        // Called only from Rust (the watcher's AppSink); the page has no
        // notification permission.
        .plugin(tauri_plugin_notification::init())
        // Called only from Rust (update.rs); the page has no updater
        // permission.
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(move |app| {
            // Questions for the user (S5, S6, S1): the system dialog, unless
            // a test brought its own answers.
            if app.try_state::<Confirmer>().is_none() {
                app.manage(Confirmer(Arc::new(confirm::Native {
                    app: app.handle().clone(),
                })));
            }
            let dir = app.path().app_data_dir()?;
            // Tests keep their history away from the user's (debug builds
            // only: the shipped app has no such switch).
            #[cfg(debug_assertions)]
            let dir = std::env::var_os("LOCKPICK_DATA_DIR")
                .map(PathBuf::from)
                .unwrap_or(dir);
            // Tests and debug runs with their own data folder never touch the
            // user's keychain.
            #[cfg(debug_assertions)]
            let vault = if std::env::var_os("LOCKPICK_DATA_DIR").is_some() {
                Vault::file_only(dir.clone())
            } else {
                Vault::system(dir.clone())
            };
            #[cfg(not(debug_assertions))]
            let vault = Vault::system(dir.clone());
            // The watcher's scan cache (C6): only keyed hashes of clean
            // files, in the app's own folder.
            let cache_dir = dir.join("scan-cache");
            let store = Arc::new(Store::with_vault(dir, vault));
            app.manage(store.clone());
            let net = Arc::new(Net::new(store.clone()));
            let updates = Arc::new(Updates::default());
            app.manage(net.clone());
            app.manage(updates.clone());
            tauri::async_runtime::spawn(update::background(
                app.handle().clone(),
                net,
                store.clone(),
                updates,
            ));
            let access = Arc::new(Access::default());
            app.manage(access.clone());
            let watchers = Arc::new(Watchers::new(
                store.clone(),
                Arc::new(AppSink {
                    app: app.handle().clone(),
                }),
                Some(cache_dir),
            ));
            app.manage(watchers.clone());
            {
                let store = store.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    resume_watching(&store, &access, &watchers)
                });
            }
            let lang = store.watch_lang();
            tauri::async_runtime::spawn(async move {
                loop {
                    let s = store.clone();
                    let _ = tauri::async_runtime::spawn_blocking(move || tend_backups(&s)).await;
                    tokio::time::sleep(Duration::from_secs(60 * 60)).await;
                }
            });
            app.manage(Scans::default());
            // The tray icon (0.3.1): a system without a tray (some Linux
            // desktops, no appindicator library) just has none; the app
            // works the same. Checked first, and never a panic out of it.
            if tray::available() {
                let handle = app.handle().clone();
                if !tray::guarded(|| tray::create(&handle, lang)) {
                    eprintln!("lockpick: no tray icon on this system");
                }
            }
            // Like the backup key: debug runs with their own data folder
            // (the tests) keep the GitHub token in memory, not the keychain.
            #[cfg(debug_assertions)]
            let secrets: Box<dyn github::Secrets> =
                if std::env::var_os("LOCKPICK_DATA_DIR").is_some() {
                    Box::new(github::Memory::default())
                } else {
                    Box::new(github::Keychain)
                };
            #[cfg(not(debug_assertions))]
            let secrets: Box<dyn github::Secrets> = Box::new(github::Keychain);
            let hub: github::Shared = Arc::new(github::Github::new(secrets));
            // Repositories downloaded to scan (DK5) live in the app's cache
            // folder; a crash may have left some behind.
            remote::init(app.path().app_cache_dir()?.join("github"));
            remote::clean_all();
            app.manage(hub);
            app.manage(Arc::new(leak::Seen::default()));
            app.manage(Startup {
                started,
                ready: AtomicBool::new(false),
                queued: Mutex::new(Vec::new()),
            });
            let cwd = std::env::current_dir().unwrap_or_default();
            open_args(app.handle(), &args, &cwd);
            // The window is born hidden (no white flash). If the page never
            // says it is ready, show it anyway.
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(Duration::from_millis(1500)).await;
                if !handle.state::<Startup>().ready.swap(true, Ordering::SeqCst) {
                    reveal(&handle);
                }
            });
            Ok(())
        })
        // A folder dropped on the window is one the user chose. This runs on
        // the main thread before the page can see the drop event.
        .on_webview_event(|webview, event| {
            if let WebviewEvent::DragDrop(DragDropEvent::Drop { paths, .. }) = event {
                let access = webview.state::<Arc<Access>>();
                for p in paths {
                    access.grant(p);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            pick_folder,
            inspect_folder,
            scan_project,
            cancel_scan,
            open_example,
            list_projects,
            list_history,
            load_scan,
            forget_project,
            fix_preview,
            fix_apply,
            fix_all_preview,
            fix_all_apply,
            github_status,
            github_connect,
            github_wait,
            github_cancel,
            github_disconnect,
            github_repos,
            github_open,
            github_fetch,
            github_open_pr,
            leak_check,
            open_provider,
            fix_undo,
            tx_recover,
            fix_reveal,
            history_set_limit,
            watch_start,
            watch_stop,
            watch_list,
            watch_set_notify,
            watch_get_notify,
            backup_status,
            backup_set_retention,
            privacy_list,
            privacy_set,
            update_check,
            update_install,
            update_set_channel,
            db_status,
            db_update,
            export_report,
            print_report,
            app_info,
            tray_show,
            chat_rules,
            window_ready,
            window_control,
        ])
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    STARTED.get_or_init(Instant::now);
    // A second launch focuses this window and passes its folder on (D24).
    // It must be the first plugin.
    let base =
        tauri::Builder::default().plugin(tauri_plugin_single_instance::init(|app, args, cwd| {
            open_args(app, args.get(1..).unwrap_or_default(), Path::new(&cwd));
            reveal(app);
        }));
    builder(base, std::env::args().skip(1).collect())
        .build(tauri::generate_context!())
        .expect("error while building Lockpick")
        .run(|_app, _event| {
            // DK5: downloaded repositories go when the app closes.
            if let tauri::RunEvent::Exit = _event {
                remote::clean_all();
            }
            // macOS hands folders dropped on the Dock icon as an event.
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Opened { urls } = _event {
                let args: Vec<String> = urls
                    .iter()
                    .filter_map(|u| u.to_file_path().ok())
                    .map(|p| p.display().to_string())
                    .collect();
                open_args(_app, &args, Path::new("/"));
                reveal(_app);
            }
        });
}
