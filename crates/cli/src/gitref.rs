// SPDX-License-Identifier: AGPL-3.0-only
//! A git commit's files, copied into a temporary folder, so `lockpick ci
//! --baseline <ref>` can scan the base of a pull request exactly as it
//! scans the head (C5).
//!
//! The engine never runs git on a scanned folder: a folder's `.git/config`
//! can make git run commands. This is the one place the CLI does, only for
//! `lockpick ci`, and only with plumbing that reads objects (`rev-parse`,
//! `ls-tree`, `cat-file --batch`, `read-tree --index-output`): no checkout,
//! so no smudge filters, no hooks, no fsmonitor, no pager, no network. On
//! top of that, every setting known to run a command is overridden on the
//! command line, and lazy fetching of missing objects is off. A baseline
//! file (`--baseline report.json`) needs no git at all.

use anyhow::{bail, Context, Result};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Component, Path};
use std::process::{Command, Stdio};

/// Files bigger than this are not copied (the engine skips them anyway).
const MAX_BLOB: u64 = 4 * 1024 * 1024;

/// `git` with every command-running setting neutralized.
pub(crate) fn git(dir: &Path) -> Command {
    let mut c = Command::new("git");
    c.current_dir(dir)
        .args([
            "-c",
            "core.fsmonitor=false",
            "-c",
            "core.hooksPath=",
            "-c",
            "core.sshCommand=",
            "-c",
            "core.pager=cat",
            "-c",
            "core.askPass=",
            "-c",
            "credential.helper=",
            "-c",
            "diff.external=",
            "-c",
            "protocol.allow=never",
            // `log.showSignature` + a commit with a `gpgsig` header would run
            // `gpg.program` from the scanned repository's config.
            "-c",
            "log.showSignature=false",
            "-c",
            "gpg.program=",
            "-c",
            "gpg.ssh.program=",
            "-c",
            "gpg.x509.program=",
        ])
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_PAGER", "cat")
        .env("LC_ALL", "C")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_EXTERNAL_DIFF")
        .stdin(Stdio::null());
    c
}

pub(crate) fn output(mut c: Command, what: &str) -> Result<Vec<u8>> {
    let o = c
        .output()
        .with_context(|| format!("running git ({what}); is git installed?"))?;
    if !o.status.success() {
        let err = String::from_utf8_lossy(&o.stderr);
        bail!(
            "git {what} failed: {}",
            crate::render::clean(err.lines().next().unwrap_or("").trim())
        );
    }
    Ok(o.stdout)
}

/// A revision as typed: no option injection, nothing unprintable.
pub fn valid_rev(rev: &str) -> bool {
    !rev.is_empty()
        && rev.len() <= 255
        && !rev.starts_with('-')
        && rev.chars().all(|c| c.is_ascii_graphic() || !c.is_ascii())
        && !rev.chars().any(char::is_control)
}

/// A path from a git tree that is safe to create under the copy's root.
pub(crate) fn safe_rel(rel: &str) -> bool {
    let p = Path::new(rel);
    !rel.is_empty()
        && !rel.contains('\\')
        && !rel.contains(':')
        && p.components().all(|c| match c {
            Component::Normal(n) => !n.to_string_lossy().eq_ignore_ascii_case(".git"),
            _ => false,
        })
}

/// Copies the files of `rev` (as seen from the folder `dir`, which may be a
/// subfolder of the repository) into `into`, and writes an index there so
/// the engine knows they are committed. Returns the full commit id.
pub fn materialize(dir: &Path, rev: &str, into: &Path) -> Result<String> {
    if !valid_rev(rev) {
        bail!("not a git revision: {rev:?}");
    }
    let mut c = git(dir);
    c.args(["rev-parse", "--verify", "--quiet", "--end-of-options"])
        .arg(format!("{rev}^{{commit}}"));
    let sha = String::from_utf8(output(c, "rev-parse")?)?
        .trim()
        .to_string();
    if sha.len() < 40 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
        bail!("{rev} is not a commit here");
    }

    // Without --full-tree, ls-tree lists the current folder, relative to it.
    let mut c = git(dir);
    c.args(["ls-tree", "-r", "-z", "--end-of-options", &sha]);
    let listing = output(c, "ls-tree")?;
    let mut blobs: Vec<(String, String)> = Vec::new();
    for rec in listing.split(|b| *b == 0).filter(|r| !r.is_empty()) {
        let rec = String::from_utf8_lossy(rec);
        let Some((meta, rel)) = rec.split_once('\t') else {
            continue;
        };
        let mut f = meta.split(' ');
        let (Some(mode), Some(kind), Some(oid)) = (f.next(), f.next(), f.next()) else {
            continue;
        };
        // Regular files only: no symlinks (120000), no submodules (160000).
        if kind == "blob" && (mode == "100644" || mode == "100755") && safe_rel(rel) {
            blobs.push((oid.to_string(), rel.to_string()));
        }
    }

    let mut child = git(dir)
        .args(["cat-file", "--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("running git cat-file")?;
    let mut stdin = child.stdin.take().context("git stdin")?;
    let oids: Vec<String> = blobs.iter().map(|(o, _)| o.clone()).collect();
    // Write the requests from another thread: git answers while it reads.
    let writer = std::thread::spawn(move || -> std::io::Result<()> {
        for o in oids {
            writeln!(stdin, "{o}")?;
        }
        Ok(())
    });
    let mut out = BufReader::new(child.stdout.take().context("git stdout")?);
    for (oid, rel) in &blobs {
        let mut header = String::new();
        out.read_line(&mut header)?;
        let mut h = header.split_whitespace();
        let (Some(got), Some(kind), Some(size)) = (h.next(), h.next(), h.next()) else {
            bail!("git cat-file: unexpected answer for {rel}");
        };
        if got != oid || kind != "blob" {
            bail!("git cat-file: unexpected object for {rel}");
        }
        let size: u64 = size.parse().context("git cat-file size")?;
        let mut body = Vec::new();
        out.by_ref().take(size).read_to_end(&mut body)?;
        let mut nl = [0u8; 1];
        out.read_exact(&mut nl)?;
        if size > MAX_BLOB {
            continue;
        }
        let path = into.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .and_then(|mut f| f.write_all(&body))
            .with_context(|| format!("copying {rel}"))?;
    }
    writer
        .join()
        .map_err(|_| anyhow::anyhow!("git cat-file writer"))??;
    child.wait()?;

    // An index listing the commit's files, so committed-file rules (an
    // .env in git) see the copy like the original.
    let git_dir = into.join(".git");
    std::fs::create_dir_all(&git_dir)?;
    let mut c = git(dir);
    c.arg("read-tree")
        .arg(format!(
            "--index-output={}",
            git_dir.join("index").display()
        ))
        .args(["--end-of-options", &sha]);
    // The index lists paths from the repository root; ls-tree gave paths
    // relative to `dir`. Read the subtree when `dir` is a subfolder.
    let prefix = String::from_utf8(output(
        {
            let mut p = git(dir);
            p.args(["rev-parse", "--show-prefix"]);
            p
        },
        "rev-parse --show-prefix",
    )?)?;
    let prefix = prefix.trim().trim_end_matches('/');
    if !prefix.is_empty() {
        c = git(dir);
        c.arg("read-tree")
            .arg(format!(
                "--index-output={}",
                git_dir.join("index").display()
            ))
            .args(["--end-of-options", &format!("{sha}:{prefix}")]);
    }
    // A missing index only makes committed-file rules quieter: not fatal.
    let _ = output(c, "read-tree");
    Ok(sha)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn revisions_cannot_be_options() {
        for ok in [
            "main",
            "origin/main",
            "HEAD~1",
            "v0.1.2",
            "a1b2c3d",
            "feature/ação",
        ] {
            assert!(valid_rev(ok), "{ok}");
        }
        for bad in ["", "-c", "--output=x", "a b", "a\nb", "x\u{1b}[2J"] {
            assert!(!valid_rev(bad), "{bad:?}");
        }
    }

    #[test]
    fn tree_paths_stay_inside() {
        for ok in ["a.ts", "src/lib/a.ts", ".env", ".github/workflows/x.yml"] {
            assert!(safe_rel(ok), "{ok}");
        }
        for bad in [
            "",
            "../x",
            "a/../../x",
            "/etc/passwd",
            ".git/config",
            "a/.GIT/x",
            "c:x",
            "a\\b",
        ] {
            assert!(!safe_rel(bad), "{bad:?}");
        }
    }

    fn sh(dir: &Path, args: &[&str]) {
        let o = Command::new("git")
            .current_dir(dir)
            .args(args)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@t")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@t")
            .output()
            .unwrap();
        assert!(
            o.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
    }

    #[test]
    fn copies_a_commit_and_its_index_without_running_config() {
        if Command::new("git").arg("--version").output().is_err() {
            return; // no git on this machine
        }
        let repo = tempfile::tempdir().unwrap();
        let r = repo.path();
        sh(r, &["init", "-q"]);
        std::fs::create_dir_all(r.join("app/src")).unwrap();
        std::fs::write(r.join("app/src/a.ts"), "one\n").unwrap();
        std::fs::write(r.join("app/.env"), "K=1\n").unwrap();
        sh(r, &["add", "-A"]);
        sh(r, &["commit", "-qm", "one"]);
        std::fs::write(r.join("app/src/a.ts"), "two\n").unwrap();
        // A hostile setting that would run a command if git honoured it.
        let marker = r.join("pwned");
        let cmd = format!("touch '{}'", marker.display()).replace('\\', "/");
        sh(r, &["config", "core.fsmonitor", &cmd]);
        sh(r, &["config", "core.pager", &cmd]);

        let out = tempfile::tempdir().unwrap();
        let sha = materialize(&r.join("app"), "HEAD", out.path()).unwrap();
        assert_eq!(sha.len(), 40);
        assert_eq!(
            std::fs::read_to_string(out.path().join("src/a.ts")).unwrap(),
            "one\n"
        );
        assert!(out.path().join(".env").exists());
        assert!(out.path().join(".git/index").exists());
        assert!(!marker.exists(), "a repository setting ran a command");
        assert!(materialize(r, "--output=x", out.path()).is_err());
        assert!(materialize(r, "no-such-branch", out.path()).is_err());
    }
}
