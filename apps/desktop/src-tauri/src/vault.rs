// SPDX-License-Identifier: AGPL-3.0-only
//! Encryption for fix backups (D28) and fix journals (S1). Both hold the
//! files a fix changes, secrets included, so they never rest on disk in
//! clear text.
//!
//! One random 256-bit key per user, kept in the system keychain (Windows
//! Credential Manager, macOS Keychain, Secret Service on Linux). Where there
//! is no keychain, the key lives in a file only the user can read. That is
//! never silent (S4): [`Vault::status`] says which key seals new backups and
//! why the keychain was not used, Settings shows it, and every sealed file
//! records which of the two keys sealed it, so a backup made while the
//! keychain was away still opens once it is back, and the other way round.
//!
//! Each file is sealed with XChaCha20-Poly1305 under a fresh nonce, bound to
//! its id (backups) or to its project and transaction (journals): a file
//! copied over another one does not open.

use anyhow::{bail, Context, Result};
use chacha20poly1305::aead::{Aead, AeadCore, KeyInit, OsRng, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use lockpick_engine::fix::KeyUnavailable;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// v0.3: `MAGIC_V1 || nonce || ciphertext`, key not recorded.
const MAGIC_V1: &[u8; 4] = b"LPB1";
/// S4: `MAGIC || store || nonce || ciphertext`, `store` being
/// [`KeyStore::byte`].
const MAGIC: &[u8; 4] = b"LPB2";
const NONCE: usize = 24;
const SERVICE: &str = "com.getlockpick.desktop";
const ACCOUNT: &str = "backup-key";
const KEY_FILE: &str = "backup.key";

/// Where a key lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum KeyStore {
    /// The operating system's keychain.
    System,
    /// A file in the app's data folder, readable only by the user: the
    /// keychain was not available.
    File,
}

impl KeyStore {
    fn byte(self) -> u8 {
        match self {
            KeyStore::System => b's',
            KeyStore::File => b'f',
        }
    }

    fn from_byte(b: u8) -> Option<Self> {
        match b {
            b's' => Some(KeyStore::System),
            b'f' => Some(KeyStore::File),
            _ => None,
        }
    }
}

/// Which key seals new files, and why, for Settings (S4).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct VaultStatus {
    pub key_store: KeyStore,
    /// Why the keychain was not used, in the system's words; `None` when it
    /// was, or when this build does not use it (tests).
    pub keychain_error: Option<String>,
}

pub struct Vault {
    /// Data folder of the app, for the key file.
    dir: PathBuf,
    /// Try the system keychain first.
    use_keychain: bool,
    /// The keychain's key, or why there is none.
    system: OnceLock<std::result::Result<Key, String>>,
    file: OnceLock<Key>,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    let s = s.trim();
    if s.len() % 2 != 0 {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok())
        .collect()
}

fn to_key(bytes: &[u8]) -> Option<Key> {
    (bytes.len() == 32).then(|| *Key::from_slice(bytes))
}

/// Restricts a file (or folder) to its owner on Unix. Windows keeps the
/// data folder under the user's profile, which only they can read.
pub fn owner_only(path: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = if path.is_dir() { 0o700 } else { 0o600 };
        fs::set_permissions(path, fs::Permissions::from_mode(mode))
            .with_context(|| format!("restricting {}", path.display()))?;
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

/// The keychain, behind a function so tests can make it fail (S4).
type Keychain = fn() -> Result<Key>;

fn system_keychain() -> Result<Key> {
    let entry = keyring::Entry::new(SERVICE, ACCOUNT)?;
    match entry.get_password() {
        Ok(s) => match unhex(&s).as_deref().and_then(to_key) {
            Some(k) => Ok(k),
            None => bail!("the backup key in the keychain is damaged"),
        },
        Err(keyring::Error::NoEntry) => {
            let key = XChaCha20Poly1305::generate_key(&mut OsRng);
            entry.set_password(&hex(&key))?;
            // Read it back: some stores accept a write and drop it.
            match unhex(&entry.get_password()?).as_deref().and_then(to_key) {
                Some(k) if k == key => Ok(k),
                _ => bail!("the keychain did not keep the backup key"),
            }
        }
        Err(e) => Err(e.into()),
    }
}

impl Vault {
    /// The key comes from the system keychain when there is one.
    pub fn system(dir: PathBuf) -> Self {
        Vault {
            dir,
            use_keychain: true,
            system: OnceLock::new(),
            file: OnceLock::new(),
        }
    }

    /// Key file only: tests, and builds that must not touch the keychain.
    #[cfg_attr(not(debug_assertions), allow(dead_code))]
    pub fn file_only(dir: PathBuf) -> Self {
        Vault {
            dir,
            use_keychain: false,
            system: OnceLock::new(),
            file: OnceLock::new(),
        }
    }

    /// Tests: a keychain that answers with `keychain`.
    #[cfg(test)]
    fn with_keychain(dir: PathBuf, keychain: Keychain) -> Self {
        let v = Vault::system(dir);
        let _ = v.system.set(keychain().map_err(|e| format!("{e:#}")));
        v
    }

    fn system_key(&self) -> std::result::Result<&Key, &str> {
        if !self.use_keychain {
            return Err("");
        }
        let k: Keychain = system_keychain;
        self.system
            .get_or_init(|| k().map_err(|e| format!("{e:#}")))
            .as_ref()
            .map_err(String::as_str)
    }

    fn key_path(&self) -> PathBuf {
        self.dir.join(KEY_FILE)
    }

    /// The file key; created only when `create` (to seal), never to open.
    fn file_key(&self, create: bool) -> Result<Option<&Key>> {
        if let Some(k) = self.file.get() {
            return Ok(Some(k));
        }
        let path = self.key_path();
        let key = match fs::read_to_string(&path) {
            Ok(s) => unhex(&s)
                .as_deref()
                .and_then(to_key)
                .context("the backup key file is damaged")?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && create => {
                fs::create_dir_all(&self.dir)?;
                owner_only(&self.dir)?;
                let key = XChaCha20Poly1305::generate_key(&mut OsRng);
                let tmp = path.with_extension("tmp");
                fs::write(&tmp, hex(&key))?;
                owner_only(&tmp)?;
                fs::rename(&tmp, &path)?;
                key
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e).context("reading the backup key file"),
        };
        Ok(Some(self.file.get_or_init(|| key)))
    }

    /// The key that seals new files: the keychain's, else the file's.
    fn sealing_key(&self) -> Result<(&Key, KeyStore)> {
        match self.system_key() {
            Ok(k) => Ok((k, KeyStore::System)),
            Err(_) => Ok((
                self.file_key(true)?.context("no backup key")?,
                KeyStore::File,
            )),
        }
    }

    pub fn key_store(&self) -> Result<KeyStore> {
        Ok(self.sealing_key()?.1)
    }

    /// Which key seals new files and why (S4).
    pub fn status(&self) -> Result<VaultStatus> {
        let key_store = self.key_store()?;
        let keychain_error = match self.system_key() {
            Err(e) if !e.is_empty() => Some(e.to_string()),
            _ => None,
        };
        Ok(VaultStatus {
            key_store,
            keychain_error,
        })
    }

    /// Whether `bytes` were sealed by a vault (any version).
    pub fn is_sealed(bytes: &[u8]) -> bool {
        bytes.starts_with(MAGIC) || bytes.starts_with(MAGIC_V1)
    }

    /// `MAGIC || store || nonce || ciphertext`, bound to `aad`.
    pub fn seal_aad(&self, aad: &[u8], plain: &[u8]) -> Result<Vec<u8>> {
        let (key, store) = self.sealing_key()?;
        let nonce = XChaCha20Poly1305::generate_nonce(&mut OsRng);
        let sealed = XChaCha20Poly1305::new(key)
            .encrypt(&nonce, Payload { msg: plain, aad })
            .map_err(|_| anyhow::anyhow!("encrypting failed"))?;
        let mut out = Vec::with_capacity(MAGIC.len() + 1 + NONCE + sealed.len());
        out.extend_from_slice(MAGIC);
        out.push(store.byte());
        out.extend_from_slice(&nonce);
        out.extend_from_slice(&sealed);
        Ok(out)
    }

    /// Opens with the key that sealed it (recorded since S4); a v0.3 file
    /// tries both.
    pub fn open_aad(&self, aad: &[u8], bytes: &[u8]) -> Result<Vec<u8>> {
        let (keys, rest): (Vec<&Key>, &[u8]) = if let Some(rest) = bytes.strip_prefix(MAGIC) {
            let Some((&b, rest)) = rest.split_first() else {
                bail!("the sealed file is cut short");
            };
            let key = match KeyStore::from_byte(b) {
                // The key is away, not wrong: callers keep the file (S4).
                Some(KeyStore::System) => self.system_key().map_err(|e| {
                    anyhow::Error::new(KeyUnavailable(format!(
                        "this file was sealed with the key in the system keychain, which is not available now ({e})"
                    )))
                })?,
                // A deleted key file does not come back: the file is
                // damaged for good, and a journal sealed with it can be set
                // aside (once the user says yes) instead of blocking fixes.
                Some(KeyStore::File) => self
                    .file_key(false)?
                    .context("this file was sealed with the key file, which is gone")?,
                None => bail!("not a sealed file"),
            };
            (vec![key], rest)
        } else if let Some(rest) = bytes.strip_prefix(MAGIC_V1) {
            let mut keys = Vec::new();
            if let Ok(k) = self.system_key() {
                keys.push(k);
            }
            if let Some(k) = self.file_key(false)? {
                keys.push(k);
            }
            (keys, rest)
        } else {
            bail!("not a sealed file");
        };
        if rest.len() < NONCE {
            bail!("the sealed file is cut short");
        }
        let (nonce, sealed) = rest.split_at(NONCE);
        keys.iter()
            .find_map(|k| {
                XChaCha20Poly1305::new(k)
                    .decrypt(XNonce::from_slice(nonce), Payload { msg: sealed, aad })
                    .ok()
            })
            .context("cannot be opened with this key")
    }

    /// A backup, bound to its id.
    pub fn seal(&self, id: &str, plain: &[u8]) -> Result<Vec<u8>> {
        self.seal_aad(id.as_bytes(), plain)
    }

    pub fn open(&self, id: &str, bytes: &[u8]) -> Result<Vec<u8>> {
        self.open_aad(id.as_bytes(), bytes)
            .map_err(|e| anyhow::anyhow!("the backup {id} {e:#}"))
    }
}

/// Fix journals (S1) sealed with the same keys as backups. The engine binds
/// them to the project and the transaction; backup ids are digits only, so
/// a backup never opens as a journal nor the other way round.
impl lockpick_engine::fix::Sealer for Vault {
    fn seal(&self, aad: &[u8], plain: &[u8]) -> Result<Vec<u8>> {
        self.seal_aad(aad, plain)
    }

    fn open(&self, aad: &[u8], sealed: &[u8]) -> Result<Vec<u8>> {
        self.open_aad(aad, sealed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seals_and_opens_bound_to_the_id() {
        let dir = tempfile::tempdir().unwrap();
        let v = Vault::file_only(dir.path().to_path_buf());
        let sealed = v.seal("a", b"STRIPE_SECRET_KEY=sk_live_x").unwrap();
        assert!(Vault::is_sealed(&sealed));
        assert!(!sealed.windows(7).any(|w| w == b"sk_live"));
        assert_eq!(
            v.open("a", &sealed).unwrap(),
            b"STRIPE_SECRET_KEY=sk_live_x"
        );
        // Another id, a flipped byte, or another key: refused.
        assert!(v.open("b", &sealed).is_err());
        let mut bad = sealed.clone();
        *bad.last_mut().unwrap() ^= 1;
        assert!(v.open("a", &bad).is_err());
        let other = tempfile::tempdir().unwrap();
        assert!(Vault::file_only(other.path().to_path_buf())
            .open("a", &sealed)
            .is_err());
        // The same key next time the app opens.
        let again = Vault::file_only(dir.path().to_path_buf());
        assert_eq!(
            again.open("a", &sealed).unwrap(),
            b"STRIPE_SECRET_KEY=sk_live_x"
        );
        assert_eq!(again.key_store().unwrap(), KeyStore::File);
    }

    fn good_keychain() -> Result<Key> {
        Ok(*Key::from_slice(&[7u8; 32]))
    }

    fn broken_keychain() -> Result<Key> {
        bail!("Secret Service is not running")
    }

    /// S4: a keychain that fails is not silent, and backups sealed on
    /// either side open on the other.
    #[test]
    fn a_failing_keychain_is_reported_and_both_keys_open() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().to_path_buf();

        let down = Vault::with_keychain(path.clone(), broken_keychain);
        let status = down.status().unwrap();
        assert_eq!(status.key_store, KeyStore::File);
        assert!(status
            .keychain_error
            .as_deref()
            .is_some_and(|e| e.contains("Secret Service")));
        let by_file = down.seal("1", b"made while the keychain was away").unwrap();
        assert_eq!(by_file[4], b'f');

        let up = Vault::with_keychain(path.clone(), good_keychain);
        assert_eq!(
            up.status().unwrap(),
            VaultStatus {
                key_store: KeyStore::System,
                keychain_error: None
            }
        );
        let by_system = up.seal("2", b"made with the keychain").unwrap();
        assert_eq!(by_system[4], b's');
        // The keychain is back: the backup sealed by the file still opens.
        assert_eq!(
            up.open("1", &by_file).unwrap(),
            b"made while the keychain was away"
        );
        assert_eq!(up.open("2", &by_system).unwrap(), b"made with the keychain");
        // The keychain is away again: its backups say why they do not open.
        let err = down.open("2", &by_system).unwrap_err();
        assert!(format!("{err:#}").contains("keychain"), "{err:#}");
        assert_eq!(
            down.open("1", &by_file).unwrap(),
            b"made while the keychain was away"
        );
    }

    /// Backups sealed by 0.3 (`LPB1`, key not recorded) still open, with
    /// either key.
    #[test]
    fn v03_backups_still_open() {
        let dir = tempfile::tempdir().unwrap();
        let v = Vault::file_only(dir.path().to_path_buf());
        let key = *v.file_key(true).unwrap().unwrap();
        let nonce = XChaCha20Poly1305::generate_nonce(&mut OsRng);
        let ct = XChaCha20Poly1305::new(&key)
            .encrypt(
                &nonce,
                Payload {
                    msg: b"old",
                    aad: b"9",
                },
            )
            .unwrap();
        let mut old = MAGIC_V1.to_vec();
        old.extend_from_slice(&nonce);
        old.extend_from_slice(&ct);
        assert!(Vault::is_sealed(&old));
        let up = Vault::with_keychain(dir.path().to_path_buf(), good_keychain);
        assert_eq!(up.open("9", &old).unwrap(), b"old");
    }

    /// Opening never creates a key file.
    #[test]
    fn opening_creates_no_key() {
        let dir = tempfile::tempdir().unwrap();
        let up = Vault::with_keychain(dir.path().to_path_buf(), good_keychain);
        let sealed = up.seal("1", b"x").unwrap();
        let mut as_file = sealed.clone();
        as_file[4] = b'f';
        // Gone for good, not away for now: nothing waits for it (S1).
        let err = up.open_aad(b"1", &as_file).unwrap_err();
        assert!(err.downcast_ref::<KeyUnavailable>().is_none());
        assert!(up.open("1", &as_file).is_err());
        assert!(!dir.path().join(KEY_FILE).exists());
    }

    #[cfg(unix)]
    #[test]
    fn key_file_is_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let v = Vault::file_only(dir.path().join("data"));
        v.seal("a", b"x").unwrap();
        let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&dir.path().join("data").join(KEY_FILE)), 0o600);
        assert_eq!(mode(&dir.path().join("data")), 0o700);
    }
}
