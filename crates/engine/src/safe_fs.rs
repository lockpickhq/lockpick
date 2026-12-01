// SPDX-License-Identifier: AGPL-3.0-only
//! Reads and writes inside a project folder that may be hostile.
//!
//! A scanned project can plant symlinks (or Windows junctions) where a fixer
//! is about to write, so that the write lands in `~/.bashrc` or
//! `~/.ssh/authorized_keys`. Every path here is relative to the project root
//! and must stay inside it: no `..`, no absolute paths, and no symlink or
//! junction anywhere between the root and the file, the file included.
//! Writes go to a new temporary file in the same folder, then `rename` over
//! the target, which replaces the directory entry instead of following it.

use anyhow::{bail, Context, Result};
use std::fs::{self, Metadata, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

fn is_link(m: &Metadata) -> bool {
    m.file_type().is_symlink() || is_reparse_point(m)
}

/// Junctions and other reparse points, which `is_symlink` may not report.
#[cfg(windows)]
fn is_reparse_point(m: &Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

#[cfg(not(windows))]
fn is_reparse_point(_: &Metadata) -> bool {
    false
}

/// Checks that `rel` is a plain relative path (`a/b.txt`).
pub fn check_rel(rel: &str) -> Result<()> {
    let p = Path::new(rel);
    let plain = !rel.is_empty()
        && !rel.contains('\0')
        && p.components().all(|c| matches!(c, Component::Normal(_)));
    if !plain {
        bail!("refusing a path outside the project: {rel:?}");
    }
    Ok(())
}

/// Resolves `root/rel` after checking every component. With `create_dirs`,
/// missing parent folders are created one by one (never through a link).
/// The returned path may not exist yet.
fn resolve(root: &Path, rel: &str, create_dirs: bool) -> Result<(PathBuf, PathBuf)> {
    check_rel(rel)?;
    let root = root
        .canonicalize()
        .with_context(|| format!("cannot open folder {}", root.display()))?;
    let parts: Vec<&std::ffi::OsStr> = Path::new(rel).iter().collect();
    let (name, dirs) = parts.split_last().expect("checked non-empty");
    let mut dir = root.clone();
    for d in dirs {
        dir.push(d);
        match fs::symlink_metadata(&dir) {
            Ok(m) if is_link(&m) => {
                bail!(
                    "refusing to write through a symlink or junction: {rel} ({} is a link)",
                    dir.display()
                )
            }
            Ok(m) if !m.is_dir() => bail!("{} is not a folder", dir.display()),
            Ok(_) => {}
            Err(e) if e.kind() == ErrorKind::NotFound && create_dirs => {
                fs::create_dir(&dir).with_context(|| format!("creating {}", dir.display()))?;
            }
            Err(e) if e.kind() == ErrorKind::NotFound => {
                // Nothing exists below: the file cannot exist either.
                let target = root.join(rel);
                return Ok((root, target));
            }
            Err(e) => return Err(e).with_context(|| format!("checking {}", dir.display())),
        }
    }
    // The folders exist now: their real path must still be inside the root.
    let real = dir
        .canonicalize()
        .with_context(|| format!("resolving {}", dir.display()))?;
    if !real.starts_with(&root) {
        bail!("refusing a path that leaves the project: {rel}");
    }
    let target = real.join(name);
    if let Ok(m) = fs::symlink_metadata(&target) {
        if is_link(&m) {
            bail!("refusing to write through a symlink or junction: {rel}");
        }
        if !m.is_file() {
            bail!("{rel} is not a regular file");
        }
    }
    Ok((root, target))
}

/// Checks that `rel` could be written without leaving the project.
pub fn check(root: &Path, rel: &str) -> Result<()> {
    resolve(root, rel, false).map(|_| ())
}

/// Reads `root/rel` (lossy UTF-8), `None` if it does not exist.
pub fn read(root: &Path, rel: &str) -> Result<Option<String>> {
    let (_, path) = resolve(root, rel, false)?;
    match fs::read(&path) {
        Ok(b) => Ok(Some(String::from_utf8_lossy(&b).into_owned())),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("reading {rel}")),
    }
}

/// Reads `root/rel` exactly as stored, `None` if it does not exist.
pub fn read_bytes(root: &Path, rel: &str) -> Result<Option<Vec<u8>>> {
    let (_, path) = resolve(root, rel, false)?;
    match fs::read(&path) {
        Ok(b) => Ok(Some(b)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("reading {rel}")),
    }
}

/// The real path `root/rel` would be written to, after the same checks as
/// [`write`], creating missing parent folders. The file may not exist yet.
/// For callers that stage several writes and rename them together.
pub fn target_for_write(root: &Path, rel: &str) -> Result<PathBuf> {
    resolve(root, rel, true).map(|(_, target)| target)
}

/// Like [`target_for_write`], without creating folders.
pub fn target(root: &Path, rel: &str) -> Result<PathBuf> {
    resolve(root, rel, false).map(|(_, target)| target)
}

/// Writes `root/rel` atomically: a new temporary file in the same folder,
/// then a rename over the target.
pub fn write(root: &Path, rel: &str, content: &str) -> Result<()> {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let (_, target) = resolve(root, rel, true)?;
    let dir = target.parent().expect("inside the root");
    let name = target
        .file_name()
        .expect("has a name")
        .to_string_lossy()
        .into_owned();
    let existing = fs::symlink_metadata(&target).ok();
    let (tmp, mut file) = loop {
        let tmp = dir.join(format!(
            ".{name}.lockpick-{}-{}.tmp",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        // create_new: fails on anything already there, a dangling link included.
        match OpenOptions::new().write(true).create_new(true).open(&tmp) {
            Ok(f) => break (tmp, f),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e).with_context(|| format!("writing {rel}")),
        }
    };
    let done = (|| -> Result<()> {
        file.write_all(content.as_bytes())?;
        file.sync_all()?;
        drop(file);
        if let Some(m) = existing.as_ref().filter(|m| m.is_file()) {
            fs::set_permissions(&tmp, m.permissions())?;
        }
        fs::rename(&tmp, &target)?;
        Ok(())
    })();
    if done.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    done.with_context(|| format!("writing {rel}"))
}

/// Deletes `root/rel` (a regular file, never a link's target).
pub fn remove(root: &Path, rel: &str) -> Result<()> {
    let (_, target) = resolve(root, rel, false)?;
    match fs::remove_file(&target) {
        Err(e) if e.kind() != ErrorKind::NotFound => {
            Err(e).with_context(|| format!("deleting {rel}"))
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_paths_outside() {
        for bad in ["", "..", "../x", "/etc/passwd", "a/../../x", "a\0b"] {
            assert!(check_rel(bad).is_err(), "{bad}");
        }
        #[cfg(windows)]
        for bad in [r"C:\x", r"\\server\share\x", r"\x"] {
            assert!(check_rel(bad).is_err(), "{bad}");
        }
        assert!(check_rel("supabase/migrations/1_x.sql").is_ok());
    }

    #[test]
    fn writes_creates_and_removes() {
        let tmp = tempfile::tempdir().unwrap();
        write(tmp.path(), "a/b/c.txt", "one").unwrap();
        assert_eq!(
            read(tmp.path(), "a/b/c.txt").unwrap().as_deref(),
            Some("one")
        );
        write(tmp.path(), "a/b/c.txt", "two").unwrap();
        assert_eq!(
            read(tmp.path(), "a/b/c.txt").unwrap().as_deref(),
            Some("two")
        );
        assert_eq!(fs::read_dir(tmp.path().join("a/b")).unwrap().count(), 1);
        remove(tmp.path(), "a/b/c.txt").unwrap();
        assert_eq!(read(tmp.path(), "a/b/c.txt").unwrap(), None);
        assert_eq!(read(tmp.path(), "nope/x").unwrap(), None);
    }
}
