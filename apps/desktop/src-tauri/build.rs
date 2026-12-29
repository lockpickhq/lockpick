// SPDX-License-Identifier: AGPL-3.0-only
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// Every command the page may call (ADR 0002, section 3). Each one becomes
/// the permission `allow-<command>`; `capabilities/main.json` grants them to
/// the main window. A command missing here is refused by Tauri, even if it
/// is in `generate_handler!`.
const COMMANDS: &[&str] = &[
    "pick_folder",
    "inspect_folder",
    "scan_project",
    "cancel_scan",
    "open_example",
    "list_projects",
    "list_history",
    "load_scan",
    "forget_project",
    "fix_preview",
    "fix_apply",
    "fix_all_preview",
    "fix_all_apply",
    "github_status",
    "github_connect",
    "github_wait",
    "github_cancel",
    "github_disconnect",
    "github_repos",
    "github_open",
    "github_fetch",
    "github_open_pr",
    "leak_check",
    "open_provider",
    "fix_undo",
    "tx_recover",
    "fix_reveal",
    "history_set_limit",
    "watch_start",
    "watch_stop",
    "watch_list",
    "watch_set_notify",
    "watch_get_notify",
    "backup_status",
    "backup_set_retention",
    "privacy_list",
    "privacy_set",
    "update_check",
    "update_install",
    "update_set_channel",
    "db_status",
    "db_update",
    "export_report",
    "print_report",
    "app_info",
    "tray_show",
    "chat_rules",
    "window_ready",
    "window_control",
];

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .expect("examples/next-supabase-vulnerable")
        .flatten()
        .map(|e| e.path())
        .collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            files(&p, out);
        } else {
            out.push(p);
        }
    }
}

/// The example app of the onboarding (D1), built into the binary so it is
/// copied from read-only data, never from a folder on disk.
fn embed_example() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let root = manifest.join("../../../examples/next-supabase-vulnerable");
    println!("cargo:rerun-if-changed={}", root.display());
    let mut list = Vec::new();
    files(&root, &mut list);
    let mut code = String::from("pub static FILES: &[(&str, &[u8])] = &[\n");
    for p in list {
        let rel = p
            .strip_prefix(&root)
            .unwrap()
            .components()
            .map(|c| c.as_os_str().to_str().expect("UTF-8 example paths"))
            .collect::<Vec<_>>()
            .join("/");
        let abs = p.canonicalize().unwrap();
        writeln!(
            code,
            "    ({rel:?}, include_bytes!({:?})),",
            abs.display().to_string()
        )
        .unwrap();
    }
    code.push_str("];\n");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("example.rs");
    std::fs::write(out, code).unwrap();
}

/// When this build was made, in seconds since 1970 (X9): the app compares it
/// with the clock to say it is old, without asking any server. A release
/// sets `SOURCE_DATE_EPOCH` to the commit's time, so the same commit gives
/// the same binary; any other build takes the time it was built.
fn built_at() {
    println!("cargo:rerun-if-env-changed=SOURCE_DATE_EPOCH");
    let secs = match std::env::var("SOURCE_DATE_EPOCH") {
        Ok(v) => v
            .trim()
            .parse::<u64>()
            .expect("SOURCE_DATE_EPOCH: seconds since 1970"),
        Err(_) => std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs(),
    };
    println!("cargo:rustc-env=LOCKPICK_BUILT_AT={secs}");
}

fn main() {
    embed_example();
    built_at();
    // Integration tests link the dialog plugin, which needs Common Controls
    // v6 on Windows; the app gets that manifest from tauri-build, test
    // binaries do not, and fail to start without it.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-tests=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg-tests=/MANIFESTDEPENDENCY:type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'"
        );
    }
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("tauri build");
}
