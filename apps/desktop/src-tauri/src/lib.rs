// SPDX-License-Identifier: AGPL-3.0-only
//! Lockpick desktop: the same engine as the CLI, behind a few commands.
//! The app has no network code at all; scans and fixes run on this machine.

mod ops;
mod store;
mod view;

use crate::ops::{Access, FixPreview, FixResult, FolderInfo, Loaded, Localized};
use crate::store::{ProjectEntry, ScanSummary, Store};
use crate::view::ReportView;
use lockpick_engine::{builtin_rules, output, Lang, Progress, L};
use serde::Serialize;
use std::sync::Arc;
use tauri::ipc::Channel;
use tauri::{AppHandle, DragDropEvent, Manager, State, WebviewEvent, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

/// Errors reach the screen in the user's language.
#[derive(Debug, Serialize)]
pub struct AppError {
    en: String,
    pt: String,
}

impl From<anyhow::Error> for AppError {
    fn from(e: anyhow::Error) -> Self {
        match e.downcast_ref::<Localized>() {
            Some(Localized(L { en, pt })) => AppError {
                en: en.clone(),
                pt: pt.clone(),
            },
            None => {
                let text = format!("{e:#}");
                AppError {
                    en: text.clone(),
                    pt: text,
                }
            }
        }
    }
}

type Res<T> = Result<T, AppError>;
type Db<'a> = State<'a, Arc<Store>>;
type Granted<'a> = State<'a, Arc<Access>>;

/// Runs blocking work (scans, disk) off the UI thread.
async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> anyhow::Result<T> + Send + 'static,
) -> Res<T> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| AppError::from(anyhow::anyhow!("{e}")))?
        .map_err(AppError::from)
}

#[tauri::command]
async fn pick_folder(app: AppHandle, access: Granted<'_>) -> Res<Option<FolderInfo>> {
    let access = access.inner().clone();
    blocking(move || {
        let Some(picked) = app.dialog().file().blocking_pick_folder() else {
            return Ok(None);
        };
        let path = picked.into_path()?;
        access.grant(&path);
        ops::folder_info(&path.display().to_string()).map(Some)
    })
    .await
}

#[tauri::command]
async fn inspect_folder(db: Db<'_>, access: Granted<'_>, path: String) -> Res<FolderInfo> {
    let (store, access) = (db.inner().clone(), access.inner().clone());
    blocking(move || {
        access.check(&store, &path)?;
        ops::folder_info(&path)
    })
    .await
}

#[tauri::command]
async fn scan_project(
    db: Db<'_>,
    access: Granted<'_>,
    path: String,
    on_progress: Channel<Progress>,
) -> Res<ReportView> {
    let (store, access) = (db.inner().clone(), access.inner().clone());
    blocking(move || {
        access.check(&store, &path)?;
        ops::scan(&store, &path, &|p| {
            let _ = on_progress.send(p);
        })
    })
    .await
}

#[tauri::command]
fn list_projects(db: Db<'_>) -> Vec<ProjectEntry> {
    db.projects()
}

#[tauri::command]
async fn list_history(db: Db<'_>, project_id: String) -> Res<Vec<ScanSummary>> {
    let store = db.inner().clone();
    blocking(move || store.history(&project_id)).await
}

#[tauri::command]
async fn load_scan(db: Db<'_>, project_id: String, scan_id: String) -> Res<Loaded> {
    let store = db.inner().clone();
    blocking(move || ops::load(&store, &project_id, &scan_id)).await
}

#[tauri::command]
async fn forget_project(db: Db<'_>, project_id: String) -> Res<()> {
    let store = db.inner().clone();
    blocking(move || store.forget(&project_id)).await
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
        access.check(&store, &path)?;
        ops::preview(&path, &rule_id)
    })
    .await
}

#[tauri::command]
async fn fix_apply(
    db: Db<'_>,
    access: Granted<'_>,
    path: String,
    rule_id: String,
    token: String,
) -> Res<FixResult> {
    let (store, access) = (db.inner().clone(), access.inner().clone());
    blocking(move || {
        access.check(&store, &path)?;
        ops::apply(&store, &path, &rule_id, &token)
    })
    .await
}

#[tauri::command]
async fn fix_undo(db: Db<'_>, backup_id: String) -> Res<ReportView> {
    let store = db.inner().clone();
    blocking(move || ops::undo(&store, &backup_id)).await
}

/// Saves a report where the user chooses, through the system dialog. The
/// page never picks the path. `html` is the rendered report for "html".
#[tauri::command]
async fn export_report(
    app: AppHandle,
    db: Db<'_>,
    project_id: String,
    scan_id: String,
    format: String,
    lang: Lang,
    html: Option<String>,
) -> Res<Option<String>> {
    let store = db.inner().clone();
    blocking(move || {
        let s = store.load_scan(&project_id, &scan_id)?;
        let rules = builtin_rules();
        let (ext, label, body) = match format.as_str() {
            "sarif" => (
                "sarif",
                "SARIF 2.1.0",
                serde_json::to_string_pretty(&output::to_sarif(&s.report, rules, lang))?,
            ),
            "json" => (
                "json",
                "JSON",
                serde_json::to_string_pretty(&output::to_json(&s.report, rules, lang))?,
            ),
            "html" => (
                "html",
                "HTML",
                html.ok_or_else(|| anyhow::anyhow!("missing html"))?,
            ),
            other => anyhow::bail!("unknown format {other}"),
        };
        let name = store::project_name(std::path::Path::new(&s.report.root));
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
        std::fs::write(&dest, body + "\n")?;
        Ok(Some(dest.display().to_string()))
    })
    .await
}

/// System print dialog, where "Save as PDF" lives on every platform.
#[tauri::command]
fn print_report(window: WebviewWindow) -> Res<()> {
    window
        .print()
        .map_err(|e| AppError::from(anyhow::anyhow!("{e}")))
}

#[derive(Serialize)]
struct AppInfo {
    version: &'static str,
    engine: &'static str,
    rules: usize,
    advisories: usize,
}

#[tauri::command]
fn app_info() -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        engine: lockpick_engine::VERSION,
        rules: builtin_rules().rules.len(),
        advisories: lockpick_engine::bundled_advisories(),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            app.manage(Arc::new(Store::new(dir)));
            app.manage(Arc::new(Access::default()));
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
            list_projects,
            list_history,
            load_scan,
            forget_project,
            fix_preview,
            fix_apply,
            fix_undo,
            export_report,
            print_report,
            app_info,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Lockpick");
}
