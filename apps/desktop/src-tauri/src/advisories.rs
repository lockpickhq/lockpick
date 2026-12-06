// SPDX-License-Identifier: AGPL-3.0-only
//! The advisory base (F7): which one the scans use, and "Update base".
//!
//! The app shares the CLI's folder (`LOCKPICK_OSV_DIR`, else the system
//! cache folder), so a base installed by `lockpick db update` is used here
//! and the other way round. "Update base" downloads the published base and
//! its signature through the `advisory-db` switch of [`crate::net`] (off
//! until the user turns it on) and hands them to the function behind
//! `lockpick db update`, [`osvdb::install`]: minisign against the key built
//! into the engine, a base older than the installed or the built-in one
//! refused, nothing written unless every check passes. A scan uses the
//! installed base only after it verifies again.

use crate::error::{localized, Code};
use crate::net::{self, FeatureId, Net};
use anyhow::Result;
use lockpick_engine::osvdb::{self, AdvisoryDb, Outcome};
use lockpick_engine::{DbSource, ScanOptions};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime};
use tauri::Url;

/// A base older than this gets a warning (as in `lockpick doctor`).
pub const STALE_DAYS: u64 = 7;

/// `LOCKPICK_OSV_DIR`, else `<system cache folder>/lockpick/osv`: the
/// folder `lockpick db update` installs into.
pub fn dir() -> Option<PathBuf> {
    match std::env::var_os("LOCKPICK_OSV_DIR") {
        Some(d) if !d.is_empty() => Some(PathBuf::from(d)),
        _ => osvdb::default_dir(),
    }
}

/// The last verified load, kept while the file stays the same (checking
/// and decoding the full base takes a moment; every scan asks for it).
struct Cached {
    dir: PathBuf,
    stamp: (SystemTime, u64),
    db: Option<Arc<AdvisoryDb>>,
}

static CACHE: Mutex<Option<Cached>> = Mutex::new(None);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The installed base in `dir`, verified, or `None`: none installed, or one
/// that does not verify (never used; the scan says it used the built-in
/// base). Only verified content is ever cached.
fn installed_in(dir: &Path) -> Option<Arc<AdvisoryDb>> {
    let meta = std::fs::metadata(osvdb::store_path(dir)).ok()?;
    let stamp = (meta.modified().ok()?, meta.len());
    let mut cache = lock(&CACHE);
    if let Some(c) = cache.as_ref() {
        if c.dir == dir && c.stamp == stamp {
            return c.db.clone();
        }
    }
    let db = osvdb::load_installed(dir, osvdb::DB_PUBLIC_KEY)
        .ok()
        .flatten()
        .map(|s| Arc::new(AdvisoryDb::new(s)));
    *cache = Some(Cached {
        dir: dir.to_path_buf(),
        stamp,
        db: db.clone(),
    });
    db
}

/// What every scan of the app runs with: the installed base when there is
/// a valid one.
pub fn scan_options() -> ScanOptions {
    let mut o = ScanOptions::new();
    o.advisory_db = dir().and_then(|d| installed_in(&d));
    o
}

/// The base the scans use, for Settings.
#[derive(Clone, Debug, Serialize)]
pub struct DbStatus {
    pub source: DbSource,
    /// Unix seconds the base was built.
    pub generated: u64,
    /// `YYYY-MM-DD` (UTC).
    pub date: String,
    pub advisories: usize,
    pub age_days: u64,
    /// Older than [`STALE_DAYS`].
    pub stale: bool,
    /// An installed base that does not verify: it is not used.
    pub broken: bool,
}

fn status_in(dir: Option<&Path>) -> DbStatus {
    let db = dir.and_then(installed_in);
    let info = osvdb::info(db.as_deref());
    let broken = db.is_none() && dir.is_some_and(|d| osvdb::store_path(d).exists());
    let age_days = osvdb::now().saturating_sub(info.generated) / 86_400;
    DbStatus {
        source: info.source,
        generated: info.generated,
        date: info.date,
        advisories: info.advisories,
        age_days,
        stale: age_days > STALE_DAYS,
        broken,
    }
}

pub fn status() -> DbStatus {
    status_in(dir().as_deref())
}

#[derive(Clone, Debug, Serialize)]
pub struct DbUpdate {
    /// False: the published base is the one installed.
    pub installed: bool,
    pub status: DbStatus,
}

fn unreachable(detail: impl std::fmt::Display) -> anyhow::Error {
    localized(
        Code::Offline,
        format!("Could not download the advisory base: no connection, or GitHub did not answer ({detail}). Scans keep using the current base."),
        format!("Não deu para baixar a base de alertas: sem conexão, ou o GitHub não respondeu ({detail}). As varreduras continuam com a base atual."),
    )
}

fn refused(detail: impl std::fmt::Display) -> anyhow::Error {
    localized(
        Code::Other,
        format!(
            "The downloaded base was not installed: {detail}. Scans keep using the current base."
        ),
        format!(
            "A base baixada não foi instalada: {detail}. As varreduras continuam com a base atual."
        ),
    )
}

/// GETs `url` (on the feature's hosts only), at most `max` bytes.
async fn get(client: &reqwest::Client, url: &str, max: u64) -> Result<Vec<u8>> {
    let parsed: Url = url.parse()?;
    if !net::allowed(FeatureId::AdvisoryDb, &parsed) {
        return Err(refused(format!("{url} is outside the allowed hosts")));
    }
    let mut resp = client.get(url).send().await.map_err(unreachable)?;
    if !resp.status().is_success() {
        return Err(unreachable(format!("HTTP {}", resp.status().as_u16())));
    }
    let too_large = || refused(format!("the file is larger than {max} bytes"));
    if resp.content_length().is_some_and(|n| n > max) {
        return Err(too_large());
    }
    let mut out = Vec::new();
    while let Some(chunk) = resp.chunk().await.map_err(unreachable)? {
        if (out.len() + chunk.len()) as u64 > max {
            return Err(too_large());
        }
        out.extend_from_slice(&chunk);
    }
    Ok(out)
}

/// The published base and its signature.
async fn download() -> Result<(Vec<u8>, String)> {
    // The same TLS stack the updater installs (rustls with ring), whichever
    // of the two connects first. Deprecated only for lacking post-quantum
    // key exchange, as in the updater.
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
    let client = net::configure(FeatureId::AdvisoryDb)(reqwest::Client::builder())
        // No version: the request says nothing about this install.
        .user_agent("lockpick-desktop")
        .connect_timeout(Duration::from_secs(30))
        .timeout(Duration::from_secs(300))
        .build()?;
    let sig = get(
        &client,
        &format!("{}.minisig", osvdb::DB_URL),
        osvdb::MAX_SIG,
    )
    .await?;
    let bytes = get(&client, osvdb::DB_URL, osvdb::MAX_FILE).await?;
    let sig = String::from_utf8(sig).map_err(|_| refused("the signature is not text"))?;
    Ok((bytes, sig))
}

/// Checks and installs a downloaded pair, like `lockpick db update`.
fn install_in(dir: &Path, public_key: &str, bytes: &[u8], sig: &str) -> Result<DbUpdate> {
    let outcome =
        osvdb::install(dir, public_key, bytes, sig).map_err(|e| refused(format!("{e:#}")))?;
    Ok(DbUpdate {
        installed: matches!(outcome, Outcome::Installed { .. }),
        status: status_in(Some(dir)),
    })
}

/// "Update base": fails with `network-off` while the switch is off, and
/// stops (nothing written) when the user turns it off mid-download.
pub async fn update(net: &Net) -> Result<DbUpdate> {
    let dir = dir().ok_or_else(|| {
        refused("this system has no cache folder to keep it in (set LOCKPICK_OSV_DIR)")
    })?;
    let (bytes, sig) = net.run(FeatureId::AdvisoryDb, download()).await?;
    tauri::async_runtime::spawn_blocking(move || {
        install_in(&dir, osvdb::DB_PUBLIC_KEY, &bytes, &sig)
    })
    .await
    .map_err(|e| anyhow::anyhow!("{e}"))?
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine as _;

    /// A real minisign signature (the updater's test fixture), over other
    /// bytes and by another key: well formed, but it cannot verify a base.
    fn foreign_signature() -> String {
        let b64 = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/update/package.bin.sig"
        ))
        .unwrap();
        String::from_utf8(
            base64::engine::general_purpose::STANDARD
                .decode(b64.trim())
                .unwrap(),
        )
        .unwrap()
    }

    #[test]
    fn a_tampered_base_is_refused_and_nothing_is_written() {
        let tmp = tempfile::tempdir().unwrap();
        let before = status_in(Some(tmp.path()));
        assert_eq!(before.source, DbSource::Bundled);
        assert!(!before.broken);

        let mut bytes = b"LPDB\x01".to_vec();
        bytes.extend([0u8; 64]);
        for sig in [foreign_signature(), "not a signature".to_string()] {
            let e = install_in(tmp.path(), osvdb::DB_PUBLIC_KEY, &bytes, &sig).unwrap_err();
            let e = crate::error::AppError::from(e);
            assert!(e.en.contains("was not installed"), "{}", e.en);
            assert!(e.pt.contains("não foi instalada"), "{}", e.pt);
        }
        assert!(!osvdb::store_path(tmp.path()).exists());
        assert_eq!(status_in(Some(tmp.path())).source, DbSource::Bundled);
    }

    #[test]
    fn a_broken_install_is_reported_and_not_used() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(osvdb::store_path(tmp.path()), b"LPSG\x00\x00\x00\x00junk").unwrap();
        assert!(installed_in(tmp.path()).is_none());
        let s = status_in(Some(tmp.path()));
        assert!(s.broken);
        assert_eq!(s.source, DbSource::Bundled);
    }

    #[test]
    fn the_built_in_base_reports_its_age() {
        let s = status_in(None);
        assert_eq!(s.source, DbSource::Bundled);
        assert_eq!(s.generated, osvdb::embedded().generated);
        assert!(s.advisories > 0);
        assert_eq!(s.stale, s.age_days > STALE_DAYS);
    }
}
