// SPDX-License-Identifier: AGPL-3.0-only
//! Scan cache (C6): remembers which files gave no per-file finding, so the
//! next scan of the same bytes under the same rules can skip them.
//!
//! It is a *negative* cache on purpose. It never stores a finding, a
//! snippet, a path or a byte of any file: only 128-bit keyed hashes of the
//! files that came out clean. A file with any finding is scanned again every
//! time, so the cache can only ever save work, never change a result.
//!
//! **What a key covers.** Everything [`crate::scan`] reads to scan one file:
//! its relative path (which decides kind, grammar and build-output status),
//! its exact content, and the flags computed from the whole project
//! (`client`, `committed`, `in_bundle`, `lossy`). The whole cache file is
//! also bound to a context: the cache format, the engine version, the
//! running executable (size and modification time, so a rebuilt binary
//! never trusts an older one's verdicts) and every active rule, serialized
//! in full. Changing any of these empties the cache instead of reusing it.
//!
//! **Why keyed.** A plain SHA-256 of a small file is an oracle: from the
//! cache alone someone could test guesses for a short `.env` password. Every
//! hash here is an HMAC-SHA-256 under a random 256-bit key kept in the cache
//! folder, created once per user (mode 0600 on Unix; the folder sits in the
//! user's own profile on Windows). The cache file name is the HMAC of the
//! project's canonical path, so the folder does not list which projects were
//! scanned either. A trailing HMAC over the file catches truncation and
//! tampering by anything that does not hold the key.
//!
//! **Trust.** The key sits in the cache folder, next to the files it
//! signs: anyone who can write that folder can forge a "clean" verdict and
//! make the next incremental scan skip a file. Treat the folder like the
//! binary itself; in CI, restore it only from a cache your own trusted
//! branches wrote (never from a pull request from a fork), or scan without
//! `--incremental`. `LOCKPICK_CACHE_DIR` must name a folder of its own:
//! one that already holds files Lockpick did not write is refused (and
//! never made private with `chmod 0700`), so the scan runs without a cache.
//!
//! **Never fatal.** A missing, unreadable, foreign or corrupt cache just
//! means a full scan; errors while saving are ignored. Writes go to a
//! temporary file and are renamed into place, so concurrent scans of the
//! same project only race on who saves last, and either result is valid.

use crate::project::SourceFile;
use crate::rule::CompiledRule;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Bumped whenever the meaning of a key or the file layout changes.
const FORMAT: u8 = 1;
const MAGIC: &[u8; 4] = b"LPSC";
/// magic + format + context + count.
const HEADER: usize = 4 + 1 + 32 + 4;
const TAG: usize = 16;
/// A cache file never holds more entries than this (16 bytes each).
const MAX_ENTRIES: usize = 1 << 20;
/// Cache files of projects not scanned for this long are removed.
const STALE: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// A file's entry: the first 128 bits of its keyed hash.
pub type FileKey = [u8; 16];

/// `<system cache folder>/lockpick/scan`, e.g. `~/.cache/lockpick/scan` on
/// Linux, `~/Library/Caches/lockpick/scan` on macOS and
/// `%LOCALAPPDATA%\lockpick\scan` on Windows. `LOCKPICK_CACHE_DIR` replaces
/// it (CI caches, tests).
pub fn default_dir() -> Option<PathBuf> {
    match std::env::var_os("LOCKPICK_CACHE_DIR") {
        Some(d) if !d.is_empty() => Some(PathBuf::from(d)),
        _ => dirs::cache_dir().map(|d| d.join("lockpick").join("scan")),
    }
}

/// Deletes every cache file and the key in `dir` (`lockpick cache clear`).
/// Only files this module writes are touched.
pub fn clear(dir: &Path) -> std::io::Result<usize> {
    let mut removed = 0;
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(e) => return Err(e),
    };
    for e in entries.flatten() {
        if e.file_type().is_ok_and(|t| t.is_file()) && is_ours(&e.path()) {
            fs::remove_file(e.path())?;
            removed += 1;
        }
    }
    Ok(removed)
}

/// A file this module wrote: by its name *and* its content (QA: `clear`
/// removed any `key` or `*.lpc`, whoever wrote it). The key is exactly 32
/// bytes; cache files start with [`MAGIC`]; temporary files are one or the
/// other.
fn is_ours(path: &Path) -> bool {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    let magic = || {
        use std::io::Read;
        let mut head = [0u8; 4];
        fs::File::open(path)
            .and_then(|mut f| f.read_exact(&mut head))
            .is_ok_and(|()| &head == MAGIC)
    };
    if name == "key" {
        meta.len() == 32
    } else if name.ends_with(".lpc") {
        magic()
    } else if name.starts_with(".tmp-") && name.len() > 5 {
        meta.len() == 32 || magic()
    } else {
        false
    }
}

/// The cache of one project for one scan.
pub struct ScanCache {
    dir: PathBuf,
    file: PathBuf,
    key: [u8; 32],
    ctx: [u8; 32],
    clean: HashSet<FileKey>,
}

impl ScanCache {
    /// Opens the cache of `root` (canonical) in `dir` for these rules.
    /// `None` when the cache cannot be used at all (no key, no folder).
    pub fn open(dir: &Path, root: &Path, rules: &[&CompiledRule]) -> Option<ScanCache> {
        create_private_dir(dir).ok()?;
        let key = load_or_create_key(dir)?;
        let ctx = context(rules)?;
        let name = hex(&hmac(&key, &[b"project", root.as_os_str().as_encoded_bytes()])[..16]);
        let file = dir.join(format!("{name}.lpc"));
        let clean = read_entries(&file, &key, &ctx).unwrap_or_default();
        Some(ScanCache {
            dir: dir.to_path_buf(),
            file,
            key,
            ctx,
            clean,
        })
    }

    /// The keyed hash of everything that decides `file`'s per-file findings.
    pub fn key_of(&self, file: &SourceFile) -> FileKey {
        let flags = [
            file.client as u8,
            file.committed as u8,
            file.in_bundle as u8,
            file.lossy as u8,
        ];
        let mac = hmac(
            &self.key,
            &[
                b"file",
                &self.ctx,
                file.rel.as_bytes(),
                &flags,
                file.content.as_bytes(),
            ],
        );
        mac[..16].try_into().expect("16 bytes")
    }

    /// Whether a file with this key gave no per-file finding last time.
    pub fn is_clean(&self, key: &FileKey) -> bool {
        self.clean.contains(key)
    }

    /// How many clean files the cache knew when it was opened.
    pub fn len(&self) -> usize {
        self.clean.len()
    }

    pub fn is_empty(&self) -> bool {
        self.clean.is_empty()
    }

    /// Replaces the cache with the files found clean in this scan. Files
    /// that are gone or changed drop out, so the cache never outgrows the
    /// project. Errors are ignored: the next scan is just slower.
    pub fn save(&self, clean: impl IntoIterator<Item = FileKey>) {
        let mut keys: Vec<FileKey> = clean.into_iter().collect();
        keys.sort_unstable();
        keys.dedup();
        keys.truncate(MAX_ENTRIES);
        let unchanged =
            keys.len() == self.clean.len() && keys.iter().all(|k| self.clean.contains(k));
        if unchanged && self.file.exists() {
            // Still mark it as used, so pruning keeps it.
            let _ = fs::File::options()
                .append(true)
                .open(&self.file)
                .and_then(|f| f.set_modified(SystemTime::now()));
            return;
        }
        let mut buf = Vec::with_capacity(HEADER + keys.len() * 16 + TAG);
        buf.extend_from_slice(MAGIC);
        buf.push(FORMAT);
        buf.extend_from_slice(&self.ctx);
        buf.extend_from_slice(&(keys.len() as u32).to_le_bytes());
        for k in &keys {
            buf.extend_from_slice(k);
        }
        let tag = hmac(&self.key, &[b"tag", &buf]);
        buf.extend_from_slice(&tag[..TAG]);
        let _ = write_atomic(&self.dir, &self.file, &buf);
        prune(&self.dir);
    }
}

/// HMAC-SHA-256 (RFC 2104) over length-prefixed parts, so no two different
/// part lists hash the same bytes.
fn hmac(key: &[u8; 32], parts: &[&[u8]]) -> [u8; 32] {
    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5cu8; 64];
    for (i, b) in key.iter().enumerate() {
        ipad[i] ^= b;
        opad[i] ^= b;
    }
    let mut inner = Sha256::new();
    inner.update(ipad);
    for p in parts {
        inner.update((p.len() as u64).to_le_bytes());
        inner.update(p);
    }
    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner.finalize());
    outer.finalize().into()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Constant-time comparison, for the file tag.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// What the verdicts in a cache file depend on besides the file itself.
fn context(rules: &[&CompiledRule]) -> Option<[u8; 32]> {
    let mut h = Sha256::new();
    h.update(b"lockpick-scan-cache\0");
    h.update([FORMAT]);
    h.update(crate::VERSION.as_bytes());
    h.update([0]);
    // The binary itself: detector code changes without a version bump while
    // developing, and a different build must never reuse old verdicts.
    let exe = std::env::current_exe().ok()?;
    let meta = fs::metadata(exe).ok()?;
    let mtime = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    h.update(meta.len().to_le_bytes());
    h.update(mtime.as_nanos().to_le_bytes());
    for r in rules {
        let spec = serde_json::to_vec(&r.rule).ok()?;
        h.update((spec.len() as u64).to_le_bytes());
        h.update(&spec);
    }
    Some(h.finalize().into())
}

fn read_entries(file: &Path, key: &[u8; 32], ctx: &[u8; 32]) -> Option<HashSet<FileKey>> {
    let meta = fs::symlink_metadata(file).ok()?;
    if !meta.is_file() || meta.len() > (HEADER + MAX_ENTRIES * 16 + TAG) as u64 {
        return None;
    }
    let buf = fs::read(file).ok()?;
    if buf.len() < HEADER + TAG {
        return None;
    }
    let (body, tag) = buf.split_at(buf.len() - TAG);
    if !same(&hmac(key, &[b"tag", body])[..TAG], tag)
        || &body[..4] != MAGIC
        || body[4] != FORMAT
        || !same(&body[5..37], ctx)
    {
        return None;
    }
    let count = u32::from_le_bytes(body[37..41].try_into().ok()?) as usize;
    let entries = &body[HEADER..];
    if entries.len() != count * 16 {
        return None;
    }
    Some(
        entries
            .chunks_exact(16)
            .map(|c| c.try_into().expect("16 bytes"))
            .collect(),
    )
}

/// Whether `dir` holds files Lockpick did not write. Such a folder is not
/// used as a cache (the scan runs without one): callers say so to the user.
pub fn holds_other_files(dir: &Path) -> bool {
    fs::read_dir(dir).is_ok_and(|entries| entries.flatten().any(|e| !is_ours(&e.path())))
}

fn create_private_dir(dir: &Path) -> std::io::Result<()> {
    // A folder that already holds other files is not ours to take over
    // (QA: `LOCKPICK_CACHE_DIR=$HOME` would have become mode 0700).
    if holds_other_files(dir) {
        return Err(std::io::Error::other(
            "the cache folder holds files Lockpick did not write",
        ));
    }
    fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// The per-user HMAC key. Created with a no-replace link, so two scans
/// starting at once agree on one key.
fn load_or_create_key(dir: &Path) -> Option<[u8; 32]> {
    let path = dir.join("key");
    if let Some(k) = read_key(&path) {
        return Some(k);
    }
    let mut key = [0u8; 32];
    getrandom::fill(&mut key).ok()?;
    let tmp = write_temp(dir, &key).ok()?;
    let linked = fs::hard_link(&tmp, &path);
    let _ = fs::remove_file(&tmp);
    match linked {
        Ok(()) => Some(key),
        // Someone else won the race: use theirs.
        Err(_) => read_key(&path),
    }
}

fn read_key(path: &Path) -> Option<[u8; 32]> {
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || meta.len() != 32 {
        return None;
    }
    fs::read(path).ok()?.try_into().ok()
}

/// Writes `data` to a new temporary file in `dir` (private, never an
/// existing file) and returns its path.
fn write_temp(dir: &Path, data: &[u8]) -> std::io::Result<PathBuf> {
    let mut nonce = [0u8; 8];
    getrandom::fill(&mut nonce).map_err(|e| std::io::Error::other(e.to_string()))?;
    let tmp = dir.join(format!(".tmp-{}", hex(&nonce)));
    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.open(&tmp)?;
    let written = f.write_all(data).and_then(|_| f.sync_all());
    if let Err(e) = written {
        drop(f);
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(tmp)
}

fn write_atomic(dir: &Path, target: &Path, data: &[u8]) -> std::io::Result<()> {
    let tmp = write_temp(dir, data)?;
    fs::rename(&tmp, target).inspect_err(|_| {
        let _ = fs::remove_file(&tmp);
    })
}

/// Removes cache files not used for [`STALE`] and temporaries left by a
/// crash more than an hour ago.
fn prune(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let now = SystemTime::now();
    for e in entries.flatten() {
        let name = e.file_name();
        let name = name.to_string_lossy();
        let max_age = if name.ends_with(".lpc") {
            STALE
        } else if name.starts_with(".tmp-") {
            Duration::from_secs(60 * 60)
        } else {
            continue;
        };
        let old = e
            .metadata()
            .ok()
            .filter(|m| m.is_file())
            .and_then(|m| m.modified().ok())
            .and_then(|t| now.duration_since(t).ok())
            .is_some_and(|age| age > max_age);
        if old {
            let _ = fs::remove_file(e.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rule::builtin_rules;

    fn rules() -> Vec<&'static CompiledRule> {
        builtin_rules().rules.iter().collect()
    }

    fn file(rel: &str, content: &str) -> SourceFile {
        SourceFile::new(rel.into(), content.into(), true, &[])
    }

    #[test]
    fn hmac_separates_inputs() {
        // Same key and parts, same MAC; any change, a different one.
        let k = [7u8; 32];
        assert_eq!(hmac(&k, &[b"a", b"b"]), hmac(&k, &[b"a", b"b"]));
        assert_ne!(hmac(&k, &[b"a", b"b"]), hmac(&k, &[b"ab"]));
        assert_ne!(hmac(&k, &[b"a"]), hmac(&[8u8; 32], &[b"a"]));
    }

    #[test]
    fn round_trip_and_nothing_readable_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("project-with-a-telling-name");
        let rules = rules();
        let secret = "hunter2-very-private";
        let f = file("src/secret-plans.ts", &format!("const p = '{secret}';"));

        let c = ScanCache::open(dir.path(), &root, &rules).unwrap();
        assert!(c.is_empty());
        let k = c.key_of(&f);
        c.save([k]);

        let c = ScanCache::open(dir.path(), &root, &rules).unwrap();
        assert!(c.is_clean(&k));
        assert_eq!(c.len(), 1);

        // Only hashes: no path, project name or content on disk.
        for e in fs::read_dir(dir.path()).unwrap().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            assert!(!name.contains("telling") && !name.contains("secret"));
            if e.file_type().unwrap().is_file() {
                let bytes = fs::read(e.path()).unwrap();
                let text = String::from_utf8_lossy(&bytes);
                for needle in [secret, "secret-plans", "telling", "src/"] {
                    assert!(!text.contains(needle), "{needle} leaked into {name}");
                }
            }
        }
    }

    #[test]
    fn key_changes_with_every_input() {
        let dir = tempfile::tempdir().unwrap();
        let rules = rules();
        let c = ScanCache::open(dir.path(), dir.path(), &rules).unwrap();
        let base = file("src/a.ts", "export const a = 1;\n");
        let k = c.key_of(&base);
        assert_eq!(k, c.key_of(&file("src/a.ts", "export const a = 1;\n")));
        assert_ne!(k, c.key_of(&file("src/b.ts", "export const a = 1;\n")));
        assert_ne!(k, c.key_of(&file("src/a.ts", "export const a = 2;\n")));
        for flip in 0..4 {
            let mut f = file("src/a.ts", "export const a = 1;\n");
            match flip {
                0 => f.client = !f.client,
                1 => f.committed = !f.committed,
                2 => f.in_bundle = !f.in_bundle,
                _ => f.lossy = !f.lossy,
            }
            assert_ne!(k, c.key_of(&f), "flag {flip} is not in the key");
        }
        // Other rules, other context: nothing carries over.
        let fewer: Vec<&CompiledRule> = rules[1..].to_vec();
        let c2 = ScanCache::open(dir.path(), dir.path(), &fewer).unwrap();
        assert_ne!(k, c2.key_of(&base));
    }

    #[test]
    fn rejects_corrupt_foreign_or_tampered_files() {
        let dir = tempfile::tempdir().unwrap();
        let rules = rules();
        let c = ScanCache::open(dir.path(), dir.path(), &rules).unwrap();
        let k = c.key_of(&file("a.ts", "1"));
        c.save([k]);
        let path = c.file.clone();
        let good = fs::read(&path).unwrap();

        // Truncated.
        fs::write(&path, &good[..good.len() - 1]).unwrap();
        assert!(ScanCache::open(dir.path(), dir.path(), &rules)
            .unwrap()
            .is_empty());
        // An entry flipped (as if forged to hide a file): the tag no longer matches.
        let mut bad = good.clone();
        bad[HEADER] ^= 1;
        fs::write(&path, &bad).unwrap();
        assert!(ScanCache::open(dir.path(), dir.path(), &rules)
            .unwrap()
            .is_empty());
        // Another key (another user, a cleared cache): unreadable.
        fs::write(&path, &good).unwrap();
        fs::write(dir.path().join("key"), [9u8; 32]).unwrap();
        assert!(ScanCache::open(dir.path(), dir.path(), &rules)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn save_drops_files_no_longer_clean_and_clear_empties() {
        let dir = tempfile::tempdir().unwrap();
        let rules = rules();
        let c = ScanCache::open(dir.path(), dir.path(), &rules).unwrap();
        let (a, b) = (c.key_of(&file("a.ts", "1")), c.key_of(&file("b.ts", "2")));
        c.save([a, b]);
        let c = ScanCache::open(dir.path(), dir.path(), &rules).unwrap();
        c.save([b]);
        let c = ScanCache::open(dir.path(), dir.path(), &rules).unwrap();
        assert!(!c.is_clean(&a) && c.is_clean(&b));
        assert_eq!(clear(dir.path()).unwrap(), 2); // the .lpc and the key
        assert!(ScanCache::open(dir.path(), dir.path(), &rules)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn clear_and_open_leave_other_files_alone() {
        let dir = tempfile::tempdir().unwrap();
        let rules = rules();
        let c = ScanCache::open(dir.path(), dir.path(), &rules).unwrap();
        c.save([c.key_of(&file("a.ts", "1"))]);
        // Same names, not ours.
        let other = tempfile::tempdir().unwrap();
        fs::write(other.path().join("key"), "my notes").unwrap();
        fs::write(other.path().join("photos.lpc"), "not a cache").unwrap();
        assert_eq!(clear(other.path()).unwrap(), 0);
        assert!(other.path().join("key").exists() && other.path().join("photos.lpc").exists());
        // A folder with someone else's files is not used as a cache.
        assert!(ScanCache::open(other.path(), other.path(), &rules).is_none());
        // Ours is still ours.
        assert_eq!(clear(dir.path()).unwrap(), 2);
    }
}

/// The cache's one promise: a scan with it gives exactly the report a scan
/// without it gives, whatever changed in between (C6, "resultado idêntico").
#[cfg(test)]
mod equivalence {
    use crate::scan::{scan_with_control, ScanControl, ScanOptions};
    use std::fs;
    use std::path::{Path, PathBuf};

    fn copy_dir(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for e in fs::read_dir(from).unwrap().flatten() {
            let dest = to.join(e.file_name());
            if e.file_type().unwrap().is_dir() {
                copy_dir(&e.path(), &dest);
            } else {
                fs::copy(e.path(), &dest).unwrap();
            }
        }
    }

    /// The example apps and every synthetic benchmark case.
    fn corpus() -> Vec<PathBuf> {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut out = Vec::new();
        for (dir, sub) in [("examples", None), ("bench/synthetic", Some("app"))] {
            let Ok(entries) = fs::read_dir(repo.join(dir)) else {
                continue;
            };
            for e in entries.flatten() {
                let p = match sub {
                    Some(s) => e.path().join(s),
                    None => e.path(),
                };
                if p.is_dir() {
                    out.push(p);
                }
            }
        }
        out.sort();
        assert!(out.len() >= 4, "corpus not found");
        out
    }

    /// The report as JSON, minus the one field allowed to differ.
    fn report(root: &Path, cache: Option<&Path>) -> String {
        let rules = crate::rule::builtin_rules();
        let control = ScanControl {
            cache_dir: cache.map(Path::to_path_buf),
            ..ScanControl::default()
        };
        let mut r =
            scan_with_control(rules, root, &ScanOptions::default(), &control, &|_| {}).unwrap();
        r.duration_ms = 0;
        serde_json::to_string_pretty(&r).unwrap()
    }

    fn files(root: &Path) -> Vec<PathBuf> {
        let mut out = Vec::new();
        let mut stack = vec![root.to_path_buf()];
        while let Some(d) = stack.pop() {
            for e in fs::read_dir(&d).unwrap().flatten() {
                if e.file_type().unwrap().is_dir() {
                    stack.push(e.path());
                } else {
                    out.push(e.path());
                }
            }
        }
        out.sort();
        out
    }

    /// Edits that change per-file findings, file flags or project-wide
    /// analysis. Secrets are assembled at run time so the repository holds
    /// no credential-shaped string.
    fn mutate(root: &Path, step: usize) {
        let all = files(root);
        let pick = |ext: &str| {
            all.iter()
                .find(|p| p.to_string_lossy().ends_with(ext))
                .cloned()
        };
        let key = format!("sk_{}_{}", "live", "4eC39HqLyjWDarjtT1zdp7dcAbCdEf12");
        match step {
            // A secret lands in a file that was clean.
            0 => {
                if let Some(p) = pick(".ts").or_else(|| pick(".js")) {
                    let mut s = fs::read_to_string(&p).unwrap_or_default();
                    s.push_str(&format!("\nconst stripeKey = \"{key}\";\n"));
                    fs::write(p, s).unwrap();
                }
            }
            // The same file becomes browser code ('use client' flips `client`).
            1 => {
                if let Some(p) = pick(".ts").or_else(|| pick(".js")) {
                    let s = fs::read_to_string(&p).unwrap_or_default();
                    fs::write(p, format!("'use client';\n{s}")).unwrap();
                }
            }
            // A new migration turns RLS off and opens a table.
            2 => {
                let dir = root.join("supabase/migrations");
                fs::create_dir_all(&dir).unwrap();
                fs::write(
                    dir.join("99999999999999_late.sql"),
                    "create table public.late_notes (id uuid primary key, body text);\n\
                     alter table public.profiles disable row level security;\n\
                     create policy \"open\" on public.late_notes for select using (true);\n",
                )
                .unwrap();
            }
            // A committed .env appears, then .gitignore hides it (flips `committed`).
            3 => {
                fs::write(root.join(".env"), format!("STRIPE_SECRET_KEY={key}\n")).unwrap();
            }
            4 => {
                let gi = root.join(".gitignore");
                let s = fs::read_to_string(&gi).unwrap_or_default();
                fs::write(gi, format!("{s}\n.env\n")).unwrap();
            }
            // A file with findings is deleted; another one is renamed.
            5 => {
                if let Some(p) = all
                    .iter()
                    .find(|p| p.extension().is_some_and(|e| e == "sql"))
                {
                    fs::remove_file(p).unwrap();
                }
                if let Some(p) = pick(".tsx").or_else(|| pick(".jsx")) {
                    let to = p.with_file_name("Renamed.tsx");
                    fs::rename(p, to).unwrap();
                }
            }
            // The leaked key is removed again: the old clean verdict comes back.
            _ => {
                for p in files(root) {
                    if let Ok(s) = fs::read_to_string(&p) {
                        if s.contains(&key) {
                            let line = format!("\nconst stripeKey = \"{key}\";\n");
                            fs::write(&p, s.replace(&line, "").replace(&key, "")).unwrap();
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn same_report_with_and_without_cache_through_edits() {
        let rules: Vec<_> = crate::rule::builtin_rules().rules.iter().collect();
        let mut remembered = 0;
        for case in corpus() {
            let tmp = tempfile::tempdir().unwrap();
            let root = tmp.path().join("p");
            copy_dir(&case, &root);
            let cache = tmp.path().join("cache");
            let name = case.display().to_string();

            let plain = report(&root, None);
            assert_eq!(plain, report(&root, Some(&cache)), "{name}: cold cache");
            assert_eq!(plain, report(&root, Some(&cache)), "{name}: warm cache");
            let canonical = root.canonicalize().unwrap();
            remembered += super::ScanCache::open(&cache, &canonical, &rules)
                .unwrap()
                .len();
            for step in 0..7 {
                mutate(&root, step);
                let plain = report(&root, None);
                assert_eq!(
                    plain,
                    report(&root, Some(&cache)),
                    "{name}: after edit {step}"
                );
            }
        }
        // Otherwise the test would pass with a cache that never hits.
        assert!(remembered > 50, "only {remembered} clean files remembered");
    }

    #[test]
    fn a_cancelled_scan_stops_and_leaves_the_cache_alone() {
        use crate::scan::Cancelled;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::Arc;

        let case = corpus().into_iter().next().unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let cache = tmp.path().join("cache");
        let stop = Arc::new(AtomicBool::new(false));
        let control = ScanControl {
            cache_dir: Some(cache.clone()),
            cancel: Some(stop.clone()),
        };
        let rules = crate::rule::builtin_rules();
        // Stopped from the progress callback, as a UI thread would.
        let err = scan_with_control(rules, &case, &ScanOptions::default(), &control, &|p| {
            if matches!(p, crate::Progress::Read { .. }) {
                stop.store(true, Ordering::Relaxed);
            }
        })
        .unwrap_err();
        assert!(err.is::<Cancelled>(), "{err}");
        let saved = fs::read_dir(&cache)
            .map(|d| {
                d.flatten()
                    .filter(|e| e.file_name().to_string_lossy().ends_with(".lpc"))
                    .count()
            })
            .unwrap_or(0);
        assert_eq!(saved, 0, "a cancelled scan wrote the cache");
        // Cleared, the same control scans normally.
        stop.store(false, Ordering::Relaxed);
        assert!(
            scan_with_control(rules, &case, &ScanOptions::default(), &control, &|_| {}).is_ok()
        );
    }
}
