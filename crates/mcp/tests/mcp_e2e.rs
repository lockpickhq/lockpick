// SPDX-License-Identifier: AGPL-3.0-only
//! End to end over the real protocol: an MCP client talks to the server
//! through a pipe, on a copy of `examples/next-supabase-vulnerable`.

use lockpick_engine::Lang;
use lockpick_mcp::{LockpickServer, Workspace};
use rmcp::model::{CallToolRequestParams, CallToolResult, ClientConfig};
use rmcp::service::RunningService;
use rmcp::{ClientHandler, RoleClient, ServiceExt};
use serde_json::{json, Value};
use std::path::Path;

#[derive(Clone, Default)]
struct Client;

impl ClientHandler for Client {
    fn get_info(&self) -> ClientConfig {
        ClientConfig::default()
    }
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let dest = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &dest);
        } else {
            std::fs::copy(e.path(), dest).unwrap();
        }
    }
}

fn example() -> tempfile::TempDir {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/next-supabase-vulnerable");
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&src, dir.path());
    dir
}

async fn connect(root: &Path) -> RunningService<RoleClient, Client> {
    let (server_io, client_io) = tokio::io::duplex(1 << 20);
    let server = LockpickServer::new(Workspace::new(root, Lang::En).unwrap());
    tokio::spawn(async move {
        let running = server.serve(server_io).await.unwrap();
        let _ = running.waiting().await;
    });
    Client.serve(client_io).await.unwrap()
}

async fn call(
    client: &RunningService<RoleClient, Client>,
    tool: &'static str,
    args: Value,
) -> (bool, Value) {
    let params = CallToolRequestParams::new(tool).with_arguments(args.as_object().unwrap().clone());
    let r: CallToolResult = client.call_tool(params).await.unwrap();
    (
        r.is_error == Some(true),
        r.structured_content.unwrap_or(Value::Null),
    )
}

fn read_tree(dir: &Path, out: &mut Vec<(String, Vec<u8>)>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap())
        .collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        if e.file_type().unwrap().is_dir() {
            read_tree(&e.path(), out);
        } else {
            out.push((
                e.path().display().to_string(),
                std::fs::read(e.path()).unwrap(),
            ));
        }
    }
}

#[tokio::test(flavor = "current_thread")]
async fn lists_tools_with_safety_annotations_and_prompts() {
    let dir = example();
    let client = connect(dir.path()).await;
    let info = client.peer_info().unwrap();
    assert!(info.instructions.as_deref().unwrap().contains("verify"));

    let tools = client.list_all_tools().await.unwrap();
    let mut names: Vec<&str> = tools.iter().map(|t| t.name.as_ref()).collect();
    names.sort();
    assert_eq!(
        names,
        [
            "diff_since",
            "explain",
            "fix_apply",
            "fix_preview",
            "scan",
            "verify"
        ]
    );
    for t in &tools {
        let a = t.annotations.as_ref().unwrap();
        if t.name == "fix_apply" {
            assert_eq!(a.read_only_hint, Some(false));
            assert_eq!(a.destructive_hint, Some(true));
            let schema = serde_json::to_string(&t.input_schema).unwrap();
            assert!(schema.contains("confirm") && schema.contains("token"));
        } else {
            assert_eq!(a.read_only_hint, Some(true), "{}", t.name);
        }
        assert!(t.output_schema.is_none() || t.name != "fix_apply");
    }
    let prompts = client.list_all_prompts().await.unwrap();
    let mut p: Vec<&str> = prompts.iter().map(|p| p.name.as_ref()).collect();
    p.sort();
    assert_eq!(p, ["before-done", "security-review"]);
    client.cancel().await.unwrap();
}

#[tokio::test(flavor = "current_thread")]
async fn scan_preview_confirm_apply_verify() {
    let dir = example();
    let client = connect(dir.path()).await;

    let (err, scan) = call(&client, "scan", json!({})).await;
    assert!(!err, "{scan}");
    assert_eq!(scan["ok"], false);
    assert!(scan["counts"]["critical"].as_u64().unwrap() > 0);
    let text = scan.to_string();
    assert!(
        !text.contains("TG9ja3BpY2tEZW1vRmFrZVNpZ25hdHVyZU5vdFJlYWw"),
        "a secret leaked into the scan output"
    );
    // Enabling RLS on a table: a fix the engine always writes for the example.
    let group = scan["groups"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["rule_id"] == "LP-SUPA-001")
        .expect("the example has a table without RLS");
    assert_eq!(group["fixable"], true);
    let rule = group["rule_id"].as_str().unwrap().to_string();
    let fp = group["locations"][0]["fingerprint"]
        .as_str()
        .unwrap()
        .to_string();

    let (err, ex) = call(&client, "explain", json!({ "fingerprint": fp })).await;
    assert!(!err, "{ex}");
    assert_eq!(ex["rule_id"], rule.as_str());
    assert!(!ex["finding"]["snippet"].as_array().unwrap().is_empty());

    let before = {
        let mut v = Vec::new();
        read_tree(dir.path(), &mut v);
        v
    };
    let (err, preview) = call(&client, "fix_preview", json!({ "rules": [rule] })).await;
    assert!(!err, "{preview}");
    let token = preview["token"].as_str().unwrap().to_string();
    assert_eq!(token.len(), 32);
    assert!(!preview["files"].as_array().unwrap().is_empty());
    let check = &preview["verified"][0];
    assert!(
        check["after"].as_u64() < check["before"].as_u64(),
        "{preview}"
    );
    assert!(!preview
        .to_string()
        .contains("TG9ja3BpY2tEZW1vRmFrZVNpZ25hdHVyZU5vdFJlYWw"));

    // No confirmation, a wrong token: nothing is written.
    let (err, out) = call(
        &client,
        "fix_apply",
        json!({ "token": token, "confirm": false }),
    )
    .await;
    assert!(err, "{out}");
    let (err, out) = call(
        &client,
        "fix_apply",
        json!({ "token": "0".repeat(32), "confirm": true }),
    )
    .await;
    assert!(err, "{out}");
    let mut after = Vec::new();
    read_tree(dir.path(), &mut after);
    assert_eq!(before, after, "the project changed without confirmation");

    // The user takes a moment to approve. The RLS fix names its migration
    // after the current second, so a plan rebuilt now would differ: what is
    // written must be the previewed plan, not a new one.
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let (err, applied) = call(
        &client,
        "fix_apply",
        json!({ "token": token, "confirm": true }),
    )
    .await;
    assert!(!err, "{applied}");
    assert!(!applied["files"].as_array().unwrap().is_empty());
    assert!(!applied["tx_id"].as_str().unwrap().is_empty());

    // The token is spent.
    let (err, _) = call(
        &client,
        "fix_apply",
        json!({ "token": token, "confirm": true }),
    )
    .await;
    assert!(err);

    let (err, after) = call(&client, "scan", json!({ "rules": [rule] })).await;
    assert!(!err);
    assert!(after["groups"].as_array().unwrap().is_empty(), "{after}");

    let (err, v) = call(&client, "verify", json!({})).await;
    assert!(!err, "{v}");
    assert_eq!(
        v["ok"], false,
        "the example has holes with no automatic fix"
    );
    assert!(v["blocking_total"].as_u64().unwrap() > 0);
    client.cancel().await.unwrap();
}

#[tokio::test(flavor = "current_thread")]
async fn preview_is_refused_when_files_change_before_apply() {
    let dir = example();
    let client = connect(dir.path()).await;
    let (_, preview) = call(&client, "fix_preview", json!({})).await;
    let token = preview["token"].as_str().unwrap().to_string();
    let file = preview["files"][0]["file"].as_str().unwrap().to_string();
    let path = dir.path().join(&file);
    let mut text = std::fs::read_to_string(&path).unwrap();
    text.push_str("\n// edited after the preview\n");
    std::fs::write(&path, &text).unwrap();

    let (err, out) = call(
        &client,
        "fix_apply",
        json!({ "token": token, "confirm": true }),
    )
    .await;
    assert!(err, "{out}");
    assert!(out["error"].as_str().unwrap().contains("changed"));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    client.cancel().await.unwrap();
}

#[tokio::test(flavor = "current_thread")]
async fn tools_refuse_paths_outside_the_project() {
    let dir = example();
    let client = connect(dir.path()).await;
    for tool in ["scan", "verify", "fix_preview"] {
        for path in ["..", "../..", "/", "C:\\", "lib/../.."] {
            let (err, out) = call(&client, tool, json!({ "path": path })).await;
            assert!(err, "{tool} {path}: {out}");
        }
    }
    let (err, _) = call(&client, "scan", json!({ "path": "lib" })).await;
    assert!(!err);
    client.cancel().await.unwrap();
}
