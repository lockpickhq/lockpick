// SPDX-License-Identifier: AGPL-3.0-only
//! D26: with every network feature off, a whole session makes 0
//! connections. The process is pointed at a local proxy that counts every
//! connection it gets; turning updates and then "Update base" on at the
//! end proves the proxy does see the app's traffic (and only to the listed
//! host).

use lockpick_desktop_lib::confirm::{Confirmer, Fixed};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{get_ipc_response, mock_builder, INVOKE_KEY};
use tauri::webview::InvokeRequest;
use tauri::{Manager, WebviewWindowBuilder};

/// Accepts connections forever and keeps each one's first line
/// (`CONNECT host:443 HTTP/1.1` for HTTPS through a proxy), then refuses it.
fn proxy() -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = format!("http://{}", listener.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    std::thread::spawn(move || {
        for conn in listener.incoming().flatten() {
            let mut line = String::new();
            let _ = conn.set_read_timeout(Some(Duration::from_secs(5)));
            let _ = BufReader::new(&conn).read_line(&mut line);
            log.lock().unwrap().push(line.trim().to_string());
            let _ = (&conn).write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n");
        }
    });
    (addr, seen)
}

fn local_url() -> &'static str {
    if cfg!(windows) {
        "http://tauri.localhost"
    } else {
        "tauri://localhost"
    }
}

#[test]
fn zero_connections_with_everything_off() {
    let (addr, seen) = proxy();
    for v in [
        "HTTPS_PROXY",
        "https_proxy",
        "HTTP_PROXY",
        "http_proxy",
        "ALL_PROXY",
        "all_proxy",
    ] {
        std::env::set_var(v, &addr);
    }
    for v in ["NO_PROXY", "no_proxy"] {
        std::env::remove_var(v);
    }
    let data = tempfile::tempdir().unwrap();
    std::env::set_var("LOCKPICK_DATA_DIR", data.path());
    // A user who already answered "no" (the first-run question); the
    // advisory base switch was never asked about, so it is off too.
    std::fs::write(
        data.path().join("settings.json"),
        r#"{"backup_days":30,"net":{"updates":false}}"#,
    )
    .unwrap();
    // "Update base" installs here, never in the user's cache folder.
    let osv = tempfile::tempdir().unwrap();
    std::env::set_var("LOCKPICK_OSV_DIR", osv.path());

    // The user says yes to every native question (S6: turning a network
    // feature on asks first); a real dialog would wait forever in CI.
    let mut app = lockpick_desktop_lib::builder(mock_builder(), Vec::new())
        .manage(Confirmer(Arc::new(Fixed(true))))
        .build(tauri::generate_context!())
        .unwrap();
    #[allow(deprecated)] // one iteration, not a loop
    app.run_iteration(|_, _| {});
    let w = match app.get_webview_window("main") {
        Some(w) => w,
        None => WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap(),
    };
    let invoke = |cmd: &str, args: Value| -> Result<Value, Value> {
        get_ipc_response(
            &w,
            InvokeRequest {
                cmd: cmd.into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: local_url().parse().unwrap(),
                body: InvokeBody::Json(args),
                headers: Default::default(),
                invoke_key: INVOKE_KEY.to_string(),
            },
        )
        .map(|b| b.deserialize::<Value>().unwrap())
    };

    // A session: start-up, the example, a preview, history, settings, the
    // privacy panel and the update commands.
    invoke("window_ready", json!({})).unwrap();
    invoke("app_info", json!({})).unwrap();
    let info = invoke("open_example", json!({})).unwrap();
    let path = info["path"].as_str().unwrap().to_string();
    invoke("inspect_folder", json!({ "path": path })).unwrap();
    invoke(
        "fix_preview",
        json!({ "path": path, "ruleId": "LP-STRIPE-001" }),
    )
    .unwrap();
    invoke("list_projects", json!({})).unwrap();
    invoke("backup_status", json!({})).unwrap();
    invoke("update_set_channel", json!({ "channel": "beta" })).unwrap();
    let list = invoke("privacy_list", json!({})).unwrap();
    assert_eq!(list[0]["id"], "updates");
    assert_eq!(list[0]["enabled"], false);
    assert_eq!(list[0]["asked"], true);
    assert_eq!(list[0]["hosts"][0], "github.com");
    let e = invoke("update_check", json!({})).unwrap_err();
    assert_eq!(e["code"], "network-off", "{e}");
    assert_eq!(list[1]["id"], "advisory-db");
    assert_eq!(list[1]["enabled"], false);
    assert_eq!(list[1]["asked"], false);
    assert_eq!(list[1]["hosts"][0], "github.com");
    let db = invoke("db_status", json!({})).unwrap();
    assert_eq!(db["source"], "bundled", "{db}");
    let e = invoke("db_update", json!({})).unwrap_err();
    assert_eq!(e["code"], "network-off", "{e}");
    // Background tasks (the update loop, backups) get their chance.
    std::thread::sleep(Duration::from_secs(2));
    assert!(
        seen.lock().unwrap().is_empty(),
        "connections with everything off: {:?}",
        seen.lock().unwrap()
    );

    // Positive control: with updates on, the check goes out through the
    // proxy, to the listed host only.
    invoke("privacy_set", json!({ "id": "updates", "enabled": true })).unwrap();
    assert!(invoke("update_check", json!({})).is_err());
    let lines = seen.lock().unwrap().clone();
    assert!(
        !lines.is_empty(),
        "the proxy saw nothing: the test proves nothing"
    );
    for l in &lines {
        assert!(l.starts_with("CONNECT github.com:443 "), "{l}");
    }
    invoke("privacy_set", json!({ "id": "updates", "enabled": false })).unwrap();

    // The same for "Update base": out through the proxy, to github.com only,
    // and with the download refused nothing is installed.
    seen.lock().unwrap().clear();
    invoke(
        "privacy_set",
        json!({ "id": "advisory-db", "enabled": true }),
    )
    .unwrap();
    let e = invoke("db_update", json!({})).unwrap_err();
    assert_eq!(e["code"], "offline", "{e}");
    let lines = seen.lock().unwrap().clone();
    assert!(!lines.is_empty(), "the proxy saw nothing for db_update");
    for l in &lines {
        assert!(l.starts_with("CONNECT github.com:443 "), "{l}");
    }
    assert_eq!(std::fs::read_dir(osv.path()).unwrap().count(), 0);
    invoke(
        "privacy_set",
        json!({ "id": "advisory-db", "enabled": false }),
    )
    .unwrap();
    std::fs::remove_dir_all(&path).unwrap();
}
