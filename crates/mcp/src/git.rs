// SPDX-License-Identifier: AGPL-3.0-only
//! The few git commands the hook and `diff_since` need, run defensively.
//!
//! The engine never runs git on a scanned folder (a repository's own
//! `.git/config` can make git execute commands). Here git does run, because
//! there is no other way to read staged content or an old commit, but only
//! in the repository the user is committing to or has pointed an agent at,
//! and only **plumbing** commands that never touch the work tree:
//! `rev-parse`, `diff-index --cached`, `ls-files --stage`, `ls-tree` and
//! `cat-file --batch`. None of them runs clean/smudge filters, textconv,
//! external diff drivers, a pager or hooks. On top of that every call:
//!
//! - turns off `core.fsmonitor` (a configured command git would run) and
//!   optional locks,
//! - never prompts (`GIT_TERMINAL_PROMPT=0`) and passes user input after
//!   `--end-of-options` or `--`, so a "ref" can never become a flag.

use anyhow::{bail, Context, Result};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Files bigger than this are not read from git (the engine skips them too).
pub const MAX_BLOB_BYTES: u64 = 2 * 1024 * 1024;
/// At most this much content is read from an old commit for `diff_since`.
pub const MAX_TREE_BYTES: u64 = 256 * 1024 * 1024;

fn git(dir: &Path) -> Command {
    let mut c = Command::new("git");
    c.current_dir(dir)
        .args([
            "-c",
            "core.fsmonitor=false",
            "-c",
            "core.quotePath=false",
            "--no-pager",
            "--no-optional-locks",
        ])
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env_remove("GIT_EXTERNAL_DIFF")
        .env_remove("GIT_PAGER")
        .stdin(Stdio::null())
        .stderr(Stdio::piped());
    c
}

fn run(dir: &Path, args: &[&str]) -> Result<Vec<u8>> {
    let out = git(dir)
        .args(args)
        .output()
        .context("could not run git (is it installed and on PATH?)")?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        bail!("git {} failed: {}", args.first().unwrap_or(&""), err.trim());
    }
    Ok(out.stdout)
}

fn line(bytes: Vec<u8>) -> Result<String> {
    let s = String::from_utf8(bytes).context("git printed a non-UTF-8 path")?;
    Ok(s.trim_end_matches(['\n', '\r']).to_string())
}

/// Splits `-z` output into strings; non-UTF-8 paths are dropped (the engine
/// cannot report or fix them exactly either).
fn nul_split(bytes: &[u8]) -> Vec<String> {
    bytes
        .split(|b| *b == 0)
        .filter(|s| !s.is_empty())
        .filter_map(|s| std::str::from_utf8(s).ok().map(str::to_string))
        .collect()
}

/// The top folder of the work tree that contains `dir`.
pub fn toplevel(dir: &Path) -> Result<PathBuf> {
    Ok(PathBuf::from(line(run(
        dir,
        &["rev-parse", "--show-toplevel"],
    )?)?))
}

/// Absolute path git uses for `name` inside the repository's git folder
/// (`hooks` honours `core.hooksPath`).
pub fn git_path(dir: &Path, name: &str) -> Result<PathBuf> {
    let p = PathBuf::from(line(run(
        dir,
        &["rev-parse", "--path-format=absolute", "--git-path", name],
    )?)?);
    Ok(p)
}

/// The repository's common git folder (shared by linked worktrees).
pub fn common_dir(dir: &Path) -> Result<PathBuf> {
    Ok(PathBuf::from(line(run(
        dir,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    )?)?))
}

/// Resolves a user-given revision to a commit id. Fails for anything that is
/// not a commit, including strings that look like options.
pub fn resolve_commit(dir: &Path, rev: &str) -> Result<String> {
    if rev.is_empty() || rev.len() > 256 || rev.chars().any(|c| c.is_control()) {
        bail!("not a git revision: {rev:?}");
    }
    let spec = format!("{rev}^{{commit}}");
    let out = run(
        dir,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            "--end-of-options",
            &spec,
        ],
    )
    .with_context(|| format!("{rev:?} is not a commit in this repository"))?;
    let id = line(out)?;
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_hexdigit()) {
        bail!("{rev:?} is not a commit in this repository");
    }
    Ok(id)
}

fn has_head(dir: &Path) -> bool {
    git(dir)
        .args(["rev-parse", "--verify", "--quiet", "HEAD^{commit}"])
        .stdout(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// Paths (relative to the top folder) added, copied, modified or renamed in
/// the index: what `git commit` is about to record.
pub fn staged_paths(top: &Path) -> Result<Vec<String>> {
    let out = if has_head(top) {
        run(
            top,
            &[
                "diff-index",
                "--cached",
                "--name-only",
                "--no-renames",
                "--diff-filter=ACMR",
                "-z",
                "HEAD",
                "--",
            ],
        )?
    } else {
        // First commit: everything in the index is new.
        run(top, &["ls-files", "--cached", "-z", "--"])?
    };
    Ok(nul_split(&out))
}

/// Blob ids of index entries (stage 0) for the given paths.
pub fn index_blobs(top: &Path, paths: &[String]) -> Result<BTreeMap<String, String>> {
    if paths.is_empty() {
        return Ok(BTreeMap::new());
    }
    let mut args = vec!["ls-files", "--stage", "-z", "--"];
    args.extend(paths.iter().map(String::as_str));
    let out = run(top, &args)?;
    let mut blobs = BTreeMap::new();
    for entry in nul_split(&out) {
        // "<mode> <id> <stage>\t<path>"
        let Some((meta, path)) = entry.split_once('\t') else {
            continue;
        };
        let mut it = meta.split(' ');
        let (Some(mode), Some(id), Some("0")) = (it.next(), it.next(), it.next()) else {
            continue;
        };
        // Regular files only: no symlinks (120000) or submodules (160000).
        if mode.starts_with("100") {
            blobs.insert(path.to_string(), id.to_string());
        }
    }
    Ok(blobs)
}

/// Blob ids of every regular file in a commit's tree.
pub fn tree_blobs(dir: &Path, commit: &str) -> Result<BTreeMap<String, String>> {
    let out = run(
        dir,
        &[
            "ls-tree",
            "-r",
            "-z",
            "--full-tree",
            "--end-of-options",
            commit,
        ],
    )?;
    let mut blobs = BTreeMap::new();
    for entry in nul_split(&out) {
        // "<mode> blob <id>\t<path>"
        let Some((meta, path)) = entry.split_once('\t') else {
            continue;
        };
        let mut it = meta.split(' ');
        let (Some(mode), Some("blob"), Some(id)) = (it.next(), it.next(), it.next()) else {
            continue;
        };
        if mode.starts_with("100") {
            blobs.insert(path.to_string(), id.to_string());
        }
    }
    Ok(blobs)
}

/// Reads blobs as UTF-8 text through one `cat-file --batch`. Blobs that are
/// too big, binary or not UTF-8 are left out, like the engine does for files
/// on disk. Stops adding content past `budget` bytes.
pub fn read_blobs(
    dir: &Path,
    blobs: &BTreeMap<String, String>,
    budget: u64,
) -> Result<BTreeMap<String, String>> {
    let mut out = BTreeMap::new();
    if blobs.is_empty() {
        return Ok(out);
    }
    let mut child = git(dir)
        .args(["cat-file", "--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .context("could not run git (is it installed and on PATH?)")?;
    let mut stdin = child.stdin.take().expect("piped");
    let ids: Vec<String> = blobs.values().cloned().collect();
    // Object ids are hex, so one per line is unambiguous. Writing happens on
    // its own thread so a big batch cannot deadlock on full pipes.
    let writer = std::thread::spawn(move || -> std::io::Result<()> {
        for id in ids {
            writeln!(stdin, "{id}")?;
        }
        Ok(())
    });
    let mut reader = BufReader::new(child.stdout.take().expect("piped"));
    let mut used = 0u64;
    for path in blobs.keys() {
        let mut header = String::new();
        if reader.read_line(&mut header)? == 0 {
            break;
        }
        // "<id> blob <size>" or "<id> missing".
        let size = match header.trim_end().rsplit_once(' ') {
            Some((head, size)) if head.ends_with(" blob") => size.parse::<u64>().ok(),
            _ => None,
        };
        let Some(size) = size else { continue };
        if size > MAX_BLOB_BYTES || used + size > budget {
            std::io::copy(&mut (&mut reader).take(size + 1), &mut std::io::sink())?;
            continue;
        }
        let mut buf = Vec::new();
        (&mut reader).take(size + 1).read_to_end(&mut buf)?; // content + '\n'
        buf.truncate(size as usize);
        if buf.contains(&0) {
            continue;
        }
        if let Ok(text) = String::from_utf8(buf) {
            used += size;
            out.insert(path.clone(), text);
        }
    }
    drop(reader);
    let _ = writer.join();
    let status = child.wait()?;
    if !status.success() {
        bail!("git cat-file failed");
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_nul_output() {
        assert_eq!(nul_split(b"a\0b c\0\0"), vec!["a", "b c"]);
    }

    #[test]
    fn rejects_option_like_and_control_revisions() {
        let dir = tempfile::tempdir().unwrap();
        for bad in ["", "a\nb", &"x".repeat(300)] {
            assert!(resolve_commit(dir.path(), bad).is_err(), "{bad:?}");
        }
    }
}
