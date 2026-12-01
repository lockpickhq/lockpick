// SPDX-License-Identifier: AGPL-3.0-only
//! Writing a fix as one transaction (S11, ADR 0001 section 2).
//!
//! A crash, a full disk or a killed process in the middle of a fix must not
//! leave the project half patched. [`FixPlan::apply_tx`]:
//!
//! 1. recovers any transaction a previous run left behind, then checks the
//!    plan ([`FixPlan::check`]) and the token the user approved;
//! 2. writes a journal, `.lockpick/tx/<id>.json`, with the content of every
//!    file before the fix and a hash of the content after, synced to disk;
//! 3. stages every new file as a temporary file next to its target
//!    (`create_new`, synced). A failure here deletes the temporaries and the
//!    journal: the project never changed;
//! 4. renames each temporary over its target. A failure here puts back the
//!    files already renamed, from the journal;
//! 5. deletes the journal: that is the commit point.
//!
//! [`recover`] finishes what a crash interrupted: every file still holding
//! the new content gets its old content back; a file the user edited since
//! is left alone and reported.

use super::{save_backup, FixPlan, BACKUP_DIR};
use crate::safe_fs;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Where journals of transactions in progress live, relative to the root.
pub const TX_DIR: &str = ".lockpick/tx";

/// A step of writing a fix, reported as it happens.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "stage", rename_all = "kebab-case")]
pub enum FixProgress {
    /// Recovering earlier transactions and checking the plan.
    Checking,
    /// Writing the journal (and the backup, when asked).
    Journal,
    /// Temporary files written so far.
    Staging { done: usize, total: usize },
    /// Files replaced so far.
    Committing { done: usize, total: usize },
    /// Every file changed.
    Committed,
    /// Something failed and the project is as it was.
    RolledBack { reason: String },
}

#[derive(Clone, Debug, Default)]
pub struct ApplyOptions {
    /// The [`FixPlan::token`] the user approved. When set and different,
    /// nothing is written.
    pub expected_token: Option<String>,
    /// Also save a backup that [`super::undo`] can put back.
    pub backup: bool,
    /// Test hook: simulate a crash or an I/O error at a given step.
    #[doc(hidden)]
    pub fault: Option<Fault>,
}

/// Failures the tests inject (see [`ApplyOptions::fault`]).
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// The process exits, like a kill, after this many renames.
    ExitAfterRenames(usize),
    /// Renaming fails after this many renames.
    FailAfterRenames(usize),
    /// Staging fails after this many temporary files.
    FailAfterStaged(usize),
}

/// A transaction that went through.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Applied {
    /// Empty when the plan had nothing to write.
    pub tx_id: String,
    pub backup_id: Option<String>,
    /// Files written, sorted.
    pub files: Vec<String>,
}

/// What [`recover`] did with one interrupted transaction.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Recovered {
    pub tx_id: String,
    /// Files put back as they were before the fix.
    pub restored: Vec<String>,
    /// Files edited since the crash: neither the old nor the new content,
    /// so they were left alone.
    pub conflicts: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Journal {
    format: u32,
    id: String,
    state: String,
    #[serde(default)]
    backup_id: Option<String>,
    files: Vec<JournalFile>,
}

#[derive(Debug, Serialize, Deserialize)]
struct JournalFile {
    file: String,
    /// `None`: the fix creates the file.
    before: Option<String>,
    after_sha256: String,
    /// The temporary file staged for it, relative to the root.
    tmp: String,
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn journal_rel(id: &str) -> String {
    format!("{TX_DIR}/{id}.json")
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
}

fn new_id() -> String {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    format!(
        "{}-{}-{}",
        super::utc_stamp(),
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    )
}

/// Makes a rename or a new file in `dir` durable. Windows (NTFS) journals
/// directory entries itself and cannot open a folder as a file.
fn sync_dir(dir: &Path) -> Result<()> {
    #[cfg(unix)]
    fs::File::open(dir)
        .and_then(|d| d.sync_all())
        .with_context(|| format!("syncing {}", dir.display()))?;
    #[cfg(not(unix))]
    let _ = dir;
    Ok(())
}

/// Creates `path` (which must not exist), writes it and syncs it.
fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .with_context(|| format!("creating {}", path.display()))?;
    f.write_all(bytes)
        .and_then(|_| f.sync_all())
        .with_context(|| format!("writing {}", path.display()))
}

fn ensure_gitignore(root: &Path) -> Result<()> {
    // Journals hold the original files, secrets included: keep them out of git.
    if safe_fs::read(root, ".lockpick/.gitignore")?.is_none() {
        safe_fs::write(root, ".lockpick/.gitignore", "*\n")?;
    }
    Ok(())
}

fn remove_quietly(root: &Path, rel: &str) {
    let _ = safe_fs::remove(root, rel);
}

impl FixPlan {
    /// Writes the plan in one transaction (see the [module docs](self)).
    /// Either every file changes, or none does, even if the process is
    /// killed halfway ([`recover`] finishes the job on the next run).
    pub fn apply_tx(
        &self,
        root: &Path,
        opts: &ApplyOptions,
        progress: &(dyn Fn(FixProgress) + Sync),
    ) -> Result<Applied> {
        progress(FixProgress::Checking);
        for r in recover(root)? {
            if !r.conflicts.is_empty() {
                bail!(
                    "an interrupted fix could not be fully undone because these files were edited since: {}. Check them, then run the fix again",
                    r.conflicts.join(", ")
                );
            }
        }
        if let Some(t) = &opts.expected_token {
            if *t != self.token() {
                bail!("the fix changed since it was reviewed; review it again");
            }
        }
        self.check(root)?;
        if self.patches.is_empty() {
            return Ok(Applied {
                tx_id: String::new(),
                backup_id: None,
                files: Vec::new(),
            });
        }

        progress(FixProgress::Journal);
        let id = new_id();
        let mut targets: Vec<PathBuf> = Vec::new();
        let mut files = Vec::new();
        for (i, p) in self.patches.iter().enumerate() {
            let target = safe_fs::target_for_write(root, &p.file)?;
            let name = target
                .file_name()
                .context("a file path has a name")?
                .to_string_lossy()
                .into_owned();
            let tmp_name = format!(".{name}.lockpick-tx-{id}-{i}.tmp");
            let tmp = match p.file.rsplit_once('/') {
                Some((dir, _)) => format!("{dir}/{tmp_name}"),
                None => tmp_name,
            };
            targets.push(target);
            files.push(JournalFile {
                file: p.file.clone(),
                before: p.before.clone(),
                after_sha256: sha256(p.after.as_bytes()),
                tmp,
            });
        }
        ensure_gitignore(root)?;
        let backup_id = if opts.backup {
            Some(save_backup(root, self)?)
        } else {
            None
        };
        let journal = Journal {
            format: 1,
            id: id.clone(),
            state: "pending".into(),
            backup_id: backup_id.clone(),
            files,
        };
        let jrel = journal_rel(&id);
        let jpath = safe_fs::target_for_write(root, &jrel)?;
        let forget = |reason: &anyhow::Error| {
            remove_quietly(root, &jrel);
            if let Some(b) = &backup_id {
                remove_quietly(root, &format!("{BACKUP_DIR}/{b}.json"));
            }
            progress(FixProgress::RolledBack {
                reason: format!("{reason:#}"),
            });
        };
        if let Err(e) = write_new(&jpath, serde_json::to_string(&journal)?.as_bytes())
            .and_then(|_| sync_dir(jpath.parent().expect("inside the root")))
        {
            forget(&e);
            return Err(e.context("writing the fix journal"));
        }

        // Stage: nothing in the project changes yet.
        let total = self.patches.len();
        let mut staged: Vec<PathBuf> = Vec::new();
        let stage = (|| -> Result<()> {
            for (i, (p, target)) in self.patches.iter().zip(&targets).enumerate() {
                if opts.fault == Some(Fault::FailAfterStaged(i)) {
                    bail!("injected staging failure");
                }
                let tmp = target
                    .parent()
                    .expect("inside the root")
                    .join(Path::new(&journal.files[i].tmp).file_name().expect("named"));
                write_new(&tmp, p.after.as_bytes())?;
                staged.push(tmp.clone());
                if let Ok(m) = fs::symlink_metadata(target) {
                    if m.is_file() {
                        fs::set_permissions(&tmp, m.permissions())
                            .with_context(|| format!("copying permissions of {}", p.file))?;
                    }
                }
                progress(FixProgress::Staging { done: i + 1, total });
            }
            Ok(())
        })();
        if let Err(e) = stage {
            for t in &staged {
                let _ = fs::remove_file(t);
            }
            forget(&e);
            return Err(e.context("preparing the fix; nothing was changed"));
        }

        // Commit: rename each staged file over its target.
        let mut renamed = 0;
        let commit = (|| -> Result<()> {
            for (i, (tmp, target)) in staged.iter().zip(&targets).enumerate() {
                match opts.fault {
                    Some(Fault::ExitAfterRenames(n)) if n == i => std::process::exit(86),
                    Some(Fault::FailAfterRenames(n)) if n == i => {
                        bail!("injected rename failure")
                    }
                    _ => {}
                }
                fs::rename(tmp, target)
                    .with_context(|| format!("writing {}", self.patches[i].file))?;
                renamed = i + 1;
                progress(FixProgress::Committing { done: i + 1, total });
            }
            let mut dirs: Vec<&Path> = targets.iter().filter_map(|t| t.parent()).collect();
            dirs.sort();
            dirs.dedup();
            for d in dirs {
                sync_dir(d)?;
            }
            Ok(())
        })();
        if let Err(e) = commit {
            for t in &staged[renamed..] {
                let _ = fs::remove_file(t);
            }
            let mut undo_failed = Vec::new();
            for p in &self.patches[..renamed] {
                let back = match &p.before {
                    Some(text) => safe_fs::write(root, &p.file, text),
                    None => safe_fs::remove(root, &p.file),
                };
                if back.is_err() {
                    undo_failed.push(p.file.clone());
                }
            }
            if undo_failed.is_empty() {
                forget(&e);
                return Err(e.context("writing the fix; every file was put back"));
            }
            // Keep the journal: the next run (or `recover`) finishes the undo.
            return Err(e.context(format!(
                "writing the fix failed and these files could not be put back yet: {}. Run the fix again to recover them",
                undo_failed.join(", ")
            )));
        }

        fs::remove_file(&jpath).context("finishing the fix journal")?;
        sync_dir(jpath.parent().expect("inside the root"))?;
        progress(FixProgress::Committed);
        Ok(Applied {
            tx_id: id,
            backup_id,
            files: self.patches.iter().map(|p| p.file.clone()).collect(),
        })
    }
}

/// Ids of transactions a crash left unfinished, oldest first. The desktop
/// app calls this when it opens a project and offers [`recover`].
pub fn pending(root: &Path) -> Result<Vec<String>> {
    let dir = safe_fs::target(root, &journal_rel("x"))?
        .parent()
        .expect("inside the root")
        .to_path_buf();
    let mut ids: Vec<String> = match fs::read_dir(&dir) {
        Ok(rd) => rd
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                let id = name.strip_suffix(".json")?;
                valid_id(id).then(|| id.to_string())
            })
            .collect(),
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e).with_context(|| format!("reading {TX_DIR}")),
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

/// Undoes every unfinished transaction: files holding the new content get
/// the old one back, files the user edited since are reported and left
/// alone, temporary files are deleted. [`FixPlan::apply_tx`] calls it first.
pub fn recover(root: &Path) -> Result<Vec<Recovered>> {
    let mut out = Vec::new();
    for id in pending(root)? {
        let jrel = journal_rel(&id);
        let Some(text) = safe_fs::read(root, &jrel)? else {
            continue;
        };
        let journal: Journal = match serde_json::from_str(&text) {
            Ok(j) => j,
            // Cut short while being written: no file was touched yet.
            Err(_) => {
                safe_fs::remove(root, &jrel)?;
                continue;
            }
        };
        let mut restored = Vec::new();
        let mut conflicts = Vec::new();
        for f in &journal.files {
            remove_quietly(root, &f.tmp);
            let now = safe_fs::read_bytes(root, &f.file)?;
            if now.as_deref() == f.before.as_deref().map(str::as_bytes) {
                continue;
            }
            if now.as_deref().map(sha256).as_deref() == Some(f.after_sha256.as_str()) {
                match &f.before {
                    Some(text) => safe_fs::write(root, &f.file, text)?,
                    None => safe_fs::remove(root, &f.file)?,
                }
                restored.push(f.file.clone());
            } else {
                conflicts.push(f.file.clone());
            }
        }
        if let Some(b) = &journal.backup_id {
            remove_quietly(root, &format!("{BACKUP_DIR}/{b}.json"));
        }
        safe_fs::remove(root, &jrel)?;
        out.push(Recovered {
            tx_id: id,
            restored,
            conflicts,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::super::Patch;
    use super::*;
    use std::sync::Mutex;

    fn project() -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("a.txt"), "one\n").unwrap();
        fs::create_dir(tmp.path().join("b")).unwrap();
        fs::write(tmp.path().join("b/c.txt"), "two\r\nlines\r\n").unwrap();
        tmp
    }

    fn patch(file: &str, before: Option<&str>, after: &str) -> Patch {
        Patch {
            file: file.into(),
            before: before.map(str::to_string),
            after: after.into(),
            rules: ["LP-TEST-001".to_string()].into(),
        }
    }

    fn plan() -> FixPlan {
        FixPlan {
            patches: vec![
                patch("a.txt", Some("one\n"), "ONE\n"),
                patch("b/c.txt", Some("two\r\nlines\r\n"), "TWO\r\nlines\r\n"),
                patch("new/d.txt", None, "new\n"),
            ],
            ..Default::default()
        }
    }

    fn read(root: &Path, rel: &str) -> Option<String> {
        fs::read_to_string(root.join(rel)).ok()
    }

    fn assert_untouched(root: &Path) {
        assert_eq!(read(root, "a.txt").as_deref(), Some("one\n"));
        assert_eq!(read(root, "b/c.txt").as_deref(), Some("two\r\nlines\r\n"));
        assert_eq!(read(root, "new/d.txt"), None);
        assert_no_leftovers(root);
    }

    /// No temporary file and no journal anywhere in the project.
    fn assert_no_leftovers(root: &Path) {
        let mut stack = vec![root.to_path_buf()];
        while let Some(d) = stack.pop() {
            for e in fs::read_dir(&d).unwrap().flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                assert!(!name.contains(".lockpick-tx-"), "left behind: {name}");
                if e.file_type().unwrap().is_dir() {
                    stack.push(e.path());
                }
            }
        }
        assert!(pending(root).unwrap().is_empty());
    }

    #[test]
    fn applies_every_file_and_reports_progress() {
        let tmp = project();
        let root = tmp.path();
        let events = Mutex::new(Vec::new());
        let p = plan();
        let opts = ApplyOptions {
            expected_token: Some(p.token()),
            backup: true,
            ..Default::default()
        };
        let done = p
            .apply_tx(root, &opts, &|e| events.lock().unwrap().push(e))
            .unwrap();
        assert_eq!(done.files, ["a.txt", "b/c.txt", "new/d.txt"]);
        assert!(done.backup_id.is_some());
        assert_eq!(read(root, "a.txt").as_deref(), Some("ONE\n"));
        assert_eq!(read(root, "b/c.txt").as_deref(), Some("TWO\r\nlines\r\n"));
        assert_eq!(read(root, "new/d.txt").as_deref(), Some("new\n"));
        assert_eq!(read(root, ".lockpick/.gitignore").as_deref(), Some("*\n"));
        assert_no_leftovers(root);
        let events = events.into_inner().unwrap();
        assert_eq!(events.first(), Some(&FixProgress::Checking));
        assert_eq!(events.last(), Some(&FixProgress::Committed));
        assert!(events.contains(&FixProgress::Committing { done: 3, total: 3 }));
        let json = serde_json::to_value(FixProgress::Staging { done: 1, total: 3 }).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"stage": "staging", "done": 1, "total": 3})
        );
        // The backup undoes it.
        let (_, back) = super::super::undo(root).unwrap().unwrap();
        assert_eq!(back.len(), 3);
        assert_untouched(root);
    }

    #[test]
    fn refuses_a_plan_other_than_the_one_reviewed() {
        let tmp = project();
        let opts = ApplyOptions {
            expected_token: Some(plan().token()),
            ..Default::default()
        };
        let mut other = plan();
        other.patches[0].after = "EVIL\n".into();
        assert_ne!(other.token(), plan().token());
        let err = other.apply_tx(tmp.path(), &opts, &|_| {}).unwrap_err();
        assert!(err.to_string().contains("review it again"), "{err}");
        assert_untouched(tmp.path());
    }

    #[test]
    fn a_failure_while_staging_changes_nothing() {
        for n in 0..3 {
            let tmp = project();
            let opts = ApplyOptions {
                backup: true,
                fault: Some(Fault::FailAfterStaged(n)),
                ..Default::default()
            };
            let last = Mutex::new(None);
            let err = plan()
                .apply_tx(tmp.path(), &opts, &|e| *last.lock().unwrap() = Some(e))
                .unwrap_err();
            assert!(
                format!("{err:#}").contains("nothing was changed"),
                "{err:#}"
            );
            assert!(matches!(
                last.into_inner().unwrap(),
                Some(FixProgress::RolledBack { .. })
            ));
            assert_untouched(tmp.path());
            // The backup of a fix that never happened is gone too.
            assert_eq!(super::super::undo(tmp.path()).unwrap(), None);
        }
    }

    #[test]
    fn a_failure_while_renaming_puts_everything_back() {
        for n in 0..3 {
            let tmp = project();
            let opts = ApplyOptions {
                fault: Some(Fault::FailAfterRenames(n)),
                ..Default::default()
            };
            let err = plan().apply_tx(tmp.path(), &opts, &|_| {}).unwrap_err();
            assert!(format!("{err:#}").contains("put back"), "{err:#}");
            assert_untouched(tmp.path());
        }
    }

    const CHILD: &str = "LOCKPICK_TX_KILL_CHILD";

    /// Runs `killed_mid_commit_is_recovered` in a child process that exits
    /// in the middle of the renames, as if it were killed.
    fn kill_mid_commit(root: &Path, after: usize) {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "fix::tx::tests::killed_mid_commit_is_recovered",
                "--test-threads=1",
            ])
            .env(CHILD, format!("{after}:{}", root.display()))
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(86), "the child must die mid-commit");
    }

    #[test]
    fn killed_mid_commit_is_recovered() {
        if let Ok(arg) = std::env::var(CHILD) {
            let (after, root) = arg.split_once(':').unwrap();
            let opts = ApplyOptions {
                backup: true,
                fault: Some(Fault::ExitAfterRenames(after.parse().unwrap())),
                ..Default::default()
            };
            let _ = plan().apply_tx(Path::new(root), &opts, &|_| {});
            unreachable!("the fault exits the process");
        }
        for after in 1..3 {
            let tmp = project();
            let root = tmp.path();
            kill_mid_commit(root, after);
            // Half applied, journal left behind.
            assert_eq!(read(root, "a.txt").as_deref(), Some("ONE\n"));
            assert_eq!(pending(root).unwrap().len(), 1);
            let r = recover(root).unwrap();
            assert_eq!(r.len(), 1);
            assert_eq!(r[0].restored.len(), after);
            assert!(r[0].conflicts.is_empty());
            assert_untouched(root);
            assert_eq!(super::super::undo(root).unwrap(), None);
        }
    }

    #[test]
    fn recovery_leaves_files_edited_after_the_crash_alone() {
        let tmp = project();
        let root = tmp.path();
        kill_mid_commit(root, 2);
        fs::write(root.join("a.txt"), "my own edit\n").unwrap();
        let r = recover(root).unwrap();
        assert_eq!(r[0].restored, ["b/c.txt"]);
        assert_eq!(r[0].conflicts, ["a.txt"]);
        assert_eq!(read(root, "a.txt").as_deref(), Some("my own edit\n"));
        assert_eq!(read(root, "b/c.txt").as_deref(), Some("two\r\nlines\r\n"));
        assert_no_leftovers(root);
    }

    #[test]
    fn the_next_fix_recovers_first() {
        let tmp = project();
        let root = tmp.path();
        kill_mid_commit(root, 1);
        let p = FixPlan {
            patches: vec![patch("a.txt", Some("one\n"), "uno\n")],
            ..Default::default()
        };
        p.apply(root).unwrap();
        assert_eq!(read(root, "a.txt").as_deref(), Some("uno\n"));
        assert_eq!(read(root, "b/c.txt").as_deref(), Some("two\r\nlines\r\n"));
        assert_no_leftovers(root);
    }

    #[test]
    fn refuses_files_that_are_not_utf8() {
        let tmp = project();
        let root = tmp.path();
        fs::write(root.join("bin.txt"), b"caf\xe9\n").unwrap();
        let p = FixPlan {
            patches: vec![patch("bin.txt", Some("caf\u{fffd}\n"), "cafe\n")],
            ..Default::default()
        };
        let err = p.apply(root).unwrap_err();
        assert!(err.to_string().contains("not UTF-8"), "{err}");
        assert_eq!(fs::read(root.join("bin.txt")).unwrap(), b"caf\xe9\n");
    }

    #[cfg(unix)]
    #[test]
    fn keeps_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = project();
        let root = tmp.path();
        fs::set_permissions(root.join("a.txt"), fs::Permissions::from_mode(0o755)).unwrap();
        plan().apply(root).unwrap();
        let mode = fs::metadata(root.join("a.txt"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o755);
    }

    #[test]
    fn a_conflict_blocks_the_plan() {
        let tmp = project();
        let mut p = plan();
        p.conflicts.push(super::super::Conflict {
            file: "a.txt".into(),
            rules: vec!["LP-A-001".into(), "LP-B-001".into()],
        });
        assert!(p.apply(tmp.path()).is_err());
        assert_untouched(tmp.path());
    }
}
