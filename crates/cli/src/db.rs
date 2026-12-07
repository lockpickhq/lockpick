// SPDX-License-Identifier: AGPL-3.0-only
//! `lockpick db` (M-O1): the OSV advisory base.
//!
//! `lockpick db update` downloads the full base the osv-db workflow
//! publishes every day, checks its minisign signature against the key built
//! into this binary ([`osvdb::DB_PUBLIC_KEY`]) and installs it in the system
//! cache folder. It refuses, and keeps what is installed, when the download
//! fails, the signature does not verify, or the base is not newer than the
//! one installed (a replayed old base). `--file` installs a base downloaded
//! by other means, with the same checks.
//!
//! Every scan verifies the installed base again before using it; one that
//! does not verify is ignored with a warning, never used.

use anyhow::{bail, Context, Result};
use lockpick_engine::osvdb::{self, AdvisoryDb, Snapshot};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// `LOCKPICK_OSV_DIR`, else `<system cache folder>/lockpick/osv`.
pub fn dir(env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    match env("LOCKPICK_OSV_DIR") {
        Some(d) if !d.is_empty() => Some(PathBuf::from(d)),
        _ => osvdb::default_dir(),
    }
}

/// The installed base, if any, verified.
pub enum Installed {
    None,
    Ok(Snapshot),
    /// There is one, but it does not verify: never used.
    Bad(String),
}

pub fn installed(dir: Option<&Path>, public_key: &str) -> Installed {
    let Some(dir) = dir else {
        return Installed::None;
    };
    match osvdb::load_installed(dir, public_key) {
        Ok(None) => Installed::None,
        Ok(Some(s)) => Installed::Ok(s),
        Err(e) => Installed::Bad(format!("{e:#}")),
    }
}

/// The installed base for a scan, or `None` (built-in base only). A base
/// that does not verify is reported on stderr and not used.
pub fn for_scan(
    env: &dyn Fn(&str) -> Option<String>,
    lang: lockpick_engine::Lang,
) -> Option<Arc<AdvisoryDb>> {
    match installed(dir(env).as_deref(), osvdb::DB_PUBLIC_KEY) {
        Installed::None => None,
        Installed::Ok(s) => Some(Arc::new(AdvisoryDb::new(s))),
        Installed::Bad(e) => {
            let msg = crate::render::t(
                lang,
                &format!("warning: the installed advisory base was not used ({e}); scanning with the built-in one. Run: lockpick db update"),
                &format!("aviso: a base de alertas instalada não foi usada ({e}); usando a embutida. Rode: lockpick db update"),
            );
            eprintln!("{}", crate::render::clean(&msg));
            None
        }
    }
}

/// Verify and install (shared with the desktop app's "Update base").
pub use osvdb::{install, Outcome};

fn read_limited(path: &Path, max: u64) -> Result<Vec<u8>> {
    let meta = std::fs::metadata(path).with_context(|| format!("reading {}", path.display()))?;
    if meta.len() > max {
        bail!("{} is larger than {} bytes", path.display(), max);
    }
    std::fs::read(path).with_context(|| format!("reading {}", path.display()))
}

/// Downloads the published base and its signature, then [`install`]s it.
pub fn update(dir: &Path, file: Option<&Path>, sig: Option<&Path>) -> Result<Outcome> {
    let (bytes, minisig) = match file {
        Some(f) => {
            let sig = match sig {
                Some(s) => s.to_path_buf(),
                None => {
                    let mut s = f.as_os_str().to_owned();
                    s.push(".minisig");
                    PathBuf::from(s)
                }
            };
            (
                read_limited(f, osvdb::MAX_FILE)?,
                read_limited(&sig, osvdb::MAX_SIG)?,
            )
        }
        None => {
            let tmp = tempfile::tempdir()?;
            let db = tmp.path().join("lockpick-osv.lpdb");
            let sig = tmp.path().join("lockpick-osv.lpdb.minisig");
            crate::update::download(&format!("{}.minisig", osvdb::DB_URL), &sig, osvdb::MAX_SIG)?;
            crate::update::download(osvdb::DB_URL, &db, osvdb::MAX_FILE)?;
            (
                read_limited(&db, osvdb::MAX_FILE)?,
                read_limited(&sig, osvdb::MAX_SIG)?,
            )
        }
    };
    let minisig = String::from_utf8(minisig).context("the signature is not text")?;
    install(dir, osvdb::DB_PUBLIC_KEY, &bytes, &minisig)
}

/// Whole days since `generated`.
pub fn age_days(generated: u64) -> u64 {
    osvdb::now().saturating_sub(generated) / 86_400
}

/// A base older than this is called stale (doctor, status).
pub const STALE_DAYS: u64 = 7;
