// SPDX-License-Identifier: AGPL-3.0-only
//! Which files git tracks, read straight from `.git/index`.
//!
//! Lockpick never runs `git` on a scanned folder: the folder's own
//! `.git/config` can make git execute commands (`core.fsmonitor`, hooks,
//! `core.sshCommand`, ...), and scanning code you do not trust is the whole
//! point of a scanner. Reading the index file is plain parsing: no config,
//! no hooks, no child process.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Index files bigger than this are ignored (a huge monorepo index is ~100 MB).
const MAX_INDEX_BYTES: u64 = 256 * 1024 * 1024;

/// Paths tracked by git under `root`, relative to it with `/` separators.
/// `None` when `root` is not inside a git work tree or the index is unreadable.
pub fn tracked(root: &Path) -> Option<HashSet<String>> {
    let (index, prefix) = locate(root)?;
    let meta = std::fs::metadata(&index).ok()?;
    if !meta.is_file() || meta.len() > MAX_INDEX_BYTES {
        return None;
    }
    let bytes = std::fs::read(&index).ok()?;
    let paths = parse(&bytes, 20).or_else(|| parse(&bytes, 32))?;
    Some(
        paths
            .into_iter()
            .filter_map(|p| {
                if prefix.is_empty() {
                    Some(p)
                } else {
                    p.strip_prefix(&prefix)
                        .and_then(|r| r.strip_prefix('/'))
                        .map(str::to_string)
                }
            })
            .collect(),
    )
}

/// Finds the index of the work tree that contains `root`, and `root`'s path
/// inside that work tree.
fn locate(root: &Path) -> Option<(PathBuf, String)> {
    for dir in root.ancestors() {
        let dotgit = dir.join(".git");
        let Ok(meta) = std::fs::symlink_metadata(&dotgit) else {
            continue;
        };
        let gitdir = if meta.is_dir() {
            dotgit
        } else if meta.is_file() {
            // Linked worktrees and submodules: "gitdir: <path>".
            let text = std::fs::read_to_string(&dotgit).ok()?;
            let target = text.lines().next()?.strip_prefix("gitdir:")?.trim();
            dir.join(target)
        } else {
            return None;
        };
        let prefix = root
            .strip_prefix(dir)
            .ok()?
            .components()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        return Some((gitdir.join("index"), prefix));
    }
    None
}

fn be32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn be16(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

/// Parses index versions 2, 3 and 4 (`hash_len` is 20 for SHA-1, 32 for SHA-256).
fn parse(b: &[u8], hash_len: usize) -> Option<Vec<String>> {
    if b.get(..4)? != b"DIRC" {
        return None;
    }
    let version = be32(b, 4)?;
    if !(2..=4).contains(&version) {
        return None;
    }
    let count = be32(b, 8)? as usize;
    // Every entry takes at least 40 bytes of stat data + hash + flags.
    if count > b.len() / (42 + hash_len) {
        return None;
    }
    let mut out = Vec::with_capacity(count);
    let mut at = 12;
    let mut prev: Vec<u8> = Vec::new();
    for _ in 0..count {
        let start = at;
        let flags_at = start + 40 + hash_len;
        let flags = be16(b, flags_at)?;
        let mut name_at = flags_at + 2;
        if flags & 0x4000 != 0 {
            if version < 3 {
                return None;
            }
            name_at += 2;
        }
        if version == 4 {
            // Prefix compression: drop N bytes from the previous path, then
            // append the NUL-terminated suffix.
            let (strip, used) = varint(b.get(name_at..)?)?;
            let keep = prev.len().checked_sub(strip)?;
            let suffix_at = name_at + used;
            let len = b.get(suffix_at..)?.iter().position(|&c| c == 0)?;
            prev.truncate(keep);
            prev.extend_from_slice(&b[suffix_at..suffix_at + len]);
            at = suffix_at + len + 1;
        } else {
            let len = b.get(name_at..)?.iter().position(|&c| c == 0)?;
            prev = b[name_at..name_at + len].to_vec();
            // Entries are NUL-padded to a multiple of 8 bytes.
            let entry_len = name_at - start + len;
            at = start + (entry_len + 8) / 8 * 8;
            if at > b.len() {
                return None;
            }
        }
        if prev.is_empty() {
            return None;
        }
        out.push(String::from_utf8_lossy(&prev).into_owned());
    }
    Some(out)
}

/// The offset encoding git uses for v4 path prefixes.
fn varint(b: &[u8]) -> Option<(usize, usize)> {
    let mut i = 0;
    let mut c = *b.first()?;
    let mut v = usize::from(c & 0x7f);
    while c & 0x80 != 0 {
        i += 1;
        c = *b.get(i)?;
        v = v.checked_add(1)?.checked_mul(128)? | usize::from(c & 0x7f);
    }
    Some((v, i + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, v4_strip: Option<usize>) -> Vec<u8> {
        let mut e = vec![0u8; 40 + 20];
        e.extend_from_slice(&(name.len().min(0xfff) as u16).to_be_bytes());
        match v4_strip {
            Some(n) => {
                assert!(n < 0x80);
                e.push(n as u8);
                e.extend_from_slice(name.as_bytes());
                e.push(0);
            }
            None => {
                e.extend_from_slice(name.as_bytes());
                let len = e.len();
                e.resize((len + 8) / 8 * 8, 0);
            }
        }
        e
    }

    fn index(version: u32, entries: &[Vec<u8>]) -> Vec<u8> {
        let mut b = b"DIRC".to_vec();
        b.extend_from_slice(&version.to_be_bytes());
        b.extend_from_slice(&(entries.len() as u32).to_be_bytes());
        for e in entries {
            b.extend_from_slice(e);
        }
        b.extend_from_slice(&[0u8; 20]);
        b
    }

    #[test]
    fn parses_v2_and_v4() {
        let v2 = index(2, &[entry(".env", None), entry("src/app.ts", None)]);
        assert_eq!(parse(&v2, 20).unwrap(), vec![".env", "src/app.ts"]);
        // "src/a.ts", then "src/b.ts" stored as strip 4 ("a.ts") + "b.ts".
        let v4 = index(4, &[entry("src/a.ts", Some(0)), entry("b.ts", Some(4))]);
        assert_eq!(parse(&v4, 20).unwrap(), vec!["src/a.ts", "src/b.ts"]);
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse(b"", 20).is_none());
        assert!(parse(b"DIRC\0\0\0\x02\xff\xff\xff\xff", 20).is_none());
        let mut v2 = index(2, &[entry("a", None)]);
        v2.truncate(30);
        assert!(parse(&v2, 20).is_none());
    }

    #[test]
    fn varints() {
        assert_eq!(varint(&[0x05]), Some((5, 1)));
        // git's encoding: 0x80 0x00 is 128.
        assert_eq!(varint(&[0x80, 0x00]), Some((128, 2)));
        assert_eq!(varint(&[0x80]), None);
    }
}
