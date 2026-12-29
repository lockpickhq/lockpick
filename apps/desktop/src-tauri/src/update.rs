// SPDX-License-Identifier: AGPL-3.0-only
//! Signed updates (D23), called only from Rust: the page has no updater
//! permission and cannot point it anywhere. The check is a plain `GET` of a
//! static file (no version, system or id in the URL or headers), through
//! the `updates` switch of [`crate::net`]. A package is installed only if
//! its minisign signature verifies against [`PUBLIC_KEY`] and names the
//! version the release file announced.

use crate::confirm::{self, Confirmer};
use crate::error::{localized, Code};
use crate::net::{self, FeatureId, Net};
use crate::store::{Store, UpdateChannel};
use anyhow::{bail, Context, Result};
use base64::Engine as _;
use serde::Serialize;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::ipc::Channel;
use tauri::{AppHandle, Emitter, Runtime, Url};
use tauri_plugin_updater::{Update, UpdaterExt};

/// The official release key (minisign, key id C02DE9E95179E4D2), as
/// `plugins.updater.pubkey` in tauri.conf.json has it (a test keeps them
/// equal). The same key signs the CLI's `SHA256SUMS.minisig`.
pub const PUBLIC_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEMwMkRFOUU5NTE3OUU0RDIKUldUUzVIbFI2ZWt0d0J4OXZ2UjRHd2VFUXovaWRuMjJOVGVKbGllaERHVXIxbU5DU0tjOXB5Z1MK";

/// The newest stable release's file (GitHub's "latest" skips pre-releases).
const STABLE: &str =
    "https://github.com/lockpickhq/lockpick-releases/releases/latest/download/latest.json";
/// The newest release of any kind: the release workflow refreshes it on
/// every tag.
const BETA: &str =
    "https://github.com/lockpickhq/lockpick-releases/releases/download/beta/latest.json";

pub fn endpoint(channel: UpdateChannel) -> &'static str {
    match channel {
        UpdateChannel::Stable => STABLE,
        UpdateChannel::Beta => BETA,
    }
}

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Clone, Debug, Serialize)]
pub struct UpdateInfo {
    pub version: String,
    pub date: Option<String>,
    pub notes: Option<String>,
    pub channel: UpdateChannel,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "stage", rename_all = "lowercase")]
pub enum UpdateProgress {
    Downloading { done: u64, total: Option<u64> },
    Verifying,
    Installing,
}

/// The update found by the last check, for `update_install`.
#[derive(Default)]
pub struct Updates {
    found: Mutex<Option<Update>>,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn bad_signature() -> anyhow::Error {
    localized(
        Code::Other,
        "The update's signature does not match the Lockpick key, so it was not installed.",
        "A assinatura da atualização não confere com a chave do Lockpick, então ela não foi instalada.",
    )
}

/// Checks `bytes` against a Tauri updater signature (base64 of a minisign
/// signature file): the key must sign them, prehashed, and the signed
/// comment must carry `version:<version>`. The plugin checks this too; this
/// is the same rule written where a test can hold it.
pub fn verify_package(
    bytes: &[u8],
    signature: &str,
    public_key: &str,
    version: &str,
) -> Result<()> {
    let b64 = base64::engine::general_purpose::STANDARD;
    let text = |s: &str| -> Result<String> { Ok(String::from_utf8(b64.decode(s.trim())?)?) };
    let pk = minisign_verify::PublicKey::decode(&text(public_key)?)
        .map_err(|e| anyhow::anyhow!("bad public key: {e}"))?;
    let sig = text(signature)
        .ok()
        .and_then(|t| minisign_verify::Signature::decode(&t).ok())
        .ok_or_else(bad_signature)?;
    pk.verify(bytes, &sig, false).map_err(|_| bad_signature())?;
    let signed = sig
        .trusted_comment()
        .split('\t')
        .find_map(|f| f.strip_prefix("version:"));
    if signed != Some(version) {
        return Err(bad_signature());
    }
    Ok(())
}

fn updater<R: Runtime>(
    app: &AppHandle<R>,
    channel: UpdateChannel,
) -> Result<tauri_plugin_updater::Updater> {
    let handle = app.clone();
    Ok(app
        .updater_builder()
        .on_before_exit(move || before_exit(&handle))
        .endpoints(vec![Url::parse(endpoint(channel))?])?
        .timeout(Duration::from_secs(60))
        .configure_client(net::configure(FeatureId::Updates))
        .build()?)
}

/// Runs just before the installer takes over (Windows). The plugin's own hook
/// cleans up on the thread of the install command, and the running app stayed
/// on "Installing" for good: clean up on the main thread instead, and never
/// wait on it for long.
fn before_exit<R: Runtime>(app: &AppHandle<R>) {
    let (done, wait) = std::sync::mpsc::channel();
    let handle = app.clone();
    let queued = app.run_on_main_thread(move || {
        crate::remote::clean_all();
        handle.cleanup_before_exit();
        let _ = done.send(());
    });
    if queued.is_ok() {
        let _ = wait.recv_timeout(Duration::from_secs(5));
    }
}

/// Looks for a newer release on the chosen channel. Fails with
/// `network-off` when updates are off.
pub async fn check<R: Runtime>(
    app: &AppHandle<R>,
    net: &Net,
    store: &Store,
    updates: &Updates,
) -> Result<Option<UpdateInfo>> {
    let channel = store.update_channel();
    net.run(FeatureId::Updates, async {
        let found = updater(app, channel)?.check().await?;
        let Some(u) = found else {
            *lock(&updates.found) = None;
            return Ok(None);
        };
        // The package must come from the same hosts (redirects are held to
        // them by the client).
        if !net::allowed(FeatureId::Updates, &u.download_url) {
            bail!("the update file points outside the allowed hosts");
        }
        let info = UpdateInfo {
            version: u.version.clone(),
            date: u.date.map(|d| d.to_string()),
            notes: u.body.clone(),
            channel,
        };
        *lock(&updates.found) = Some(u);
        Ok(Some(info))
    })
    .await
}

/// Downloads, checks and installs the update found. Rust asks the user in a
/// system dialog right before installing (S6): the page starting the
/// install is not enough.
pub async fn install<R: Runtime>(
    app: &AppHandle<R>,
    net: &Net,
    updates: &Updates,
    confirmer: &Confirmer,
    lang: lockpick_engine::Lang,
    on_progress: Channel<UpdateProgress>,
) -> Result<()> {
    let u = lock(&updates.found)
        .clone()
        .context("no update to install: check for updates first")?;
    net.run(FeatureId::Updates, async {
        let mut done = 0u64;
        let bytes = u
            .download(
                |n, total| {
                    done += n as u64;
                    let _ = on_progress.send(UpdateProgress::Downloading { done, total });
                },
                || {},
            )
            .await
            .map_err(|e| match e {
                tauri_plugin_updater::Error::Minisign(_)
                | tauri_plugin_updater::Error::SignedVersionMismatch { .. }
                | tauri_plugin_updater::Error::MissingSignedVersion => bad_signature(),
                e => e.into(),
            })?;
        let _ = on_progress.send(UpdateProgress::Verifying);
        verify_package(&bytes, &u.signature, PUBLIC_KEY, &u.version)?;
        let ask = confirmer.0.clone();
        let q = confirm::install_update(&u.version);
        let yes = tauri::async_runtime::spawn_blocking(move || ask.ask(&q, lang))
            .await
            .unwrap_or(false);
        if !yes {
            return Err(not_installed());
        }
        let _ = on_progress.send(UpdateProgress::Installing);
        // The installer is started from the main thread, which has the message
        // loop Windows' shell expects: from the command's thread the app
        // stayed on "Installing".
        let (done, result) = std::sync::mpsc::channel();
        app.run_on_main_thread(move || {
            let _ = done.send(u.install(bytes));
        })?;
        result.recv().context("the installer did not start")??;
        Ok(())
    })
    .await?;
    app.restart()
}

/// The user said no to installing (S6).
pub fn not_installed() -> anyhow::Error {
    localized(
        Code::Cancelled,
        "The update was not installed. You can install it later in Settings.",
        "A atualização não foi instalada. Você pode instalar depois em Configurações.",
    )
}

/// With updates on: checks at start-up and every 24 h (and again when the
/// switch changes), and tells the page with `update-available`.
pub async fn background<R: Runtime>(
    app: AppHandle<R>,
    net: Arc<Net>,
    store: Arc<Store>,
    updates: Arc<Updates>,
) {
    loop {
        if net.enabled(FeatureId::Updates) {
            if let Ok(Some(info)) = check(&app, &net, &store, &updates).await {
                let _ = app.emit_to("main", "update-available", info);
            }
        }
        tokio::select! {
            _ = tokio::time::sleep(DAY) => {}
            _ = net.changed() => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/update");

    fn fixture(name: &str) -> String {
        std::fs::read_to_string(format!("{FIXTURES}/{name}")).unwrap()
    }

    #[test]
    fn public_key_is_the_configured_one() {
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(conf["plugins"]["updater"]["pubkey"], PUBLIC_KEY);
        assert_eq!(conf["plugins"]["updater"]["requireSignedVersion"], true);
        // No endpoint in the config: Rust picks it, with no placeholders.
        assert!(conf["plugins"]["updater"].get("endpoints").is_none());
        for c in [UpdateChannel::Stable, UpdateChannel::Beta] {
            let url: Url = endpoint(c).parse().unwrap();
            assert!(net::allowed(FeatureId::Updates, &url));
            assert!(url.query().is_none() && !endpoint(c).contains("{{"));
        }
    }

    #[test]
    fn signed_package_verifies() {
        let pk = fixture("test.pub").trim().to_string();
        let data = std::fs::read(format!("{FIXTURES}/package.bin")).unwrap();
        verify_package(&data, &fixture("package.bin.sig"), &pk, "9.9.9").unwrap();
    }

    #[test]
    fn swapped_or_wrong_signatures_are_refused() {
        let pk = fixture("test.pub").trim().to_string();
        let data = std::fs::read(format!("{FIXTURES}/package.bin")).unwrap();
        let good = fixture("package.bin.sig");
        // Signed by another key.
        assert!(
            verify_package(&data, &fixture("package.bin.other-key.sig"), &pk, "9.9.9").is_err()
        );
        // Right key, other bytes (a swapped package).
        let mut tampered = data.clone();
        tampered[0] ^= 1;
        assert!(verify_package(&tampered, &good, &pk, "9.9.9").is_err());
        // Right package, announced as another version.
        assert!(verify_package(&data, &good, &pk, "10.0.0").is_err());
        // The official key did not sign the test package.
        assert!(verify_package(&data, &good, PUBLIC_KEY, "9.9.9").is_err());
        assert!(verify_package(&data, "not base64", &pk, "9.9.9").is_err());
    }
}
