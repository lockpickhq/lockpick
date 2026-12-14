// SPDX-License-Identifier: AGPL-3.0-only
//! Where the journal of a fix in progress lives, and how it is protected
//! (S1, 0.5).
//!
//! The journal holds the content of every file before the fix, secrets
//! included, and recovery trusts it to put files back. Until 0.3 it lived in
//! the project (`.lockpick/tx`), in clear text and unauthenticated: a cloned
//! repository could carry a forged one, and "undo the interrupted fix" would
//! delete or rewrite files of the attacker's choosing.
//!
//! Now:
//!
//! - journals live in the user's data folder, never in the project:
//!   `<dir>/<project>/<id>.lpj`, where `<project>` is a hash of the
//!   project's canonical path;
//! - each one is sealed with XChaCha20-Poly1305 under a [`Sealer`] (the
//!   desktop's vault; a key file only the user can read for the CLI). The
//!   associated data names the format, the canonical root and the id, so the
//!   tag authenticates the root, every file, every temporary name and every
//!   hash: a journal that was edited, moved to another project or renamed
//!   to another id does not open;
//! - a temporary file is only ever one with the exact name the transaction
//!   gives it ([`tmp_name`]), recomputed on recovery;
//! - nothing recovers on its own: [`super::pending`] lists what recovery
//!   would do, and [`super::recover`] only does what the user confirmed.
//!
//! A journal found in the project (`.lockpick/tx`, written by 0.3 or
//! earlier) is never read: [`legacy_in_project`] reports it so the caller
//! can warn.

use crate::safe_fs;
use anyhow::{bail, Context, Result};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

/// Where 0.3 and earlier kept journals, inside the project. Never read.
pub const LEGACY_TX_DIR: &str = ".lockpick/tx";
/// The journal format this module writes.
const FORMAT: u32 = 2;
/// Starts every sealed journal from [`KeyFile`].
const MAGIC: &[u8; 4] = b"LPJ2";
const NONCE: usize = 24;
const EXT: &str = "lpj";
const KEY_FILE: &str = "journal.key";

/// A [`Sealer`]'s error when the key that sealed a journal is not available
/// right now (a locked or missing keychain): the journal may be genuine, so
/// it is neither used nor set aside, and fixing waits until the key is back.
#[derive(Debug)]
pub struct KeyUnavailable(pub String);

impl fmt::Display for KeyUnavailable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "the key that sealed the fix journal is not available now: {}",
            self.0
        )
    }
}

impl std::error::Error for KeyUnavailable {}

/// Encrypts and authenticates journals. `aad` is authenticated, not stored:
/// opening with other associated data fails.
pub trait Sealer: Send + Sync {
    fn seal(&self, aad: &[u8], plain: &[u8]) -> Result<Vec<u8>>;
    fn open(&self, aad: &[u8], sealed: &[u8]) -> Result<Vec<u8>>;
}

/// A random 256-bit key in a file only the user can read (`0600` in a
/// `0700` folder on Unix; the user's profile on Windows). The CLI, the TUI
/// and the MCP server use it; the desktop seals with its vault instead.
pub struct KeyFile {
    path: PathBuf,
    key: OnceLock<Key>,
}

impl KeyFile {
    pub fn new(path: PathBuf) -> Self {
        KeyFile {
            path,
            key: OnceLock::new(),
        }
    }

    fn key(&self) -> Result<&Key> {
        if let Some(k) = self.key.get() {
            return Ok(k);
        }
        let k = load_or_create_key(&self.path)?;
        Ok(self.key.get_or_init(|| k))
    }
}

fn read_key(path: &Path) -> Result<Option<Key>> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_file() && m.len() == 32 => {
            let bytes = fs::read(path).with_context(|| format!("reading {}", path.display()))?;
            Ok(Some(*Key::from_slice(&bytes)))
        }
        Ok(_) => bail!("{} is not a journal key", path.display()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
    }
}

/// Created with a no-replace link, so two processes starting at once agree
/// on one key.
fn load_or_create_key(path: &Path) -> Result<Key> {
    if let Some(k) = read_key(path)? {
        return Ok(k);
    }
    let dir = path.parent().context("the key file has a folder")?;
    private_dir(dir)?;
    let mut key = [0u8; 32];
    getrandom::fill(&mut key).map_err(|e| anyhow::anyhow!("no random numbers: {e}"))?;
    let tmp = dir.join(format!(".{KEY_FILE}.{}.tmp", random_hex(8)?));
    write_new(&tmp, &key)?;
    let linked = fs::hard_link(&tmp, path);
    let _ = fs::remove_file(&tmp);
    match linked {
        Ok(()) => Ok(*Key::from_slice(&key)),
        // Someone else won the race: use theirs.
        Err(_) => read_key(path)?.context("the journal key disappeared"),
    }
}

fn random_hex(n: usize) -> Result<String> {
    let mut b = vec![0u8; n];
    getrandom::fill(&mut b).map_err(|e| anyhow::anyhow!("no random numbers: {e}"))?;
    Ok(hex(&b))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

impl Sealer for KeyFile {
    fn seal(&self, aad: &[u8], plain: &[u8]) -> Result<Vec<u8>> {
        seal_with(self.key()?, MAGIC, aad, plain)
    }

    fn open(&self, aad: &[u8], sealed: &[u8]) -> Result<Vec<u8>> {
        open_with(self.key()?, MAGIC, aad, sealed)
    }
}

/// `magic || nonce || XChaCha20-Poly1305(plain, aad)`. Public so other
/// sealers (the desktop vault) share the exact construction.
pub fn seal_with(key: &Key, magic: &[u8], aad: &[u8], plain: &[u8]) -> Result<Vec<u8>> {
    let mut nonce = [0u8; NONCE];
    getrandom::fill(&mut nonce).map_err(|e| anyhow::anyhow!("no random numbers: {e}"))?;
    let sealed = XChaCha20Poly1305::new(key)
        .encrypt(XNonce::from_slice(&nonce), Payload { msg: plain, aad })
        .map_err(|_| anyhow::anyhow!("encrypting the fix journal failed"))?;
    let mut out = Vec::with_capacity(magic.len() + NONCE + sealed.len());
    out.extend_from_slice(magic);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&sealed);
    Ok(out)
}

/// The inverse of [`seal_with`]: fails on another key, other associated
/// data, or any changed byte.
pub fn open_with(key: &Key, magic: &[u8], aad: &[u8], bytes: &[u8]) -> Result<Vec<u8>> {
    let Some(rest) = bytes.strip_prefix(magic) else {
        bail!("not a sealed fix journal");
    };
    if rest.len() < NONCE {
        bail!("the fix journal is cut short");
    }
    let (nonce, sealed) = rest.split_at(NONCE);
    XChaCha20Poly1305::new(key)
        .decrypt(XNonce::from_slice(nonce), Payload { msg: sealed, aad })
        .map_err(|_| anyhow::anyhow!("the fix journal does not open: it was changed, or belongs to another project or key"))
}

/// Journals of fixes in progress, kept outside every project.
#[derive(Clone)]
pub struct Journals {
    dir: PathBuf,
    sealer: Arc<dyn Sealer>,
}

impl fmt::Debug for Journals {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Journals").field("dir", &self.dir).finish()
    }
}

/// `LOCKPICK_JOURNAL_DIR`, else `<user data folder>/lockpick/tx`
/// (`~/.local/share`, `~/Library/Application Support`, `%LOCALAPPDATA%`).
pub fn default_dir() -> Result<PathBuf> {
    match std::env::var_os("LOCKPICK_JOURNAL_DIR") {
        Some(d) if !d.is_empty() => Ok(PathBuf::from(d)),
        _ => dirs::data_local_dir()
            .map(|d| d.join("lockpick").join("tx"))
            .context("this system has no per-user data folder for the fix journal; set LOCKPICK_JOURNAL_DIR"),
    }
}

/// One file of an interrupted fix, as the journal has it.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct JournalFile {
    pub file: String,
    /// `None`: the fix creates the file.
    pub before: Option<String>,
    pub after_sha256: String,
    /// The temporary file staged for it, relative to the root. Always
    /// [`tmp_name`] of the file, the id and its index.
    pub tmp: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Journal {
    pub format: u32,
    pub id: String,
    /// The project's canonical path.
    pub root: String,
    #[serde(default)]
    pub backup_id: Option<String>,
    pub files: Vec<JournalFile>,
}

pub(crate) fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
}

/// The temporary file the transaction stages for patch `i` of `file`: next
/// to it, hidden, named after the transaction. Recovery only deletes a
/// temporary with exactly this name.
pub(crate) fn tmp_name(file: &str, id: &str, i: usize) -> String {
    let (dir, name) = match file.rsplit_once('/') {
        Some((d, n)) => (Some(d), n),
        None => (None, file),
    };
    let tmp = format!(".{name}.lockpick-tx-{id}-{i}.tmp");
    match dir {
        Some(d) => format!("{d}/{tmp}"),
        None => tmp,
    }
}

fn canonical(root: &Path) -> Result<String> {
    let c = root
        .canonicalize()
        .with_context(|| format!("opening {}", root.display()))?;
    c.to_str()
        .map(str::to_string)
        .context("the project path is not valid Unicode")
}

fn aad(root: &str, id: &str) -> Vec<u8> {
    let mut a = Vec::with_capacity(32 + root.len() + id.len());
    a.extend_from_slice(b"lockpick-tx-v2\0");
    a.extend_from_slice(root.as_bytes());
    a.push(0);
    a.extend_from_slice(id.as_bytes());
    a
}

/// Creates `dir` (and its parents) and keeps it to the user on Unix.
fn private_dir(dir: &Path) -> Result<()> {
    fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))
            .with_context(|| format!("restricting {}", dir.display()))?;
    }
    Ok(())
}

/// Creates `path` (which must not exist, private on Unix), writes it and
/// syncs it.
pub(crate) fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts
        .open(path)
        .with_context(|| format!("creating {}", path.display()))?;
    f.write_all(bytes)
        .and_then(|_| f.sync_all())
        .with_context(|| format!("writing {}", path.display()))
}

/// Makes a rename or a new file in `dir` durable. Windows (NTFS) journals
/// directory entries itself and cannot open a folder as a file.
pub(crate) fn sync_dir(dir: &Path) -> Result<()> {
    #[cfg(unix)]
    fs::File::open(dir)
        .and_then(|d| d.sync_all())
        .with_context(|| format!("syncing {}", dir.display()))?;
    #[cfg(not(unix))]
    let _ = dir;
    Ok(())
}

impl Journals {
    /// Journals in `dir`, sealed by `sealer`.
    pub fn new(dir: PathBuf, sealer: Arc<dyn Sealer>) -> Self {
        Journals { dir, sealer }
    }

    /// Journals in `dir`, sealed with the key in `dir/journal.key`.
    pub fn with_key_file(dir: PathBuf) -> Self {
        let key = KeyFile::new(dir.join(KEY_FILE));
        Journals::new(dir, Arc::new(key))
    }

    /// The CLI's, the TUI's and the MCP server's: [`default_dir`] with a key
    /// file.
    pub fn user() -> Result<Self> {
        Ok(Journals::with_key_file(default_dir()?))
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The folder of one project's journals.
    pub fn folder_of(&self, root: &Path) -> Result<PathBuf> {
        Ok(self.project(root)?.0)
    }

    /// The folder of one project's journals, and its canonical root.
    pub(crate) fn project(&self, root: &Path) -> Result<(PathBuf, String)> {
        let root = canonical(root)?;
        let h = Sha256::digest(root.as_bytes());
        Ok((self.dir.join(hex(&h[..16])), root))
    }

    fn path(dir: &Path, id: &str) -> PathBuf {
        dir.join(format!("{id}.{EXT}"))
    }

    /// Seals and writes a new journal, synced. Returns its path.
    pub(crate) fn write(&self, root: &Path, mut journal: Journal) -> Result<PathBuf> {
        let (dir, canon) = self.project(root)?;
        if !valid_id(&journal.id) {
            bail!("invalid transaction id");
        }
        journal.format = FORMAT;
        journal.root = canon.clone();
        private_dir(&dir)?;
        let plain = serde_json::to_vec(&journal)?;
        let sealed = self.sealer.seal(&aad(&canon, &journal.id), &plain)?;
        // Written whole under a name nobody lists, then renamed: a reader
        // never sees half a journal.
        let path = Self::path(&dir, &journal.id);
        let tmp = dir.join(format!(".{}.{}.tmp", journal.id, random_hex(8)?));
        write_new(&tmp, &sealed)?;
        if let Err(e) = fs::rename(&tmp, &path) {
            let _ = fs::remove_file(&tmp);
            return Err(e).context("writing the fix journal");
        }
        sync_dir(&dir)?;
        Ok(path)
    }

    /// Deletes a journal: the commit point of a transaction, or the end of
    /// its recovery.
    pub(crate) fn remove(&self, root: &Path, id: &str) -> Result<()> {
        let (dir, _) = self.project(root)?;
        if !valid_id(id) {
            bail!("invalid transaction id");
        }
        match fs::remove_file(Self::path(&dir, id)) {
            Ok(()) => sync_dir(&dir),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e).context("removing the fix journal"),
        }
    }

    /// Ids of this project's journals, oldest first.
    pub(crate) fn ids(&self, root: &Path) -> Result<Vec<String>> {
        let (dir, _) = self.project(root)?;
        let mut ids: Vec<String> = match fs::read_dir(&dir) {
            Ok(rd) => rd
                .flatten()
                .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
                .filter_map(|e| {
                    let name = e.file_name().to_string_lossy().into_owned();
                    let id = name.strip_suffix(&format!(".{EXT}"))?;
                    valid_id(id).then(|| id.to_string())
                })
                .collect(),
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e).context("reading the fix journals"),
        };
        ids.sort_by_key(|id| {
            let mut parts = id.split('-').map(|p| p.parse::<u64>().unwrap_or(0));
            (
                parts.next().unwrap_or(0),
                parts.next().unwrap_or(0),
                parts.next().unwrap_or(0),
            )
        });
        Ok(ids)
    }

    /// Opens and checks one journal. `Ok(None)`: it was cut short while
    /// being written (no file was touched yet). An error: it does not open
    /// (changed, another project's, another key's) or does not make sense,
    /// and nothing in it may be trusted.
    pub(crate) fn read(&self, root: &Path, id: &str) -> Result<Option<Journal>> {
        let (dir, canon) = self.project(root)?;
        if !valid_id(id) {
            bail!("invalid transaction id");
        }
        let path = Self::path(&dir, id);
        let bytes = match fs::read(&path) {
            Ok(b) => b,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e).context("reading the fix journal"),
        };
        if bytes.is_empty() {
            return Ok(None);
        }
        let plain = self.sealer.open(&aad(&canon, id), &bytes)?;
        let j: Journal =
            serde_json::from_slice(&plain).context("the fix journal is not readable")?;
        if j.format != FORMAT || j.id != id || j.root != canon {
            bail!("the fix journal belongs to another transaction or project");
        }
        let mut seen = BTreeSet::new();
        for (i, f) in j.files.iter().enumerate() {
            safe_fs::check_rel(&f.file)?;
            if !seen.insert(f.file.as_str()) {
                bail!("the fix journal names {} twice", f.file);
            }
            if f.tmp != tmp_name(&f.file, id, i) {
                bail!("the fix journal names an unexpected temporary file");
            }
            if f.after_sha256.len() != 64 || !f.after_sha256.bytes().all(|c| c.is_ascii_hexdigit())
            {
                bail!("the fix journal holds a damaged hash");
            }
        }
        if j.backup_id
            .as_deref()
            .is_some_and(|b| b.is_empty() || !b.bytes().all(|c| c.is_ascii_digit() || c == b'-'))
        {
            bail!("the fix journal names an invalid backup");
        }
        Ok(Some(j))
    }

    /// Moves a journal that does not open aside (`<id>.lpj.rejected`), so it
    /// is never offered again and nothing is lost for a closer look.
    pub(crate) fn reject(&self, root: &Path, id: &str) -> Result<()> {
        let (dir, _) = self.project(root)?;
        if !valid_id(id) {
            bail!("invalid transaction id");
        }
        let from = Self::path(&dir, id);
        let to = from.with_extension(format!("{EXT}.rejected"));
        // Windows does not rename over a file: an older one of the same id goes.
        let _ = fs::remove_file(&to);
        fs::rename(&from, &to).context("setting aside a fix journal that does not open")
    }
}

/// Journals that 0.3 or earlier left inside the project (`.lockpick/tx`).
/// They are never read (a file in the project can be forged); the caller
/// warns the user, who checks the files by hand and deletes the folder.
pub fn legacy_in_project(root: &Path) -> Vec<String> {
    let Ok(dir) = safe_fs::target(root, &format!("{LEGACY_TX_DIR}/x.json")) else {
        return Vec::new();
    };
    let Some(dir) = dir.parent() else {
        return Vec::new();
    };
    let Ok(rd) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<String> = rd
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.ends_with(".json")
                .then(|| format!("{LEGACY_TX_DIR}/{name}"))
        })
        .collect();
    out.sort();
    out
}
