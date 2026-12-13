// SPDX-License-Identifier: AGPL-3.0-only
//! Writing a fix as one transaction (S11, ADR 0001 section 2).
//!
//! A crash, a full disk or a killed process in the middle of a fix must not
//! leave the project half patched. [`FixPlan::apply_tx`]:
//!
//! 1. refuses while a transaction a previous run left behind is not
//!    recovered (the user confirms that, see [`pending`]), then checks the
//!    plan ([`FixPlan::check`]) and the token the user approved;
//! 2. writes a journal with the content of every file before the fix and a
//!    hash of the content after, sealed and synced to disk, in the user's
//!    data folder, never in the project ([`super::journal`], S1);
//! 3. stages every new file as a temporary file next to its target
//!    (`create_new`, synced). A failure here deletes the temporaries and the
//!    journal: the project never changed;
//! 4. renames each temporary over its target. A failure here puts back the
//!    files already renamed, from the plan;
//! 5. deletes the journal: that is the commit point.
//!
//! [`pending`] says what recovering an interrupted transaction would do;
//! [`recover`] does exactly that once the user confirmed it: every file
//! still holding the new content gets its old content back; a file the user
//! edited since is left alone and reported.

use super::journal::{self, tmp_name, Journal, JournalFile, Journals};
use super::{save_backup, FixPlan, BACKUP_DIR};
use crate::safe_fs;
use anyhow::{bail, Context, Result};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// The error [`FixPlan::apply_tx`] returns while an interrupted fix waits
/// for the user to confirm its recovery.
pub const PENDING_MESSAGE: &str =
    "a fix was interrupted in this project; review what recovering it puts back and confirm it before fixing again";

/// A step of writing a fix, reported as it happens.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "stage", rename_all = "kebab-case")]
pub enum FixProgress {
    /// Looking for interrupted transactions and checking the plan.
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
    /// Where the journal goes. `None`: [`Journals::user`].
    pub journals: Option<Journals>,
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

/// What recovering one interrupted transaction would do, for the user to
/// confirm ([`recover`] takes back exactly this).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Pending {
    pub tx_id: String,
    /// Files put back as they were before the fix.
    pub restore: Vec<String>,
    /// Files the fix created, deleted again.
    pub remove: Vec<String>,
    /// Files edited since the crash: neither the old nor the new content,
    /// so they are left alone.
    pub conflicts: Vec<String>,
    /// The journal does not open (changed, or sealed by a key this
    /// machine no longer has): nothing in it is used. Recovering sets it
    /// aside; the files it touched need a look by hand.
    pub damaged: bool,
}

/// What [`recover`] did with one interrupted transaction.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Recovered {
    pub tx_id: String,
    /// Files put back as they were before the fix (deleted, when the fix
    /// created them).
    pub restored: Vec<String>,
    /// Files edited since the crash: neither the old nor the new content,
    /// so they were left alone.
    pub conflicts: Vec<String>,
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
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

fn ensure_gitignore(root: &Path) -> Result<()> {
    // Backups hold the original files, secrets included: keep them out of git.
    if safe_fs::read(root, ".lockpick/.gitignore")?.is_none() {
        safe_fs::write(root, ".lockpick/.gitignore", "*\n")?;
    }
    Ok(())
}

fn remove_quietly(root: &Path, rel: &str) {
    let _ = safe_fs::remove(root, rel);
}

fn journals_of(opts: &ApplyOptions) -> Result<Journals> {
    match &opts.journals {
        Some(j) => Ok(j.clone()),
        None => Journals::user(),
    }
}

impl FixPlan {
    /// Writes the plan in one transaction (see the [module docs](self)).
    /// Either every file changes, or none does, even if the process is
    /// killed halfway ([`recover`] finishes the job once the user confirms).
    pub fn apply_tx(
        &self,
        root: &Path,
        opts: &ApplyOptions,
        progress: &(dyn Fn(FixProgress) + Sync),
    ) -> Result<Applied> {
        progress(FixProgress::Checking);
        let journals = journals_of(opts)?;
        if !pending(root, &journals)?.is_empty() {
            bail!("{PENDING_MESSAGE}");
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
            targets.push(safe_fs::target_for_write(root, &p.file)?);
            files.push(JournalFile {
                file: p.file.clone(),
                before: p.before.clone(),
                after_sha256: sha256(p.after.as_bytes()),
                tmp: tmp_name(&p.file, &id, i),
            });
        }
        let backup_id = if opts.backup {
            ensure_gitignore(root)?;
            Some(save_backup(root, self)?)
        } else {
            None
        };
        let tmps: Vec<String> = files.iter().map(|f| f.tmp.clone()).collect();
        let forget = |reason: &anyhow::Error| {
            let _ = journals.remove(root, &id);
            if let Some(b) = &backup_id {
                remove_quietly(root, &format!("{BACKUP_DIR}/{b}.json"));
            }
            progress(FixProgress::RolledBack {
                reason: format!("{reason:#}"),
            });
        };
        let journal = Journal {
            format: 0,
            id: id.clone(),
            root: String::new(),
            backup_id: backup_id.clone(),
            files,
        };
        if let Err(e) = journals.write(root, journal) {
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
                    .join(Path::new(&tmps[i]).file_name().expect("named"));
                journal::write_new(&tmp, p.after.as_bytes())?;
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
                journal::sync_dir(d)?;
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
            // Keep the journal: recovering it (once confirmed) finishes the undo.
            return Err(e.context(format!(
                "writing the fix failed and these files could not be put back yet: {}. Recover the interrupted fix to put them back",
                undo_failed.join(", ")
            )));
        }

        journals
            .remove(root, &id)
            .context("finishing the fix journal")?;
        progress(FixProgress::Committed);
        Ok(Applied {
            tx_id: id,
            backup_id,
            files: self.patches.iter().map(|p| p.file.clone()).collect(),
        })
    }
}

/// What recovering `j` would do to each file, as of now.
fn preview(root: &Path, j: &Journal) -> Result<Pending> {
    let mut p = Pending {
        tx_id: j.id.clone(),
        restore: Vec::new(),
        remove: Vec::new(),
        conflicts: Vec::new(),
        damaged: false,
    };
    for f in &j.files {
        let now = safe_fs::read_bytes(root, &f.file)?;
        if now.as_deref() == f.before.as_deref().map(str::as_bytes) {
            continue;
        }
        if now.as_deref().map(sha256).as_deref() == Some(f.after_sha256.as_str()) {
            match f.before {
                Some(_) => p.restore.push(f.file.clone()),
                None => p.remove.push(f.file.clone()),
            }
        } else {
            p.conflicts.push(f.file.clone());
        }
    }
    Ok(p)
}

/// Transactions a crash left unfinished in this project, oldest first, with
/// what recovering each one would do. Nothing is changed: the caller shows
/// the list and calls [`recover`] with it once the user confirms. The
/// desktop app calls this when it opens a project.
pub fn pending(root: &Path, journals: &Journals) -> Result<Vec<Pending>> {
    let mut out = Vec::new();
    for id in journals.ids(root)? {
        match journals.read(root, &id) {
            Ok(Some(j)) => out.push(preview(root, &j)?),
            // Gone, or empty: nothing was staged under it.
            Ok(None) => {}
            // Maybe genuine, its key away for now: nothing is decided.
            Err(e) if e.downcast_ref::<journal::KeyUnavailable>().is_some() => return Err(e),
            Err(_) => out.push(Pending {
                tx_id: id,
                restore: Vec::new(),
                remove: Vec::new(),
                conflicts: Vec::new(),
                damaged: true,
            }),
        }
    }
    Ok(out)
}

/// Recovers the interrupted transactions the user confirmed: `confirmed` is
/// what [`pending`] showed them. If anything changed since (another file
/// edited, another journal), nothing is done and the caller shows the new
/// list. Files holding the new content get the old one back, files the user
/// edited since are reported and left alone, temporary files (only those
/// with the transaction's own names) are deleted. A damaged journal is set
/// aside without touching any file.
pub fn recover(root: &Path, journals: &Journals, confirmed: &[Pending]) -> Result<Vec<Recovered>> {
    let now = pending(root, journals)?;
    if now != confirmed {
        bail!("the interrupted fix changed since it was shown; look at it again before recovering");
    }
    let mut out = Vec::new();
    for p in now {
        if p.damaged {
            journals.reject(root, &p.tx_id)?;
            out.push(Recovered {
                tx_id: p.tx_id,
                restored: Vec::new(),
                conflicts: Vec::new(),
            });
            continue;
        }
        let Some(j) = journals.read(root, &p.tx_id)? else {
            continue;
        };
        let mut restored = Vec::new();
        let mut conflicts = Vec::new();
        for f in &j.files {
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
        if let Some(b) = &j.backup_id {
            remove_quietly(root, &format!("{BACKUP_DIR}/{b}.json"));
        }
        journals.remove(root, &p.tx_id)?;
        out.push(Recovered {
            tx_id: p.tx_id,
            restored,
            conflicts,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::super::journal::{KeyFile, Sealer};
    use super::super::Patch;
    use super::*;
    use std::sync::{Arc, Mutex};

    /// A project, and journals of its own, outside it.
    struct Fixture {
        project: tempfile::TempDir,
        data: tempfile::TempDir,
    }

    impl Fixture {
        fn root(&self) -> &Path {
            self.project.path()
        }

        fn journals(&self) -> Journals {
            Journals::with_key_file(self.data.path().join("tx"))
        }

        fn opts(&self) -> ApplyOptions {
            ApplyOptions {
                journals: Some(self.journals()),
                ..Default::default()
            }
        }

        fn pending(&self) -> Vec<Pending> {
            pending(self.root(), &self.journals()).unwrap()
        }

        fn recover(&self) -> Vec<Recovered> {
            let p = self.pending();
            recover(self.root(), &self.journals(), &p).unwrap()
        }

        fn apply(&self, p: &FixPlan) -> Result<Applied> {
            p.apply_tx(self.root(), &self.opts(), &|_| {})
        }
    }

    fn project() -> Fixture {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("a.txt"), "one\n").unwrap();
        fs::create_dir(tmp.path().join("b")).unwrap();
        fs::write(tmp.path().join("b/c.txt"), "two\r\nlines\r\n").unwrap();
        Fixture {
            project: tmp,
            data: tempfile::tempdir().unwrap(),
        }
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

    fn assert_untouched(fx: &Fixture) {
        let root = fx.root();
        assert_eq!(read(root, "a.txt").as_deref(), Some("one\n"));
        assert_eq!(read(root, "b/c.txt").as_deref(), Some("two\r\nlines\r\n"));
        assert_eq!(read(root, "new/d.txt"), None);
        assert_no_leftovers(fx);
    }

    /// No temporary file and no journal anywhere in the project, and no
    /// journal left in the data folder.
    fn assert_no_leftovers(fx: &Fixture) {
        let mut stack = vec![fx.root().to_path_buf()];
        while let Some(d) = stack.pop() {
            for e in fs::read_dir(&d).unwrap().flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                assert!(!name.contains(".lockpick-tx-"), "left behind: {name}");
                assert_ne!(name, "tx", "a journal folder in the project");
                if e.file_type().unwrap().is_dir() {
                    stack.push(e.path());
                }
            }
        }
        assert!(fx.pending().is_empty());
    }

    #[test]
    fn applies_every_file_and_reports_progress() {
        let fx = project();
        let root = fx.root();
        let events = Mutex::new(Vec::new());
        let p = plan();
        let opts = ApplyOptions {
            expected_token: Some(p.token()),
            backup: true,
            ..fx.opts()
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
        assert_no_leftovers(&fx);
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
        assert_untouched(&fx);
    }

    #[test]
    fn refuses_a_plan_other_than_the_one_reviewed() {
        let fx = project();
        let opts = ApplyOptions {
            expected_token: Some(plan().token()),
            ..fx.opts()
        };
        let mut other = plan();
        other.patches[0].after = "EVIL\n".into();
        assert_ne!(other.token(), plan().token());
        let err = other.apply_tx(fx.root(), &opts, &|_| {}).unwrap_err();
        assert!(err.to_string().contains("review it again"), "{err}");
        assert_untouched(&fx);
    }

    #[test]
    fn a_failure_while_staging_changes_nothing() {
        for n in 0..3 {
            let fx = project();
            let opts = ApplyOptions {
                backup: true,
                fault: Some(Fault::FailAfterStaged(n)),
                ..fx.opts()
            };
            let last = Mutex::new(None);
            let err = plan()
                .apply_tx(fx.root(), &opts, &|e| *last.lock().unwrap() = Some(e))
                .unwrap_err();
            assert!(
                format!("{err:#}").contains("nothing was changed"),
                "{err:#}"
            );
            assert!(matches!(
                last.into_inner().unwrap(),
                Some(FixProgress::RolledBack { .. })
            ));
            assert_untouched(&fx);
            // The backup of a fix that never happened is gone too.
            assert_eq!(super::super::undo(fx.root()).unwrap(), None);
        }
    }

    #[test]
    fn a_failure_while_renaming_puts_everything_back() {
        for n in 0..3 {
            let fx = project();
            let opts = ApplyOptions {
                fault: Some(Fault::FailAfterRenames(n)),
                ..fx.opts()
            };
            let err = plan().apply_tx(fx.root(), &opts, &|_| {}).unwrap_err();
            assert!(format!("{err:#}").contains("put back"), "{err:#}");
            assert_untouched(&fx);
        }
    }

    const CHILD: &str = "LOCKPICK_TX_KILL_CHILD";

    /// Runs `killed_mid_commit_is_recovered` in a child process that exits
    /// in the middle of the renames, as if it were killed.
    fn kill_mid_commit(fx: &Fixture, after: usize) {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "fix::tx::tests::killed_mid_commit_is_recovered",
                "--test-threads=1",
            ])
            .env(
                CHILD,
                format!(
                    "{after}|{}|{}",
                    fx.root().display(),
                    fx.journals().dir().display()
                ),
            )
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(86), "the child must die mid-commit");
    }

    #[test]
    fn killed_mid_commit_is_recovered() {
        if let Ok(arg) = std::env::var(CHILD) {
            let mut parts = arg.splitn(3, '|');
            let (after, root, dir) = (
                parts.next().unwrap(),
                parts.next().unwrap(),
                parts.next().unwrap(),
            );
            let opts = ApplyOptions {
                backup: true,
                journals: Some(Journals::with_key_file(PathBuf::from(dir))),
                fault: Some(Fault::ExitAfterRenames(after.parse().unwrap())),
                ..Default::default()
            };
            let _ = plan().apply_tx(Path::new(root), &opts, &|_| {});
            unreachable!("the fault exits the process");
        }
        for after in 1..3 {
            let fx = project();
            let root = fx.root();
            kill_mid_commit(&fx, after);
            // Half applied, journal left behind, outside the project.
            assert_eq!(read(root, "a.txt").as_deref(), Some("ONE\n"));
            assert!(!root.join(".lockpick/tx").exists());
            let p = fx.pending();
            assert_eq!(p.len(), 1);
            assert_eq!(p[0].restore.len(), after);
            assert!(p[0].remove.is_empty() && p[0].conflicts.is_empty() && !p[0].damaged);
            // Showing the list changes nothing.
            assert_eq!(read(root, "a.txt").as_deref(), Some("ONE\n"));
            // A new fix waits for the recovery.
            let err = fx.apply(&plan()).unwrap_err();
            assert!(err.to_string().contains("interrupted"), "{err}");
            let r = fx.recover();
            assert_eq!(r.len(), 1);
            assert_eq!(r[0].restored.len(), after);
            assert!(r[0].conflicts.is_empty());
            assert_untouched(&fx);
            assert_eq!(super::super::undo(root).unwrap(), None);
        }
    }

    #[test]
    fn recovery_leaves_files_edited_after_the_crash_alone() {
        let fx = project();
        let root = fx.root();
        kill_mid_commit(&fx, 2);
        fs::write(root.join("a.txt"), "my own edit\n").unwrap();
        let p = fx.pending();
        assert_eq!(p[0].restore, ["b/c.txt"]);
        assert_eq!(p[0].conflicts, ["a.txt"]);
        let r = fx.recover();
        assert_eq!(r[0].restored, ["b/c.txt"]);
        assert_eq!(r[0].conflicts, ["a.txt"]);
        assert_eq!(read(root, "a.txt").as_deref(), Some("my own edit\n"));
        assert_eq!(read(root, "b/c.txt").as_deref(), Some("two\r\nlines\r\n"));
        assert_no_leftovers(&fx);
    }

    #[test]
    fn recovery_does_only_what_was_confirmed() {
        let fx = project();
        let root = fx.root();
        kill_mid_commit(&fx, 2);
        let shown = fx.pending();
        // The user edits a file between seeing the list and confirming it.
        fs::write(root.join("b/c.txt"), "mine\n").unwrap();
        let err = recover(root, &fx.journals(), &shown).unwrap_err();
        assert!(err.to_string().contains("look at it again"), "{err}");
        assert_eq!(read(root, "a.txt").as_deref(), Some("ONE\n"));
        // Nothing confirmed, nothing done.
        assert!(recover(root, &fx.journals(), &[]).is_err());
        assert_eq!(fx.pending().len(), 1);
    }

    #[test]
    fn journals_never_go_in_the_project_and_are_sealed() {
        let fx = project();
        let root = fx.root();
        fs::write(root.join(".env"), "STRIPE_SECRET_KEY=sk_live_abcdef\n").unwrap();
        let j = Journal {
            format: 0,
            id: "1-1-1".into(),
            root: String::new(),
            backup_id: None,
            files: vec![JournalFile {
                file: ".env".into(),
                before: Some("STRIPE_SECRET_KEY=sk_live_abcdef\n".into()),
                after_sha256: sha256(b"x"),
                tmp: tmp_name(".env", "1-1-1", 0),
            }],
        };
        let path = fx.journals().write(root, j).unwrap();
        assert!(!path.starts_with(root));
        let bytes = fs::read(&path).unwrap();
        assert!(!bytes.windows(7).any(|w| w == b"sk_live"), "clear text");
        assert!(!root.join(".lockpick/tx").exists());
    }

    /// Forged, swapped, edited or foreign journals are refused: nothing in
    /// them is used, no file is touched.
    #[test]
    fn forged_or_foreign_journals_are_refused() {
        let fx = project();
        let root = fx.root();
        fs::write(root.join(".env"), "SECRET=1\n").unwrap();
        let journals = fx.journals();
        let evil = |id: &str| Journal {
            format: 0,
            id: id.into(),
            root: String::new(),
            backup_id: None,
            files: vec![JournalFile {
                file: "a.txt".into(),
                before: Some("hacked\n".into()),
                after_sha256: sha256(b"one\n"),
                // Recovery deletes the temporary: here, the user's .env.
                tmp: ".env".into(),
            }],
        };
        // 1. A temporary name that is not the transaction's own.
        journals.write(root, evil("1-1-1")).unwrap();
        let p = fx.pending();
        assert!(p[0].damaged);
        fx.recover();
        assert_eq!(read(root, ".env").as_deref(), Some("SECRET=1\n"));
        assert_eq!(read(root, "a.txt").as_deref(), Some("one\n"));
        assert!(fx.pending().is_empty());

        // 2. A journal sealed for another project, copied over.
        let other = project();
        let mut good = evil("2-1-1");
        good.files[0].tmp = tmp_name("a.txt", "2-1-1", 0);
        let from = fx.journals().write(other.root(), good).unwrap();
        let (dir, _) = fx.journals().project(root).unwrap();
        fs::create_dir_all(&dir).unwrap();
        fs::copy(&from, dir.join("2-1-1.lpj")).unwrap();
        assert!(fx.pending()[0].damaged);
        fx.recover();
        assert_eq!(read(root, "a.txt").as_deref(), Some("one\n"));

        // 3. Renamed to another id.
        let mut good = evil("3-1-1");
        good.files[0].tmp = tmp_name("a.txt", "3-1-1", 0);
        let path = journals.write(root, good).unwrap();
        fs::rename(&path, path.with_file_name("4-1-1.lpj")).unwrap();
        assert!(fx.pending()[0].damaged);
        fx.recover();

        // 4. One byte changed.
        let mut good = evil("5-1-1");
        good.files[0].tmp = tmp_name("a.txt", "5-1-1", 0);
        let path = journals.write(root, good).unwrap();
        let mut bytes = fs::read(&path).unwrap();
        *bytes.last_mut().unwrap() ^= 1;
        fs::write(&path, bytes).unwrap();
        assert!(fx.pending()[0].damaged);
        fx.recover();

        // 5. Plain JSON, the 0.3 format.
        let (dir, _) = journals.project(root).unwrap();
        fs::write(dir.join("6-1-1.lpj"), b"{\"format\":1}").unwrap();
        assert!(fx.pending()[0].damaged);
        fx.recover();

        // 6. Sealed with another key.
        let mut good = evil("7-1-1");
        good.files[0].tmp = tmp_name("a.txt", "7-1-1", 0);
        let stranger = tempfile::tempdir().unwrap();
        let theirs = Journals::new(
            journals.dir().to_path_buf(),
            Arc::new(KeyFile::new(stranger.path().join("k"))),
        );
        theirs.write(root, good).unwrap();
        assert!(fx.pending()[0].damaged);
        fx.recover();

        assert_eq!(read(root, ".env").as_deref(), Some("SECRET=1\n"));
        assert_eq!(read(root, "a.txt").as_deref(), Some("one\n"));
        assert!(fx.pending().is_empty());
    }

    /// Every file under `root`, with its bytes, temporaries included.
    fn tree(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut out = Vec::new();
        let mut stack = vec![root.to_path_buf()];
        while let Some(d) = stack.pop() {
            for e in fs::read_dir(&d).unwrap().flatten() {
                if e.file_type().unwrap().is_dir() {
                    stack.push(e.path());
                } else {
                    out.push((e.path(), fs::read(e.path()).unwrap()));
                }
            }
        }
        out.sort();
        out
    }

    /// The property behind S1: a genuine journal of a killed fix, with any
    /// one byte changed or cut at any length, never opens, and recovering it
    /// only sets it aside. No file of the project changes, temporaries
    /// included.
    #[test]
    fn no_changed_byte_of_a_journal_is_ever_trusted() {
        let fx = project();
        let root = fx.root();
        kill_mid_commit(&fx, 1);
        let (dir, _) = fx.journals().project(root).unwrap();
        let path = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .find(|p| p.extension().is_some_and(|x| x == "lpj"))
            .expect("the killed fix left its journal");
        let genuine = fs::read(&path).unwrap();
        let before = tree(root);
        let mut forged: Vec<Vec<u8>> = Vec::new();
        for i in 0..genuine.len() {
            for bit in [0x01, 0x80] {
                let mut b = genuine.clone();
                b[i] ^= bit;
                forged.push(b);
            }
        }
        // An empty file means nothing was staged yet, so cuts keep a byte.
        forged.extend((1..genuine.len()).map(|n| genuine[..n].to_vec()));
        for (n, bytes) in forged.iter().enumerate() {
            fs::write(&path, bytes).unwrap();
            let p = fx.pending();
            assert_eq!(p.len(), 1, "mutation {n}");
            assert!(p[0].damaged, "mutation {n} opened");
            assert!(p[0].restore.is_empty() && p[0].remove.is_empty());
            fx.recover();
            assert!(!path.exists(), "mutation {n} was not set aside");
            assert!(tree(root) == before, "mutation {n} touched a file");
        }
        // The genuine journal still recovers.
        fs::write(&path, &genuine).unwrap();
        assert!(!fx.pending()[0].damaged);
        fx.recover();
        assert_untouched(&fx);
    }

    /// A journal from 0.3, in the project, is never read: it neither blocks
    /// a fix nor recovers anything, and the caller can warn about it.
    #[test]
    fn journals_in_the_project_are_ignored() {
        let fx = project();
        let root = fx.root();
        fs::write(root.join(".env"), "SECRET=1\n").unwrap();
        fs::create_dir_all(root.join(".lockpick/tx")).unwrap();
        let forged = serde_json::json!({
            "format": 1, "id": "1-1-1", "state": "pending",
            "files": [{"file": "a.txt", "before": "hacked\n",
                       "after_sha256": sha256(b"one\n"), "tmp": ".env"}]
        });
        fs::write(root.join(".lockpick/tx/1-1-1.json"), forged.to_string()).unwrap();
        assert_eq!(
            journal::legacy_in_project(root),
            [".lockpick/tx/1-1-1.json"]
        );
        assert!(fx.pending().is_empty());
        fx.apply(&plan()).unwrap();
        assert_eq!(read(root, ".env").as_deref(), Some("SECRET=1\n"));
        assert_eq!(read(root, "a.txt").as_deref(), Some("ONE\n"));
    }

    /// A journal whose key is away for now (keychain locked) is neither
    /// used nor set aside: fixing waits, and it recovers once the key is back.
    #[test]
    fn a_missing_key_blocks_without_discarding() {
        struct Away;
        impl Sealer for Away {
            fn seal(&self, _: &[u8], _: &[u8]) -> Result<Vec<u8>> {
                bail!("no key")
            }
            fn open(&self, _: &[u8], _: &[u8]) -> Result<Vec<u8>> {
                Err(journal::KeyUnavailable("keychain locked".into()).into())
            }
        }
        let fx = project();
        let root = fx.root();
        kill_mid_commit(&fx, 1);
        let away = Journals::new(fx.journals().dir().to_path_buf(), Arc::new(Away));
        let err = pending(root, &away).unwrap_err();
        assert!(format!("{err:#}").contains("not available"), "{err:#}");
        let opts = ApplyOptions {
            journals: Some(away.clone()),
            ..Default::default()
        };
        assert!(plan().apply_tx(root, &opts, &|_| {}).is_err());
        // The key is back: it recovers.
        assert_eq!(fx.pending().len(), 1);
        fx.recover();
        assert_untouched(&fx);
    }

    #[test]
    fn the_key_file_is_shared_and_stable() {
        let dir = tempfile::tempdir().unwrap();
        let a = KeyFile::new(dir.path().join("k/journal.key"));
        let sealed = a.seal(b"aad", b"secret").unwrap();
        let b = KeyFile::new(dir.path().join("k/journal.key"));
        assert_eq!(b.open(b"aad", &sealed).unwrap(), b"secret");
        assert!(b.open(b"other", &sealed).is_err());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(&dir.path().join("k/journal.key")), 0o600);
            assert_eq!(mode(&dir.path().join("k")), 0o700);
        }
    }

    #[test]
    fn refuses_files_that_are_not_utf8() {
        let fx = project();
        let root = fx.root();
        fs::write(root.join("bin.txt"), b"caf\xe9\n").unwrap();
        let p = FixPlan {
            patches: vec![patch("bin.txt", Some("caf\u{fffd}\n"), "cafe\n")],
            ..Default::default()
        };
        let err = fx.apply(&p).unwrap_err();
        assert!(err.to_string().contains("not UTF-8"), "{err}");
        assert_eq!(fs::read(root.join("bin.txt")).unwrap(), b"caf\xe9\n");
    }

    #[cfg(unix)]
    #[test]
    fn keeps_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let fx = project();
        let root = fx.root();
        fs::set_permissions(root.join("a.txt"), fs::Permissions::from_mode(0o755)).unwrap();
        fx.apply(&plan()).unwrap();
        let mode = fs::metadata(root.join("a.txt"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o755);
    }

    #[test]
    fn a_conflict_blocks_the_plan() {
        let fx = project();
        let mut p = plan();
        p.conflicts.push(super::super::Conflict {
            file: "a.txt".into(),
            rules: vec!["LP-A-001".into(), "LP-B-001".into()],
        });
        assert!(fx.apply(&p).is_err());
        assert_untouched(&fx);
    }
}
