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

/// What an install did.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Installed {
        generated: u64,
        advisories: usize,
        previous: Option<u64>,
    },
    /// The offered base is the one installed.
    UpToDate { generated: u64 },
}

/// Verifies `bytes` with `minisig` and installs it in `dir`, unless it is
/// not newer than what is there. Nothing is written unless all checks pass.
pub fn install(dir: &Path, public_key: &str, bytes: &[u8], minisig: &str) -> Result<Outcome> {
    let snap = osvdb::verify(bytes, minisig, public_key)?;
    if snap.kind != osvdb::Kind::Full {
        bail!("this is the {} base, not the full one", snap.kind.name());
    }
    let previous = match installed(Some(dir), public_key) {
        Installed::Ok(s) => Some(s.generated),
        // A broken or missing install is replaced by any valid base.
        Installed::None | Installed::Bad(_) => None,
    };
    if let Some(p) = previous {
        if snap.generated == p {
            return Ok(Outcome::UpToDate { generated: p });
        }
        if snap.generated < p {
            bail!(
                "the offered base ({}) is older than the installed one ({}); refusing to go back",
                osvdb::date(snap.generated),
                osvdb::date(p)
            );
        }
    }
    let builtin = osvdb::embedded().generated;
    if snap.generated < builtin {
        bail!(
            "the offered base ({}) is older than the one built into this lockpick ({})",
            osvdb::date(snap.generated),
            osvdb::date(builtin)
        );
    }
    osvdb::store(dir, bytes, minisig)?;
    Ok(Outcome::Installed {
        generated: snap.generated,
        advisories: snap.advisories.len(),
        previous,
    })
}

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

#[cfg(test)]
mod tests {
    use super::*;
    use osvdb::{Kind, Snapshot};

    fn keypair() -> (String, impl Fn(&[u8], &str) -> String) {
        let kp = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
        let pk = kp.pk.to_base64();
        let sk = kp.sk;
        let sign = move |data: &[u8], comment: &str| {
            minisign::sign(None, &sk, std::io::Cursor::new(data), Some(comment), None)
                .unwrap()
                .to_string()
        };
        (pk, sign)
    }

    fn base(generated: u64, kind: Kind) -> Snapshot {
        Snapshot {
            generated,
            kind,
            advisories: osvdb::from_osv_json(
                r#"{"id":"GHSA-x","affected":[{"package":{"ecosystem":"npm","name":"left-pad"},"ranges":[{"type":"SEMVER","events":[{"introduced":"0"},{"fixed":"1.3.0"}]}]}]}"#,
            ),
        }
    }

    fn zstd(raw: &[u8]) -> Vec<u8> {
        ruzstd::encoding::compress_to_vec(raw, ruzstd::encoding::CompressionLevel::Fastest)
    }

    fn signed(s: &Snapshot, sign: &impl Fn(&[u8], &str) -> String) -> (Vec<u8>, String) {
        let f = s.to_file(zstd);
        let sig = sign(&f, &s.trusted_comment());
        (f, sig)
    }

    #[test]
    fn installs_a_newer_signed_base_and_refuses_the_rest() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let (pk, sign) = keypair();
        let t0 = osvdb::embedded().generated + 86_400;

        let (f1, s1) = signed(&base(t0, Kind::Full), &sign);
        assert!(matches!(
            install(dir, &pk, &f1, &s1).unwrap(),
            Outcome::Installed { previous: None, .. }
        ));
        assert!(matches!(installed(Some(dir), &pk), Installed::Ok(s) if s.generated == t0));
        assert_eq!(
            install(dir, &pk, &f1, &s1).unwrap(),
            Outcome::UpToDate { generated: t0 }
        );

        // A bad signature: refused, the installed base stays.
        let (f2, _) = signed(&base(t0 + 86_400, Kind::Full), &sign);
        assert!(install(dir, &pk, &f2, &s1).is_err());
        // Signed with another key (as anyone but the release machine would).
        let (_, other) = keypair();
        let (f3, s3) = signed(&base(t0 + 86_400, Kind::Full), &other);
        assert!(install(dir, &pk, &f3, &s3).is_err());
        // Signed, but older than the installed one (a replay).
        let (f4, s4) = signed(&base(t0 - 3600, Kind::Full), &sign);
        let e = install(dir, &pk, &f4, &s4).unwrap_err().to_string();
        assert!(e.contains("older"), "{e}");
        // Signed, but the top base, not the full one.
        let (f5, s5) = signed(&base(t0 + 86_400, Kind::Top), &sign);
        assert!(install(dir, &pk, &f5, &s5).is_err());
        assert!(matches!(installed(Some(dir), &pk), Installed::Ok(s) if s.generated == t0));

        // Signed and newer: replaces it.
        let (f6, s6) = signed(&base(t0 + 86_400, Kind::Full), &sign);
        assert_eq!(
            install(dir, &pk, &f6, &s6).unwrap(),
            Outcome::Installed {
                generated: t0 + 86_400,
                advisories: 1,
                previous: Some(t0)
            }
        );
    }

    #[test]
    fn older_than_the_built_in_base_is_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let (pk, sign) = keypair();
        let (f, s) = signed(
            &base(osvdb::embedded().generated - 86_400, Kind::Full),
            &sign,
        );
        assert!(install(tmp.path(), &pk, &f, &s).is_err());
        assert!(matches!(installed(Some(tmp.path()), &pk), Installed::None));
    }

    #[test]
    fn a_tampered_install_is_not_used() {
        let tmp = tempfile::tempdir().unwrap();
        let (pk, sign) = keypair();
        let (f, s) = signed(&base(osvdb::embedded().generated + 1, Kind::Full), &sign);
        install(tmp.path(), &pk, &f, &s).unwrap();
        let p = osvdb::store_path(tmp.path());
        let mut b = std::fs::read(&p).unwrap();
        let n = b.len() - 1;
        b[n] ^= 1;
        std::fs::write(&p, b).unwrap();
        assert!(matches!(
            installed(Some(tmp.path()), &pk),
            Installed::Bad(_)
        ));
        // Any valid base replaces a broken one.
        let (f2, s2) = signed(&base(osvdb::embedded().generated + 2, Kind::Full), &sign);
        assert!(install(tmp.path(), &pk, &f2, &s2).is_ok());
    }
}
