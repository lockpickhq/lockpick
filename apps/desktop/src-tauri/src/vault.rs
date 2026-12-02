// SPDX-License-Identifier: AGPL-3.0-only
//! Encryption for fix backups (D28). A backup holds the files a fix
//! changed, secrets included, so it never rests on disk in clear text.
//!
//! One random 256-bit key per user, kept in the system keychain (Windows
//! Credential Manager, macOS Keychain, Secret Service on Linux). Where there
//! is no keychain, the key lives in a file only the user can read, and the
//! app says so (`KeyStore::File`). Each backup is sealed with
//! XChaCha20-Poly1305 under a fresh nonce, bound to its id: a backup file
//! copied over another one does not open.

use anyhow::{bail, Context, Result};
use chacha20poly1305::aead::{Aead, AeadCore, KeyInit, OsRng, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Starts every sealed file; anything else is a v0.1 plain JSON backup.
pub const MAGIC: &[u8; 4] = b"LPB1";
const NONCE: usize = 24;
const SERVICE: &str = "com.getlockpick.desktop";
const ACCOUNT: &str = "backup-key";
const KEY_FILE: &str = "backup.key";

/// Where the key lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum KeyStore {
    /// The operating system's keychain.
    System,
    /// A file in the app's data folder, readable only by the user: the
    /// keychain was not available.
    File,
}

pub struct Vault {
    /// Data folder of the app, for the key file.
    dir: PathBuf,
    /// Try the system keychain first.
    use_keychain: bool,
    key: OnceLock<(Key, KeyStore)>,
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

impl Vault {
    /// The key comes from the system keychain when there is one.
    pub fn system(dir: PathBuf) -> Self {
        Vault {
            dir,
            use_keychain: true,
            key: OnceLock::new(),
        }
    }

    /// Key file only: tests, and builds that must not touch the keychain.
    pub fn file_only(dir: PathBuf) -> Self {
        Vault {
            dir,
            use_keychain: false,
            key: OnceLock::new(),
        }
    }

    fn keychain_key() -> Result<Key> {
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

    fn file_key(&self) -> Result<Key> {
        let path = self.dir.join(KEY_FILE);
        if let Ok(s) = fs::read_to_string(&path) {
            return unhex(&s)
                .as_deref()
                .and_then(to_key)
                .context("the backup key file is damaged");
        }
        fs::create_dir_all(&self.dir)?;
        owner_only(&self.dir)?;
        let key = XChaCha20Poly1305::generate_key(&mut OsRng);
        let tmp = path.with_extension("tmp");
        fs::write(&tmp, hex(&key))?;
        owner_only(&tmp)?;
        fs::rename(&tmp, &path)?;
        Ok(key)
    }

    fn key(&self) -> Result<&(Key, KeyStore)> {
        if let Some(k) = self.key.get() {
            return Ok(k);
        }
        let k = match self.use_keychain.then(Self::keychain_key) {
            Some(Ok(k)) => (k, KeyStore::System),
            // No keychain (a Linux without Secret Service, a locked one...).
            _ => (self.file_key()?, KeyStore::File),
        };
        Ok(self.key.get_or_init(|| k))
    }

    pub fn key_store(&self) -> Result<KeyStore> {
        Ok(self.key()?.1)
    }

    /// `MAGIC || nonce || ciphertext`, bound to `id`.
    pub fn seal(&self, id: &str, plain: &[u8]) -> Result<Vec<u8>> {
        let cipher = XChaCha20Poly1305::new(&self.key()?.0);
        let nonce = XChaCha20Poly1305::generate_nonce(&mut OsRng);
        let sealed = cipher
            .encrypt(
                &nonce,
                Payload {
                    msg: plain,
                    aad: id.as_bytes(),
                },
            )
            .map_err(|_| anyhow::anyhow!("encrypting the backup failed"))?;
        let mut out = Vec::with_capacity(MAGIC.len() + NONCE + sealed.len());
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&nonce);
        out.extend_from_slice(&sealed);
        Ok(out)
    }

    pub fn open(&self, id: &str, bytes: &[u8]) -> Result<Vec<u8>> {
        let Some(rest) = bytes.strip_prefix(MAGIC) else {
            bail!("not a sealed backup");
        };
        if rest.len() < NONCE {
            bail!("the backup is cut short");
        }
        let (nonce, sealed) = rest.split_at(NONCE);
        XChaCha20Poly1305::new(&self.key()?.0)
            .decrypt(
                XNonce::from_slice(nonce),
                Payload {
                    msg: sealed,
                    aad: id.as_bytes(),
                },
            )
            .map_err(|_| anyhow::anyhow!("the backup {id} cannot be opened with this key"))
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
        assert!(sealed.starts_with(MAGIC));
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
