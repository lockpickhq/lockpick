// SPDX-License-Identifier: AGPL-3.0-only
//! The IPC as the page sees it (S18, ADR 0002): the real config, capability
//! and command handler on Tauri's mock runtime.

use lockpick_desktop_lib::confirm::{Confirm, Confirmer, Fixed, Question};
use lockpick_engine::Lang;
use proptest::prelude::*;
use serde_json::{json, Value};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{get_ipc_response, mock_builder, MockRuntime, INVOKE_KEY};
use tauri::webview::InvokeRequest;
use tauri::{App, Manager, WebviewWindow, WebviewWindowBuilder};

/// Every command of ADR 0002, section 3.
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
    "window_ready",
    "window_control",
    "tray_show",
    "chat_rules",
];

struct Harness {
    _app: App<MockRuntime>,
    window: WebviewWindow<MockRuntime>,
    _data: tempfile::TempDir,
}

fn harness() -> Harness {
    // Every question Rust asks the user (S5, S6, S1) is answered "no".
    harness_with(Vec::new(), Arc::new(Fixed(false)))
}

/// The app started with `args`, with `confirm` answering the questions
/// Rust asks in system dialogs.
fn harness_with(args: Vec<String>, confirm: Arc<dyn Confirm>) -> Harness {
    // Never the user's real history: the app keeps its data here.
    let data = tempfile::tempdir().unwrap();
    std::env::set_var("LOCKPICK_DATA_DIR", data.path());
    let mut app = lockpick_desktop_lib::builder(mock_builder(), args)
        .manage(Confirmer(confirm))
        .build(tauri::generate_context!())
        .unwrap();
    // Setup (state, the window from the config) runs on the first event.
    #[allow(deprecated)] // one iteration, not a loop
    app.run_iteration(|_, _| {});
    let window = match app.get_webview_window("main") {
        Some(w) => w,
        None => WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap(),
    };
    Harness {
        _app: app,
        window,
        _data: data,
    }
}

/// The app's own origin, as the page has it on this platform.
fn local_url() -> &'static str {
    if cfg!(windows) {
        "http://tauri.localhost"
    } else {
        "tauri://localhost"
    }
}

fn invoke_from(
    w: &WebviewWindow<MockRuntime>,
    url: &str,
    cmd: &str,
    args: Value,
) -> Result<Value, Value> {
    get_ipc_response(
        w,
        InvokeRequest {
            cmd: cmd.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: url.parse().unwrap(),
            body: InvokeBody::Json(args),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_string(),
        },
    )
    .map(|b| b.deserialize::<Value>().unwrap())
}

fn invoke(w: &WebviewWindow<MockRuntime>, cmd: &str, args: Value) -> Result<Value, Value> {
    invoke_from(w, local_url(), cmd, args)
}

/// Refused by Tauri's access control, before any command code runs.
fn refused_by_acl(e: &Value) -> bool {
    let s = e.to_string();
    s.contains("not allowed") || s.contains("not found") || s.contains("Not allowed")
}

fn h() -> &'static std::sync::Mutex<Harness> {
    static H: OnceLock<std::sync::Mutex<Harness>> = OnceLock::new();
    H.get_or_init(|| std::sync::Mutex::new(harness()))
}

#[test]
fn listed_commands_reach_rust() {
    let h = h().lock().unwrap_or_else(|e| e.into_inner());
    let info = invoke(&h.window, "app_info", json!({})).unwrap();
    assert!(info["rules"].as_u64().unwrap() > 0);
    assert!(info["startup_ms"].is_u64());
    // Every command in the capability exists: wrong arguments fail inside
    // the command layer, not in the access control.
    for cmd in COMMANDS {
        if [
            "pick_folder",
            "export_report",
            "print_report",
            "scan_project",
            "fix_apply",
            "fix_all_apply",
            "update_install",
        ]
        .contains(cmd)
        {
            continue; // dialogs, printing and channels need a real webview
        }
        if let Err(e) = invoke(&h.window, cmd, json!({})) {
            assert!(!refused_by_acl(&e), "{cmd} refused by ACL: {e}");
        }
    }
    // The capability lists exactly these commands.
    let cap: Value = serde_json::from_str(include_str!("../capabilities/main.json")).unwrap();
    let mut granted: Vec<String> = cap["permissions"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|p| {
            p.as_str()?
                .strip_prefix("allow-")
                .map(|c| c.replace('-', "_"))
        })
        .collect();
    granted.sort();
    let mut expected: Vec<String> = COMMANDS.iter().map(|c| c.to_string()).collect();
    expected.sort();
    assert_eq!(granted, expected);
}

/// S18: what is not in the manifest is refused, plugins included.
#[test]
fn commands_outside_the_manifest_are_refused() {
    let h = h().lock().unwrap_or_else(|e| e.into_inner());
    for cmd in [
        "not_a_command",
        "plugin:dialog|open",
        "plugin:dialog|save",
        "plugin:window|close",
        "plugin:webview|create_webview_window",
        "plugin:event|emit",
        "plugin:path|resolve_directory",
        "plugin:app|version",
        "plugin:updater|check",
        "plugin:updater|download_and_install",
    ] {
        let e = invoke(&h.window, cmd, json!({})).unwrap_err();
        assert!(refused_by_acl(&e), "{cmd} was not refused: {e}");
    }
    // A remote page in the same window gets nothing.
    let e = invoke_from(&h.window, "https://example.com", "app_info", json!({})).unwrap_err();
    assert!(refused_by_acl(&e), "{e}");
}

/// D27: a folder never chosen cannot be read, scanned, fixed or recovered.
#[test]
fn never_chosen_folders_are_refused() {
    let h = h().lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("package.json"), "{}").unwrap();
    let path = dir.path().display().to_string();
    for (cmd, args) in [
        ("inspect_folder", json!({ "path": path })),
        (
            "fix_preview",
            json!({ "path": path, "ruleId": "LP-STRIPE-001" }),
        ),
        ("tx_recover", json!({ "path": path, "lang": "pt" })),
        ("watch_start", json!({ "path": path, "lang": "pt" })),
    ] {
        let e = invoke(&h.window, cmd, args).unwrap_err();
        assert_eq!(e["code"], "not-authorized", "{cmd}: {e}");
    }
    // fix_apply goes through the same check (its channel is optional).
    let e = invoke(
        &h.window,
        "fix_apply",
        json!({ "path": path, "ruleId": "LP-STRIPE-001", "token": "0".repeat(32) }),
    )
    .unwrap_err();
    assert_eq!(e["code"], "not-authorized", "{e}");
    // So do the "Fix all" commands (DK3).
    for (cmd, args) in [
        ("fix_all_preview", json!({ "path": path })),
        (
            "fix_all_apply",
            json!({ "path": path, "token": "0".repeat(32) }),
        ),
    ] {
        let e = invoke(&h.window, cmd, args).unwrap_err();
        assert_eq!(e["code"], "not-authorized", "{cmd}: {e}");
    }
    assert!(!dir.path().join(".lockpick").exists());
}

/// The example is granted alone and opens like a chosen folder.
#[test]
fn example_opens_and_is_granted() {
    let h = h().lock().unwrap_or_else(|e| e.into_inner());
    let info = invoke(&h.window, "open_example", json!({})).unwrap();
    assert_eq!(info["example"], true);
    let path = info["path"].as_str().unwrap().to_string();
    let again = invoke(&h.window, "inspect_folder", json!({ "path": path })).unwrap();
    assert_eq!(again["example"], true);
    let p = invoke(
        &h.window,
        "fix_preview",
        json!({ "path": path, "ruleId": "LP-STRIPE-001" }),
    )
    .unwrap();
    assert_eq!(p["token"].as_str().unwrap().len(), 32);
    let parent = Path::new(&path).parent().unwrap().display().to_string();
    let e = invoke(&h.window, "inspect_folder", json!({ "path": parent })).unwrap_err();
    assert_eq!(e["code"], "not-authorized");
    std::fs::remove_dir_all(&path).unwrap();
}

/// D19: a chosen folder can be watched, listed and stopped; the choice is
/// kept for the next start and dropped when the watch stops.
#[test]
fn chosen_folders_can_be_watched() {
    let h = h().lock().unwrap_or_else(|e| e.into_inner());
    let info = invoke(&h.window, "open_example", json!({})).unwrap();
    let path = info["path"].as_str().unwrap().to_string();
    let s = invoke(
        &h.window,
        "watch_start",
        json!({ "path": path, "lang": "pt" }),
    )
    .unwrap();
    assert_eq!(s["project_id"], info["project_id"]);
    assert_eq!(s["status"], "watching");
    let list = invoke(&h.window, "watch_list", json!({})).unwrap();
    assert!(list
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w["project_id"] == info["project_id"]));
    invoke(
        &h.window,
        "watch_set_notify",
        json!({ "enabled": false, "lang": "en" }),
    )
    .unwrap();
    assert_eq!(
        invoke(&h.window, "watch_get_notify", json!({})).unwrap(),
        false
    );
    invoke(&h.window, "watch_set_notify", json!({ "enabled": true })).unwrap();
    invoke(&h.window, "watch_stop", json!({ "path": path })).unwrap();
    let list = invoke(&h.window, "watch_list", json!({})).unwrap();
    assert!(!list
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w["project_id"] == info["project_id"]));
    std::fs::remove_dir_all(&path).unwrap();
}

/// Counts the questions, keeps the last one's text and gives one answer.
struct Asked {
    n: AtomicUsize,
    body: std::sync::Mutex<String>,
    yes: bool,
}

impl Asked {
    fn new(yes: bool) -> Arc<Self> {
        Arc::new(Asked {
            n: AtomicUsize::new(0),
            body: std::sync::Mutex::new(String::new()),
            yes,
        })
    }
}

impl Confirm for Asked {
    fn ask(&self, q: &Question, _: Lang) -> bool {
        assert!(q.title.en.contains("Open this folder"), "{}", q.title.en);
        *self.body.lock().unwrap() = q.body.en.clone();
        self.n.fetch_add(1, Ordering::SeqCst);
        self.yes
    }
}

fn wait_for(what: &str, ok: impl Fn() -> bool) {
    let start = Instant::now();
    while !ok() {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "timed out: {what}"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// S5: a folder another program starts the app with (or passes to the
/// running one) is opened only after the user says yes in a system dialog.
/// Before that it is not granted, and nothing of it is saved.
#[test]
fn folders_from_arguments_wait_for_the_user() {
    // One app at a time: the data folder is an environment variable.
    let _shared = h().lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("package.json"), "{}").unwrap();
    let path = dir.path().display().to_string();
    let args = vec!["--flag".to_string(), path.clone(), String::new()];

    let no = Asked::new(false);
    let h = harness_with(args, no.clone());
    wait_for("the question", || no.n.load(Ordering::SeqCst) == 1);
    std::thread::sleep(Duration::from_millis(200));
    let e = invoke(&h.window, "inspect_folder", json!({ "path": path })).unwrap_err();
    assert_eq!(e["code"], "not-authorized", "{e}");
    let projects = invoke(&h.window, "list_projects", json!({})).unwrap();
    assert_eq!(projects, json!([]));
    assert!(!dir.path().join(".lockpick").exists());
    drop(h);

    // The question names the folder that is granted, `..` and links
    // resolved, never the text the other program passed.
    std::fs::create_dir(dir.path().join("decoy")).unwrap();
    let roundabout = dir.path().join("decoy").join("..");
    let yes = Asked::new(true);
    let h = harness_with(vec![roundabout.display().to_string()], yes.clone());
    wait_for("the folder to be granted", || {
        invoke(&h.window, "inspect_folder", json!({ "path": path })).is_ok()
    });
    assert_eq!(yes.n.load(Ordering::SeqCst), 1);
    let canonical = dir.path().canonicalize().unwrap().display().to_string();
    let canonical = canonical.strip_prefix(r"\\?\").unwrap_or(&canonical);
    let body = yes.body.lock().unwrap().clone();
    assert!(body.contains(&format!("\n{canonical}\n")), "{body}");
    assert!(!body.contains("decoy"), "{body}");
    // Opened, not scanned: the history fills when the page scans it.
    let projects = invoke(&h.window, "list_projects", json!({})).unwrap();
    assert_eq!(projects, json!([]));
}

/// S6: turning a network feature on, connecting GitHub and recovering an
/// interrupted fix are the user's answer in a system dialog, not the page's
/// call. Here the user says no: nothing turns on.
#[test]
fn network_switches_wait_for_the_user() {
    let h = h().lock().unwrap_or_else(|e| e.into_inner());
    for id in ["updates", "advisory-db", "github"] {
        let e = invoke(
            &h.window,
            "privacy_set",
            json!({ "id": id, "enabled": true }),
        )
        .unwrap_err();
        assert_eq!(e["code"], "cancelled", "{id}: {e}");
    }
    let list = invoke(&h.window, "privacy_list", json!({})).unwrap();
    assert!(list
        .as_array()
        .unwrap()
        .iter()
        .all(|f| f["enabled"] == false));
    // Turning off is never asked.
    invoke(
        &h.window,
        "privacy_set",
        json!({ "id": "updates", "enabled": false }),
    )
    .unwrap();
    let e = invoke(&h.window, "github_connect", json!({})).unwrap_err();
    assert_eq!(e["code"], "cancelled", "{e}");
    // S6: how many scans to keep, within bounds.
    let s = invoke(&h.window, "history_set_limit", json!({ "limit": 50 })).unwrap();
    assert_eq!(s["history_limit"], 50);
    for bad in [0, 9, 10_001] {
        assert!(invoke(&h.window, "history_set_limit", json!({ "limit": bad })).is_err());
    }
    invoke(&h.window, "history_set_limit", json!({ "limit": 500 })).unwrap();
}

/// S2: no preview answer holds a secret of the example; "show" asks Rust
/// for one, with the token the user reviewed.
#[test]
fn previews_hide_secrets_and_reveal_asks_rust() {
    let h = h().lock().unwrap_or_else(|e| e.into_inner());
    let info = invoke(&h.window, "open_example", json!({})).unwrap();
    let path = info["path"].as_str().unwrap().to_string();
    // The Stripe key in the code and the service role key in `.env`: the
    // plan moves both (the longest, index 0, is the service role key).
    let mut secrets = std::collections::BTreeSet::new();
    for e in walk(Path::new(&path)) {
        let text = std::fs::read_to_string(&e).unwrap_or_default();
        for word in text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
            if word.starts_with("sk_live_") || word.starts_with("sk_test_") {
                secrets.insert(word.to_string());
            }
        }
        for line in text.lines() {
            if let Some(v) = line.strip_prefix("NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY=") {
                if !v.trim().is_empty() {
                    secrets.insert(v.trim().to_string());
                }
            }
        }
    }
    // Counted, never printed: a key-shaped value in a CI log is masked
    // and hides the failure.
    let stripe = secrets.iter().filter(|s| s.starts_with("sk_")).count();
    let role = secrets.iter().filter(|s| s.starts_with("eyJ")).count();
    assert!(stripe >= 1, "no Stripe key found in the example ({stripe})");
    assert!(
        role >= 1,
        "no service role key found in the example ({role})"
    );
    let all = invoke(&h.window, "fix_all_preview", json!({ "path": path })).unwrap();
    let one = invoke(
        &h.window,
        "fix_preview",
        json!({ "path": path, "ruleId": "LP-SEC-002" }),
    );
    let mut shown = all.to_string();
    if let Ok(one) = &one {
        shown.push_str(&one.to_string());
    }
    for s in &secrets {
        assert!(
            !shown.contains(s.as_str()),
            "a preview holds a secret of the example"
        );
    }
    assert!(
        shown.contains("secret:0:"),
        "no hidden value in the previews"
    );
    let token = all["token"].as_str().unwrap();
    let revealed = invoke(
        &h.window,
        "fix_reveal",
        json!({ "path": path, "token": token, "index": 0 }),
    )
    .unwrap();
    assert!(
        secrets.iter().any(|s| revealed == json!(s)),
        "reveal returned something other than a secret of the example"
    );
    let e = invoke(
        &h.window,
        "fix_reveal",
        json!({ "path": path, "token": "0".repeat(32), "index": 0 }),
    )
    .unwrap_err();
    assert_eq!(e["code"], "stale-plan", "{e}");
    std::fs::remove_dir_all(&path).unwrap();
}

fn walk(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            out.extend(walk(&p));
        } else {
            out.push(p);
        }
    }
    out
}

fn hostile_string() -> impl Strategy<Value = String> {
    let parts = prop_oneof![
        Just("..".to_string()),
        Just(".".to_string()),
        Just("/".to_string()),
        Just("\\".to_string()),
        Just(r"\\?\".to_string()),
        Just(r"\\?\UNC\".to_string()),
        Just("C:".to_string()),
        Just("\0".to_string()),
        Just("%2e%2e".to_string()),
        Just("~".to_string()),
        Just(std::env::temp_dir().display().to_string()),
        "[a-zA-Z0-9 _.-]{0,12}",
        "\\PC{0,6}",
    ];
    prop::collection::vec(parts, 0..8).prop_map(|v| v.concat())
}

fn hostile_value() -> impl Strategy<Value = Value> {
    prop_oneof![
        hostile_string().prop_map(Value::String),
        any::<i64>().prop_map(|n| json!(n)),
        any::<bool>().prop_map(Value::Bool),
        Just(Value::Null),
        Just(json!([])),
        Just(json!({ "path": ".." })),
        Just(json!(u64::MAX)),
        Just(json!(-1)),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 256, failure_persistence: None, ..ProptestConfig::default() })]

    /// Hostile arguments never crash a command and never get past the
    /// folder check: the page cannot name a folder it was not given.
    #[test]
    fn hostile_arguments_are_refused(
        path in hostile_value(),
        id in hostile_value(),
        rule in hostile_value(),
        token in hostile_value(),
        limit in hostile_value(),
    ) {
        let h = h().lock().unwrap_or_else(|e| e.into_inner());
        let calls = [
            ("inspect_folder", json!({ "path": path })),
            ("fix_preview", json!({ "path": path, "ruleId": rule })),
            ("fix_apply", json!({ "path": path, "ruleId": rule, "token": token })),
            ("tx_recover", json!({ "path": path, "lang": "pt" })),
            ("fix_undo", json!({ "backupId": id })),
            ("load_scan", json!({ "projectId": id, "scanId": token })),
            ("list_history", json!({ "projectId": id, "limit": limit, "before": limit })),
            ("forget_project", json!({ "projectId": rule })),
            ("watch_start", json!({ "path": path, "lang": rule })),
            ("watch_stop", json!({ "path": path })),
        ];
        for (cmd, args) in calls {
            match invoke(&h.window, cmd, args.clone()) {
                // Only the harmless answers may succeed: empty lists for
                // projects that do not exist.
                Ok(v) => prop_assert!(
                    ["list_history", "forget_project", "watch_stop"].contains(&cmd),
                    "{} accepted {}: {}", cmd, args, v
                ),
                Err(e) => prop_assert!(
                    !e.to_string().contains("panicked"),
                    "{} panicked on {}: {}", cmd, args, e
                ),
            }
        }
    }
}

/// The quoted names in the first `[ ... ]` after `start` in `text`.
fn quoted_list(text: &str, start: &str) -> Vec<String> {
    let from = text.find(start).expect(start);
    // The list after `=` (not the `&[&str]` of the type).
    let eq = from + text[from..].find('=').unwrap();
    let open = eq + text[eq..].find('[').unwrap();
    let close = open + text[open..].find(']').unwrap();
    let mut names: Vec<String> = text[open..close]
        .lines()
        .map(|l| l.split("//").next().unwrap().trim())
        .filter_map(|l| l.strip_prefix('"')?.split('"').next().map(str::to_string))
        .collect();
    names.sort();
    names
}

/// The isolation hook forwards only the commands it lists: one left out
/// works in the tests (they skip the hook) and fails in the app.
#[test]
fn isolation_hook_lists_every_command() {
    let built = quoted_list(include_str!("../build.rs"), "const COMMANDS");
    let hook = quoted_list(
        include_str!("../isolation/index.js"),
        "const COMMANDS = new Set(",
    );
    let mut listed: Vec<String> = COMMANDS.iter().map(|c| c.to_string()).collect();
    listed.sort();
    assert!(
        built.len() > 40,
        "parsed {} commands from build.rs",
        built.len()
    );
    assert_eq!(hook, built, "isolation/index.js and build.rs");
    assert_eq!(listed, built, "tests/ipc.rs and build.rs");
}
