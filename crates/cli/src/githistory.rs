// SPDX-License-Identifier: AGPL-3.0-only
//! `lockpick scan --git-history`: secrets that were committed once and are
//! gone from the current files, but still sit in the git history, where
//! anyone with a copy of the repository can read them.
//!
//! Every file version the history holds (one per distinct blob, across all
//! branches and tags) that is not in HEAD is read with the same safe git
//! plumbing as `lockpick ci --baseline` ([`crate::gitref`]: no checkout, no
//! hooks, no filters, every command-running setting off), copied into a
//! temporary folder under its own path, and scanned with the secret rules
//! only. Versions of one path go to separate "layers" so each keeps its real
//! path (rules look at paths). Nothing goes online and nothing is written
//! to the repository.

use crate::gitref::{git, output, safe_rel};
use anyhow::{bail, Context, Result};
use lockpick_engine::model::Category;
use lockpick_engine::{scan, Finding, RuleSet, ScanOptions, L};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::Stdio;

/// Versions bigger than this are not read (a secret file is small).
const MAX_BLOB: u64 = 1024 * 1024;
/// Ceilings for one history scan (about 5 ms per version): past any of
/// them the scan stops reading, and the report says the history was cut.
/// Versions are read newest first (`rev-list` order), so a cut drops the
/// oldest ones.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Old file versions read.
    pub versions: usize,
    /// Bytes read from git: file versions, and the `log --raw` listing.
    pub bytes: u64,
    /// Wall time for the whole history scan (`--git-history-timeout`).
    pub time: std::time::Duration,
}

/// Default of `--git-history-timeout`, in seconds: short enough for a CI job.
pub const DEFAULT_TIMEOUT_SECS: u64 = 120;

impl Default for Limits {
    fn default() -> Self {
        Limits {
            versions: 20_000,
            bytes: 256 * 1024 * 1024,
            time: std::time::Duration::from_secs(DEFAULT_TIMEOUT_SECS),
        }
    }
}

/// Paths whose history is noise for secrets: lockfiles, vendored and built
/// code, and ignore files (a historical .gitignore must not hide a
/// historical .env from the scan of its layer).
fn skipped(rel: &str) -> bool {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    matches!(
        name,
        "package-lock.json"
            | "yarn.lock"
            | "pnpm-lock.yaml"
            | "bun.lockb"
            | "Cargo.lock"
            | "poetry.lock"
            | ".gitignore"
            | ".lockpickignore"
    ) || rel
        .split('/')
        .any(|c| matches!(c, "node_modules" | "dist" | "build" | ".next" | "vendor"))
}

/// What the history scan found and how much it read.
pub struct History {
    pub findings: Vec<Finding>,
    /// Distinct old file versions scanned.
    pub versions: usize,
    pub commits: usize,
    /// A shallow clone (`fetch-depth: 1`): most of the history is not here.
    pub shallow: bool,
    /// A ceiling of [`Limits`] stopped the scan before every old version
    /// was read: the oldest ones were left out.
    pub truncated: bool,
}

fn lines(bytes: &[u8]) -> impl Iterator<Item = &str> {
    std::str::from_utf8(bytes)
        .unwrap_or("")
        .lines()
        .filter(|l| !l.is_empty())
}

/// The secret rules: the only ones that mean something for old versions.
fn secret_rules(rules: &RuleSet) -> Vec<String> {
    rules
        .rules
        .iter()
        .filter(|r| Category::from_rule(&r.rule.category, &r.rule.id) == Category::Secrets)
        .map(|r| r.rule.id.clone())
        .collect()
}

/// The text of a finding's flagged line (masked by the engine), to tell
/// one leaked value from another at the same place.
fn flagged(f: &Finding) -> String {
    f.snippet
        .iter()
        .find(|s| s.highlight)
        .map(|s| s.text.trim().to_string())
        .unwrap_or_default()
}

pub fn scan_history(
    dir: &Path,
    rules: &RuleSet,
    current: &[Finding],
    limits: Limits,
) -> Result<History> {
    // Where `dir` sits in the repository (also: is it one at all).
    let prefix = String::from_utf8(
        output(
            {
                let mut c = git(dir);
                c.args(["rev-parse", "--show-prefix"]);
                c
            },
            "rev-parse",
        )
        .context("--git-history needs a git repository")?,
    )?;
    let prefix = prefix.trim().to_string();
    let started = std::time::Instant::now();
    let shallow = {
        let mut c = git(dir);
        c.args(["rev-parse", "--is-shallow-repository"]);
        output(c, "rev-parse --is-shallow-repository")
            .map(|o| String::from_utf8_lossy(&o).trim() == "true")
            .unwrap_or(false)
    };

    // HEAD's versions are the current files: the normal scan covers them.
    let mut in_head: HashSet<String> = HashSet::new();
    let mut c = git(dir);
    c.args(["ls-tree", "-r", "-z", "HEAD"]);
    if let Ok(listing) = output(c, "ls-tree") {
        for rec in listing.split(|b| *b == 0).filter(|r| !r.is_empty()) {
            let rec = String::from_utf8_lossy(rec);
            if let Some((meta, _)) = rec.split_once('\t') {
                if let Some(oid) = meta.split(' ').nth(2) {
                    in_head.insert(oid.to_string());
                }
            }
        }
    }

    let commits = {
        let mut c = git(dir);
        c.args(["rev-list", "--all", "--count"]);
        String::from_utf8(output(c, "rev-list --count")?)?
            .trim()
            .parse()
            .unwrap_or(0)
    };

    // Every object reachable from any ref, with the path it was first seen at.
    let mut c = git(dir);
    c.args(["rev-list", "--all", "--objects"]);
    let listing = output(c, "rev-list --objects")?;
    let mut candidates: Vec<(String, String)> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    // `rev-list --objects` names each blob once, at one path. When that
    // path is noise (node_modules, a lockfile...), the same content may
    // also live at a path that is not: look those up below.
    let mut noise_only: HashSet<String> = HashSet::new();
    let mut truncated = false;
    for l in lines(&listing) {
        let Some((oid, path)) = l.split_once(' ') else {
            continue;
        };
        let Some(rel) = path.strip_prefix(prefix.as_str()) else {
            continue;
        };
        if in_head.contains(oid) || !safe_rel(rel) {
            continue;
        }
        if skipped(rel) {
            noise_only.insert(oid.to_string());
            continue;
        }
        if seen.insert(oid.into()) {
            candidates.push((oid.to_string(), rel.to_string()));
        }
    }
    if !noise_only.is_empty() {
        let deadline = started + limits.time;
        let (more, cut) = other_paths(dir, &prefix, &noise_only, limits.bytes, deadline)?;
        truncated |= cut;
        for (oid, rel) in more {
            if seen.insert(oid.clone()) {
                candidates.push((oid, rel));
            }
        }
    }

    // Keep blobs (trees have paths too) that are small enough.
    let mut child = git(dir)
        .args(["cat-file", "--batch-check"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("running git cat-file")?;
    let mut stdin = child.stdin.take().context("git stdin")?;
    let oids: Vec<String> = candidates.iter().map(|(o, _)| o.clone()).collect();
    let writer = std::thread::spawn(move || -> std::io::Result<()> {
        for o in oids {
            writeln!(stdin, "{o}")?;
        }
        Ok(())
    });
    let mut checks = String::new();
    child
        .stdout
        .take()
        .context("git stdout")?
        .read_to_string(&mut checks)?;
    writer
        .join()
        .map_err(|_| anyhow::anyhow!("git cat-file writer"))??;
    child.wait()?;
    let mut blobs: Vec<(String, String)> = Vec::new();
    for ((oid, rel), check) in candidates.into_iter().zip(checks.lines()) {
        let mut f = check.split(' ');
        let (Some(got), Some(kind), Some(size)) = (f.next(), f.next(), f.next()) else {
            continue;
        };
        if got == oid && kind == "blob" && size.parse::<u64>().is_ok_and(|s| s <= MAX_BLOB) {
            blobs.push((oid, rel));
        }
    }

    // Read them into layers: the n-th old version of a path goes to layer n.
    let tmp = tempfile::tempdir().context("temporary folder")?;
    let mut layer_of_path: HashMap<String, usize> = HashMap::new();
    let mut origin: HashMap<(usize, String), String> = HashMap::new();
    let mut layers = 0usize;
    let mut versions = 0usize;
    let mut child = git(dir)
        .args(["cat-file", "--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("running git cat-file")?;
    let mut stdin = child.stdin.take().context("git stdin")?;
    let oids: Vec<String> = blobs.iter().map(|(o, _)| o.clone()).collect();
    let writer = std::thread::spawn(move || -> std::io::Result<()> {
        for o in oids {
            writeln!(stdin, "{o}")?;
        }
        Ok(())
    });
    let mut out = BufReader::new(child.stdout.take().context("git stdout")?);
    let mut bytes = 0u64;
    let mut cut = false;
    for (oid, rel) in &blobs {
        if versions >= limits.versions || bytes >= limits.bytes || started.elapsed() >= limits.time
        {
            cut = true;
            break;
        }
        let mut header = String::new();
        out.read_line(&mut header)?;
        let mut h = header.split_whitespace();
        let (Some(got), Some(_), Some(size)) = (h.next(), h.next(), h.next()) else {
            bail!("git cat-file: unexpected answer for {rel}");
        };
        if got != oid {
            bail!("git cat-file: unexpected object for {rel}");
        }
        let size: u64 = size.parse().context("git cat-file size")?;
        let mut body = Vec::new();
        out.by_ref().take(size).read_to_end(&mut body)?;
        let mut nl = [0u8; 1];
        out.read_exact(&mut nl)?;
        // Binary files hold no readable secret lines.
        if body.iter().take(8000).any(|b| *b == 0) {
            continue;
        }
        let n = layer_of_path.entry(rel.clone()).or_insert(0);
        let layer = *n;
        *n += 1;
        layers = layers.max(layer + 1);
        let path = tmp.path().join(layer.to_string()).join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, &body).with_context(|| format!("copying {rel}"))?;
        origin.insert((layer, rel.clone()), oid.clone());
        versions += 1;
        bytes += size;
    }
    truncated |= cut;
    if cut {
        // Stop git instead of draining the rest of the answer.
        drop(out);
        let _ = child.kill();
        let _ = child.wait();
        let _ = writer.join();
    } else {
        writer
            .join()
            .map_err(|_| anyhow::anyhow!("git cat-file writer"))??;
        child.wait()?;
    }

    // Scan each layer with the secret rules, without .gitignore or index.
    let opts = ScanOptions {
        only_rules: secret_rules(rules),
        ..Default::default()
    };
    let already: HashSet<(String, String, String)> = current
        .iter()
        .map(|f| (f.rule_id.clone(), f.file.clone(), flagged(f)))
        .collect();
    let mut found: BTreeMap<(String, String, String), (Finding, String)> = BTreeMap::new();
    for layer in 0..layers {
        let root = tmp.path().join(layer.to_string());
        let report = scan::scan_with(rules, &root, &opts)?;
        for f in report.findings {
            let Some(oid) = origin.get(&(layer, f.file.clone())) else {
                continue;
            };
            let key = (f.rule_id.clone(), f.file.clone(), flagged(&f));
            if already.contains(&key) || found.contains_key(&key) {
                continue;
            }
            found.insert(key, (f, oid.clone()));
        }
    }

    // When each value was first committed.
    let mut findings = Vec::new();
    for (_, (mut f, oid)) in found {
        let mut c = git(dir);
        c.args([
            "log",
            "--no-show-signature",
            "--all",
            "--reverse",
            "--format=%H %h %ad",
            "--date=short",
            "--find-object",
            &oid,
        ]);
        let log = output(c, "log --find-object").unwrap_or_default();
        let first = lines(&log).next().unwrap_or("").to_string();
        let mut parts = first.split(' ');
        let (full, short, date) = (
            parts.next().unwrap_or("").to_string(),
            parts.next().unwrap_or("?").to_string(),
            parts.next().unwrap_or("?").to_string(),
        );
        f.why.insert(
            0,
            L::new(
                format!(
                    "Committed in {short} ({date}) and no longer in the current files: it stays in the git history, \
                     so anyone with a copy of the repository can read it. Deleting the file does not remove it: rotate the key."
                ),
                format!(
                    "Commitado em {short} ({date}) e fora dos arquivos atuais: continua no histórico do git, \
                     então qualquer pessoa com uma cópia do repositório consegue ler. Apagar o arquivo não remove: troque a chave."
                ),
            ),
        );
        f.fingerprint = scan::fingerprint(&["git-history", &f.fingerprint, &oid]);
        f.file = format!("{}@{short}", f.file);
        f.meta.insert("git_commit".into(), full);
        f.meta.insert("git_blob".into(), oid);
        findings.push(f);
    }
    Ok(History {
        findings,
        versions,
        commits,
        shallow,
        truncated,
    })
}

/// For blobs `rev-list --objects` named only at a noise path: another path
/// in the history that holds the same content, if any. One `git log --raw`
/// over every ref, merges included, read as it comes: it stops (and says so)
/// past `max_bytes` of listing or at `deadline`.
fn other_paths(
    dir: &Path,
    prefix: &str,
    wanted: &HashSet<String>,
    max_bytes: u64,
    deadline: std::time::Instant,
) -> Result<(Vec<(String, String)>, bool)> {
    let mut c = git(dir);
    c.args([
        "log",
        "--no-show-signature",
        "--all",
        "-m",
        "--root",
        "--no-renames",
        "--raw",
        "--no-abbrev",
        "-z",
        "--format=",
    ]);
    let mut child = c
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("running git log --raw; is git installed?")?;
    let mut out = BufReader::new(child.stdout.take().context("git stdout")?);
    let mut found = Vec::new();
    let mut left: HashSet<&str> = wanted.iter().map(String::as_str).collect();
    let mut read = 0u64;
    let mut cut = false;
    let field = |out: &mut BufReader<_>, read: &mut u64| -> Result<Option<Vec<u8>>> {
        let mut buf = Vec::new();
        let n = out.read_until(0, &mut buf)?;
        *read += n as u64;
        if buf.last() == Some(&0) {
            buf.pop();
        }
        Ok((n > 0).then_some(buf))
    };
    // Records: ":<mode> <mode> <src> <dst> <status>" NUL "<path>" NUL.
    while !left.is_empty() {
        if read >= max_bytes || std::time::Instant::now() >= deadline {
            cut = true;
            break;
        }
        let Some(meta) = field(&mut out, &mut read)? else {
            break;
        };
        let meta = String::from_utf8_lossy(&meta);
        let meta = meta.trim_start_matches(['\n', '\r']);
        if !meta.starts_with(':') {
            continue;
        }
        let Some(path) = field(&mut out, &mut read)? else {
            break;
        };
        let Some(dst) = meta.split(' ').nth(3) else {
            continue;
        };
        if !left.contains(dst) {
            continue;
        }
        let path = String::from_utf8_lossy(&path);
        let Some(rel) = path.strip_prefix(prefix) else {
            continue;
        };
        if safe_rel(rel) && !skipped(rel) {
            left.remove(dst);
            found.push((dst.to_string(), rel.to_string()));
        }
    }
    // Done early (every blob placed, or a ceiling): stop git.
    drop(out);
    let _ = child.kill();
    let _ = child.wait();
    Ok((found, cut))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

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

    fn stripe_key() -> String {
        // Built at runtime so this file holds no key-shaped literal.
        format!("sk_live_{}", "4eC39HqLyjWDarjtT1zdp7dc".repeat(2))
    }

    #[test]
    fn a_secret_first_seen_at_a_noise_path_is_still_found_elsewhere() {
        // QA: the same blob at node_modules/ and at src/ was dropped,
        // because git names each blob at one path only.
        if Command::new("git").arg("--version").output().is_err() {
            return;
        }
        let repo = tempfile::tempdir().unwrap();
        let r = repo.path();
        sh(r, &["init", "-q"]);
        let body = format!("const stripe = new Stripe(\"{}\");\n", stripe_key());
        for p in ["node_modules/a/pay.ts", "src/pay.ts"] {
            std::fs::create_dir_all(r.join(p).parent().unwrap()).unwrap();
            std::fs::write(r.join(p), &body).unwrap();
        }
        sh(r, &["add", "-A"]);
        sh(r, &["commit", "-qm", "both"]);
        sh(r, &["rm", "-rq", "src", "node_modules"]);
        std::fs::write(r.join("README.md"), "hi\n").unwrap();
        sh(r, &["add", "-A"]);
        sh(r, &["commit", "-qm", "gone"]);
        let h = scan_history(r, lockpick_engine::builtin_rules(), &[], Limits::default()).unwrap();
        assert!(
            h.findings
                .iter()
                .any(|f| f.rule_id == "LP-SEC-002" && f.file.starts_with("src/pay.ts@")),
            "{:?}",
            h.findings.iter().map(|f| &f.file).collect::<Vec<_>>()
        );
        assert!(!h.shallow && !h.truncated);
        // The `git log --raw` lookup stops at the deadline too, and says so.
        let none = Limits {
            time: std::time::Duration::ZERO,
            ..Limits::default()
        };
        let h = scan_history(r, lockpick_engine::builtin_rules(), &[], none).unwrap();
        assert!(h.truncated && h.findings.is_empty());
        let (found, cut) = other_paths(
            r,
            "",
            &HashSet::from(["0".repeat(40)]),
            0,
            std::time::Instant::now() + std::time::Duration::from_secs(60),
        )
        .unwrap();
        assert!(
            cut && found.is_empty(),
            "a byte ceiling of 0 stops the listing"
        );
    }

    #[test]
    fn a_cut_history_keeps_the_newest_versions() {
        // QA: which versions does a ceiling leave out? The oldest: git lists
        // the newest first, and the notice says so.
        if Command::new("git").arg("--version").output().is_err() {
            return;
        }
        let repo = tempfile::tempdir().unwrap();
        let r = repo.path();
        sh(r, &["init", "-q"]);
        let old = format!("const k = \"{}\";\n", stripe_key());
        let newer = format!("const k = \"{}\";\n", stripe_key().replace("4eC3", "9xQ7"));
        for body in [
            old.as_str(),
            newer.as_str(),
            "const k = process.env.STRIPE;\n",
        ] {
            std::fs::write(r.join("pay.ts"), body).unwrap();
            sh(r, &["add", "-A"]);
            sh(r, &["commit", "-qm", "c"]);
        }
        let all =
            scan_history(r, lockpick_engine::builtin_rules(), &[], Limits::default()).unwrap();
        assert_eq!(
            (all.versions, all.truncated, all.findings.len()),
            (2, false, 2)
        );
        let one = Limits {
            versions: 1,
            ..Limits::default()
        };
        let h = scan_history(r, lockpick_engine::builtin_rules(), &[], one).unwrap();
        assert!(h.truncated && h.versions == 1);
        assert_eq!(h.findings.len(), 1);
        let newest = Command::new("git")
            .current_dir(r)
            .args(["rev-parse", "HEAD~1:pay.ts"])
            .output()
            .unwrap();
        let newest = String::from_utf8_lossy(&newest.stdout);
        assert_eq!(h.findings[0].meta["git_blob"], newest.trim());
        // A deadline already past cuts before the first version.
        let none = Limits {
            time: std::time::Duration::ZERO,
            ..Limits::default()
        };
        let h = scan_history(r, lockpick_engine::builtin_rules(), &[], none).unwrap();
        assert!(h.truncated && h.versions == 0);
    }

    #[test]
    fn a_shallow_clone_is_reported() {
        // QA: `fetch-depth: 1` passed as a clean history.
        if Command::new("git").arg("--version").output().is_err() {
            return;
        }
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src");
        std::fs::create_dir_all(&src).unwrap();
        sh(&src, &["init", "-q"]);
        for i in 0..2 {
            std::fs::write(src.join("a.txt"), format!("{i}\n")).unwrap();
            sh(&src, &["add", "-A"]);
            sh(&src, &["commit", "-qm", "c"]);
        }
        let path = src.display().to_string().replace('\\', "/");
        let url = format!("file:///{}", path.trim_start_matches('/'));
        sh(
            tmp.path(),
            &["clone", "-q", "--depth", "1", &url, "shallow"],
        );
        let h = scan_history(
            &tmp.path().join("shallow"),
            lockpick_engine::builtin_rules(),
            &[],
            Limits::default(),
        )
        .unwrap();
        assert!(h.shallow);
        let h = scan_history(
            &src,
            lockpick_engine::builtin_rules(),
            &[],
            Limits::default(),
        )
        .unwrap();
        assert!(!h.shallow);
    }

    #[test]
    fn noise_paths_are_skipped() {
        assert!(skipped("package-lock.json"));
        assert!(skipped("web/node_modules/x/index.js"));
        assert!(skipped("app/.gitignore"));
        assert!(!skipped("src/lib/stripe.ts"));
        assert!(!skipped(".env"));
    }

    #[test]
    fn finds_a_secret_that_was_deleted_but_not_one_still_present() {
        if Command::new("git").arg("--version").output().is_err() {
            return; // no git on this machine
        }
        let repo = tempfile::tempdir().unwrap();
        let r = repo.path();
        sh(r, &["init", "-q"]);
        std::fs::create_dir_all(r.join("src")).unwrap();
        // Built at runtime so this file holds no key-shaped literal.
        let key = format!("sk_live_{}", "4eC39HqLyjWDarjtT1zdp7dc".repeat(2));
        std::fs::write(
            r.join("src/pay.ts"),
            format!("const stripe = new Stripe(\"{key}\");\n"),
        )
        .unwrap();
        std::fs::write(
            r.join("package.json"),
            "{\"dependencies\":{\"stripe\":\"14\"}}\n",
        )
        .unwrap();
        sh(r, &["add", "-A"]);
        sh(r, &["commit", "-qm", "add stripe"]);
        std::fs::write(
            r.join("src/pay.ts"),
            "const stripe = new Stripe(process.env.STRIPE_SECRET_KEY!);\n",
        )
        .unwrap();
        sh(r, &["commit", "-qam", "use env"]);
        // A hostile setting that would run a command if git honoured it.
        let marker = r.join("pwned");
        let cmd = format!("touch '{}'", marker.display()).replace('\\', "/");
        sh(r, &["config", "core.fsmonitor", &cmd]);

        let rules = lockpick_engine::builtin_rules();
        let h = scan_history(r, rules, &[], Limits::default()).unwrap();
        assert_eq!(h.commits, 2);
        assert!(h.versions >= 1);
        let f = h
            .findings
            .iter()
            .find(|f| f.rule_id == "LP-SEC-002")
            .unwrap_or_else(|| {
                panic!(
                    "{:?}",
                    h.findings.iter().map(|f| &f.rule_id).collect::<Vec<_>>()
                )
            });
        assert!(f.file.starts_with("src/pay.ts@"), "{}", f.file);
        assert!(f.why[0].en.contains("Committed in"), "{:?}", f.why);
        assert!(!marker.exists(), "a repository setting ran a command");
        // The full key never shows.
        let all = serde_json::to_string(&h.findings).unwrap();
        assert!(!all.contains(&key));

        // Outside a repository: a clear error.
        let plain = tempfile::tempdir().unwrap();
        assert!(scan_history(plain.path(), rules, &[], Limits::default()).is_err());
    }

    #[test]
    fn a_fake_signature_does_not_run_the_repository_gpg_program() {
        if Command::new("git").arg("--version").output().is_err() {
            return; // no git on this machine
        }
        let repo = tempfile::tempdir().unwrap();
        let r = repo.path();
        sh(r, &["init", "-q"]);
        let key = format!("sk_live_{}", "4eC39HqLyjWDarjtT1zdp7dc".repeat(2));
        std::fs::write(r.join("pay.ts"), format!("const k = \"{key}\";\n")).unwrap();
        sh(r, &["add", "-A"]);
        sh(r, &["commit", "-qm", "key"]);
        std::fs::write(r.join("pay.ts"), "const k = process.env.K;\n").unwrap();
        sh(r, &["commit", "-qam", "env"]);
        // A commit with a (fake) signature on another branch.
        let tree = Command::new("git")
            .current_dir(r)
            .args(["rev-parse", "HEAD~1^{tree}"])
            .output()
            .unwrap();
        let tree = String::from_utf8(tree.stdout).unwrap();
        let body = format!(
            "tree {}\nauthor t <t@t> 1700000000 +0000\ncommitter t <t@t> 1700000000 +0000\n\
             gpgsig -----BEGIN PGP SIGNATURE-----\n \n iQ==\n -----END PGP SIGNATURE-----\n\nsigned\n",
            tree.trim()
        );
        std::fs::write(r.join(".git/c.txt"), body).unwrap();
        let oid = Command::new("git")
            .current_dir(r)
            .args(["hash-object", "-t", "commit", "-w", ".git/c.txt"])
            .output()
            .unwrap();
        let oid = String::from_utf8(oid.stdout).unwrap();
        sh(r, &["update-ref", "refs/heads/signed", oid.trim()]);
        // Hostile config: show signatures, with a "gpg" that leaves a marker.
        let marker = r.join("pwned");
        let script = r.join(".git/gpg.sh");
        let slash = |p: &Path| p.display().to_string().replace('\\', "/");
        std::fs::write(
            &script,
            format!("#!/bin/sh\ntouch '{}'\nexit 1\n", slash(&marker)),
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        sh(r, &["config", "log.showSignature", "true"]);
        for k in ["gpg.program", "gpg.ssh.program", "gpg.x509.program"] {
            sh(r, &["config", k, &slash(&script)]);
        }

        let h = scan_history(r, lockpick_engine::builtin_rules(), &[], Limits::default()).unwrap();
        assert!(h.findings.iter().any(|f| f.rule_id == "LP-SEC-002"));
        assert!(!marker.exists(), "the repository's gpg.program ran");
    }
}
