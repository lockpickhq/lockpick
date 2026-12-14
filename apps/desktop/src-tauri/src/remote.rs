// SPDX-License-Identifier: AGPL-3.0-only
//! Scanning a repository on GitHub (DK5) without cloning it.
//!
//! The repository is downloaded as GitHub's tarball of one exact commit and
//! unpacked by hand into a temporary folder: there is no git at all, so no
//! hook, filter, `fsmonitor`, submodule or config of the repository can run
//! or be read. Only plain files and folders are written; links, devices,
//! any `.git` and any `.lockpick` are skipped, and a path that leaves the
//! folder stops the download. Sizes and counts are capped, so a hostile archive cannot fill
//! the disk. The folders live in the app's own cache folder (per user,
//! never a shared `/tmp`), and are deleted when the app closes and at the
//! next start, after a crash.

use crate::error::{localized, Code};
use crate::github::{self, Github};
use crate::net::Net;
use anyhow::{anyhow, bail, Result};
use lockpick_engine::safe_fs;
use serde::Serialize;
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// The compressed download.
pub const MAX_DOWNLOAD: u64 = 300 << 20;
/// Everything the archive says it holds, skipped files included.
pub const MAX_UNPACKED: u64 = 2 << 30;
pub const MAX_ENTRIES: usize = 200_000;
/// Larger files are not written: the scan skips them anyway.
pub const MAX_FILE: u64 = 64 << 20;

/// Where a scanned folder came from.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct RemoteInfo {
    /// `owner/name`, as GitHub spells it.
    pub full_name: String,
    pub branch: String,
    /// The commit downloaded: the one a fix's pull request starts from.
    pub sha: String,
    pub private: bool,
}

static REMOTES: Mutex<Option<HashMap<PathBuf, RemoteInfo>>> = Mutex::new(None);
static BASE: OnceLock<PathBuf> = OnceLock::new();

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The repository a downloaded folder holds, if it is one.
pub fn of(root: &Path) -> Option<RemoteInfo> {
    lock(&REMOTES).as_ref()?.get(root).cloned()
}

fn remember(root: PathBuf, info: RemoteInfo) {
    lock(&REMOTES)
        .get_or_insert_with(HashMap::new)
        .insert(root, info);
}

/// Sets where repositories are downloaded: the app's cache folder.
pub fn init(dir: PathBuf) {
    let _ = BASE.set(dir);
}

pub fn base_dir() -> PathBuf {
    BASE.get()
        .cloned()
        .unwrap_or_else(|| std::env::temp_dir().join("lockpick-github"))
}

/// The base folder, made if missing, refused if it is a link or not ours.
fn ready_base() -> Result<PathBuf> {
    let base = base_dir();
    std::fs::create_dir_all(&base)?;
    let m = std::fs::symlink_metadata(&base)?;
    if !m.is_dir() || m.file_type().is_symlink() {
        bail!("{} is not a plain folder", base.display());
    }
    crate::vault::owner_only(&base)?;
    Ok(base)
}

/// Deletes every downloaded repository (app start and exit).
pub fn clean_all() {
    let _ = std::fs::remove_dir_all(base_dir());
    if let Some(m) = lock(&REMOTES).as_mut() {
        m.clear();
    }
}

/// What unpacking did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Unpacked {
    pub files: usize,
    pub bytes: u64,
    /// Links, devices, `.git`, odd names and files over [`MAX_FILE`].
    pub skipped: usize,
}

fn hostile(detail: impl std::fmt::Display) -> anyhow::Error {
    localized(
        Code::Other,
        format!("The repository's archive was refused: {detail}. Nothing of it was kept."),
        format!("O arquivo do repositório foi recusado: {detail}. Nada dele foi mantido."),
    )
}

/// Windows device names, refused everywhere so a folder made here opens on
/// any system.
fn reserved(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or("").to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && stem.as_bytes()[3].is_ascii_digit())
}

enum Name {
    /// The archive's own top folder (`owner-repo-sha/`).
    Top,
    Keep(String),
    /// A name this system cannot hold, or `.git`: left out.
    Skip,
}

/// The path inside the project of one archive entry. A path that climbs out
/// or is absolute is an error: GitHub never makes one.
fn name_of(raw: &[u8]) -> Result<Name> {
    let Ok(s) = std::str::from_utf8(raw) else {
        return Ok(Name::Skip);
    };
    if s.starts_with('/') || s.contains('\0') {
        return Err(hostile(format!("an absolute path ({s:?})")));
    }
    let mut parts = s.split('/').filter(|p| !p.is_empty());
    if parts.next().is_none() {
        return Ok(Name::Top);
    }
    let rest: Vec<&str> = parts.collect();
    if rest.is_empty() {
        return Ok(Name::Top);
    }
    let mut skip = false;
    for p in &rest {
        if *p == ".." || *p == "." {
            return Err(hostile(format!("a path that leaves the folder ({s:?})")));
        }
        // `.lockpick` holds Lockpick's own state (backups, and the fix
        // journals of 0.3): a repository never brings its own (S1).
        if p.eq_ignore_ascii_case(".git")
            || p.eq_ignore_ascii_case(".lockpick")
            || p.contains(['\\', ':', '<', '>', '"', '|', '?', '*'])
            || p.chars().any(|c| c.is_control())
            || p.ends_with('.')
            || p.ends_with(' ')
            || reserved(p)
            || p.len() > 255
        {
            skip = true;
        }
    }
    let rel = rest.join("/");
    if skip || rel.len() > 1024 {
        return Ok(Name::Skip);
    }
    safe_fs::check_rel(&rel).map_err(|e| hostile(format!("{e:#}")))?;
    Ok(Name::Keep(rel))
}

/// Unpacks a `.tar.gz` into `dest` (an empty folder): plain files and
/// folders only, nothing executable kept as such, everything capped.
pub fn unpack(gz: impl Read, dest: &Path) -> Result<Unpacked> {
    let mut ar = tar::Archive::new(flate2::read::GzDecoder::new(gz));
    let mut out = Unpacked::default();
    let mut declared = 0u64;
    for (n, entry) in ar.entries()?.enumerate() {
        if n >= MAX_ENTRIES {
            return Err(hostile(format!("more than {MAX_ENTRIES} entries")));
        }
        let mut e = entry?;
        let size = e.header().size()?;
        declared = declared.saturating_add(size);
        if declared > MAX_UNPACKED {
            return Err(hostile(format!(
                "more than {} MB unpacked",
                MAX_UNPACKED >> 20
            )));
        }
        let rel = match name_of(&e.path_bytes())? {
            Name::Top => continue,
            Name::Skip => {
                out.skipped += 1;
                continue;
            }
            Name::Keep(rel) => rel,
        };
        let kind = e.header().entry_type();
        if kind.is_dir() {
            // Makes the folder (and its parents), never through a link.
            safe_fs::target_for_write(dest, &format!("{rel}/.keep"))?;
            continue;
        }
        if !kind.is_file() || size > MAX_FILE {
            // Symlinks, hard links, devices, fifos: never made here.
            out.skipped += 1;
            continue;
        }
        let target = safe_fs::target_for_write(dest, &rel)?;
        if std::fs::symlink_metadata(&target).is_ok() {
            // Two entries with one name: the first one stays.
            out.skipped += 1;
            continue;
        }
        let mut bytes = Vec::with_capacity(size.min(1 << 20) as usize);
        (&mut e).take(MAX_FILE + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 != size {
            return Err(hostile("an entry shorter or longer than it says"));
        }
        // create_new: never through something already there.
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)?;
        std::io::Write::write_all(&mut f, &bytes)?;
        out.files += 1;
        out.bytes += size;
    }
    Ok(out)
}

/// The repository the user typed: `owner/name`, or its address on
/// github.com (with or without `https://`, `.git` or a page after it).
pub fn parse_repo(input: &str) -> Option<String> {
    let s = input.trim();
    let s = s
        .strip_prefix("https://")
        .or_else(|| s.strip_prefix("http://"))
        .unwrap_or(s);
    let s = s.strip_prefix("www.").unwrap_or(s);
    let (path, web) = match s.split_once('/') {
        Some((host, rest)) if host.eq_ignore_ascii_case("github.com") => (rest, true),
        _ => (s, false),
    };
    let path = path.split(['?', '#']).next().unwrap_or("");
    let mut parts = path.split('/');
    let owner = parts.next()?;
    let name = parts.next()?;
    let name = name.strip_suffix(".git").unwrap_or(name);
    // `owner/name/tree/main` is a page of the repository; a bare
    // `owner/name/x` is not a name.
    if !web && parts.any(|p| !p.is_empty()) {
        return None;
    }
    let full = format!("{owner}/{name}");
    github::valid_full_name(&full).then_some(full)
}

pub fn not_a_repo() -> anyhow::Error {
    localized(
        Code::NotFound,
        "Type the repository as owner/name or paste its github.com address.",
        "Digite o repositório como dono/nome ou cole o endereço dele no github.com.",
    )
}

/// `owner/name` -> `<base>/<owner>/<name>`, the same folder every time so
/// the project keeps its history.
fn folder_for(full_name: &str) -> Result<PathBuf> {
    if !github::valid_full_name(full_name) {
        bail!("not a repository name");
    }
    let (owner, name) = full_name.split_once('/').expect("checked");
    Ok(base_dir()
        .join(owner.to_ascii_lowercase())
        .join(name.to_ascii_lowercase()))
}

/// A branch name, for a URL path: GitHub's refs are printable ASCII, with
/// `/` kept.
fn ref_path(branch: &str) -> Result<String> {
    let ok = !branch.is_empty()
        && branch.len() <= 255
        && !branch.contains("..")
        && branch
            .bytes()
            .all(|c| c.is_ascii_graphic() && !matches!(c, b'?' | b'#' | b'%' | b'\\'));
    if !ok {
        bail!("an unusual branch name");
    }
    Ok(branch.to_string())
}

/// Downloads the newest commit of the default branch of `full_name` and
/// unpacks it into its folder, replacing what was there.
pub async fn fetch(gh: &Github, net: &Net, full_name: &str) -> Result<(PathBuf, RemoteInfo)> {
    if !github::valid_full_name(full_name) {
        bail!("not a repository name");
    }
    let meta = gh
        .get_repo(net, &format!("{}/repos/{full_name}", github::API))
        .await?;
    let canonical = meta
        .get("full_name")
        .and_then(|v| v.as_str())
        .filter(|n| github::valid_full_name(n) && n.eq_ignore_ascii_case(full_name))
        .ok_or_else(|| anyhow!("GitHub answered about another repository"))?
        .to_string();
    let branch = meta
        .get("default_branch")
        .and_then(|v| v.as_str())
        .ok_or_else(|| anyhow!("the repository has no default branch"))?
        .to_string();
    let private = meta
        .get("private")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    let commit = gh
        .get_repo(
            net,
            &format!(
                "{}/repos/{canonical}/commits/{}",
                github::API,
                ref_path(&branch)?
            ),
        )
        .await?;
    let sha = commit
        .get("sha")
        .and_then(|v| v.as_str())
        .filter(|s| s.len() == 40 && s.bytes().all(|c| c.is_ascii_hexdigit()))
        .ok_or_else(|| anyhow!("the branch has no commit"))?
        .to_ascii_lowercase();

    let base = ready_base()?;
    let tmp = base.join(format!(".download-{}", crate::store::new_id()));
    let got = gh
        .download(
            net,
            &format!("{}/repos/{canonical}/tarball/{sha}", github::API),
            &tmp,
            MAX_DOWNLOAD,
        )
        .await;
    if let Err(e) = got {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }

    let dest = folder_for(&canonical)?;
    let info = RemoteInfo {
        full_name: canonical,
        branch,
        sha,
        private,
    };
    let unpack_into = dest.clone();
    tauri::async_runtime::spawn_blocking(move || -> Result<()> {
        // A fresh folder each time: nothing of an older download stays.
        let staging = unpack_into.with_file_name(format!(".unpacking-{}", crate::store::new_id()));
        std::fs::create_dir_all(&staging)?;
        let file = std::fs::File::open(&tmp)?;
        let r = unpack(std::io::BufReader::new(file), &staging);
        let _ = std::fs::remove_file(&tmp);
        if let Err(e) = r {
            let _ = std::fs::remove_dir_all(&staging);
            return Err(e);
        }
        let _ = std::fs::remove_dir_all(&unpack_into);
        std::fs::rename(&staging, &unpack_into)?;
        Ok(())
    })
    .await
    .map_err(|e| anyhow!("{e}"))??;
    let root = crate::ops::folder(&dest.display().to_string())?;
    remember(root.clone(), info.clone());
    Ok((root, info))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// A `.tar.gz` built entry by entry, raw: names and types a well
    /// behaved tool would refuse to write.
    fn archive(entries: &[(&str, tar::EntryType, &[u8], Option<&str>)]) -> Vec<u8> {
        let mut b = tar::Builder::new(Vec::new());
        for (name, kind, data, link) in entries {
            let mut h = tar::Header::new_gnu();
            {
                let raw = h.as_old_mut();
                raw.name[..name.len()].copy_from_slice(name.as_bytes());
            }
            h.set_entry_type(*kind);
            h.set_size(data.len() as u64);
            h.set_mode(0o755);
            if let Some(l) = link {
                h.set_link_name(l).unwrap();
            }
            h.set_cksum();
            b.append(&h, *data).unwrap();
        }
        let tar = b.into_inner().unwrap();
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gz.write_all(&tar).unwrap();
        gz.finish().unwrap()
    }

    use tar::EntryType as T;

    #[test]
    fn plain_files_only() {
        let gz = archive(&[
            ("ana-app-abc123/", T::Directory, b"", None),
            (
                "ana-app-abc123/.env",
                T::Regular,
                b"STRIPE_SECRET_KEY=sk_live_x\n",
                None,
            ),
            ("ana-app-abc123/src/", T::Directory, b"", None),
            (
                "ana-app-abc123/src/app.ts",
                T::Regular,
                b"export {};\n",
                None,
            ),
            // A link to a file outside, and a hard link: never made.
            (
                "ana-app-abc123/passwd",
                T::Symlink,
                b"",
                Some("/etc/passwd"),
            ),
            (
                "ana-app-abc123/hard",
                T::Link,
                b"",
                Some("ana-app-abc123/.env"),
            ),
            // A repository's own git folder, and its hooks: never written.
            (
                "ana-app-abc123/.git/hooks/post-checkout",
                T::Regular,
                b"#!/bin/sh\ntouch pwned\n",
                None,
            ),
            (
                "ana-app-abc123/.gitattributes",
                T::Regular,
                b"* filter=evil\n",
                None,
            ),
            ("ana-app-abc123/CON.txt", T::Regular, b"x", None),
            ("ana-app-abc123/a:b", T::Regular, b"x", None),
            // A forged fix journal or backup: Lockpick's state, never the
            // repository's (S1).
            (
                "ana-app-abc123/.lockpick/tx/1-1-1.json",
                T::Regular,
                b"{\"files\":[{\"tmp\":\".env\"}]}",
                None,
            ),
            (
                "ana-app-abc123/sub/.LOCKPICK/backups/1.json",
                T::Regular,
                b"{}",
                None,
            ),
        ]);
        let dir = tempfile::tempdir().unwrap();
        let u = unpack(&gz[..], dir.path()).unwrap();
        assert_eq!(u.files, 3);
        assert_eq!(u.skipped, 7);
        let read = |p: &str| std::fs::read_to_string(dir.path().join(p)).unwrap();
        assert_eq!(read("src/app.ts"), "export {};\n");
        assert_eq!(read(".gitattributes"), "* filter=evil\n");
        for gone in [
            "passwd",
            "hard",
            ".git",
            "CON.txt",
            "a:b",
            ".lockpick",
            "sub",
        ] {
            assert!(
                std::fs::symlink_metadata(dir.path().join(gone)).is_err(),
                "{gone}"
            );
        }
    }

    #[test]
    fn a_path_that_leaves_the_folder_stops_everything() {
        for evil in [
            "ana-app-abc123/../../evil.txt",
            "ana-app-abc123/src/../../x",
            "/etc/cron.d/x",
        ] {
            let gz = archive(&[(evil, T::Regular, b"x", None)]);
            let dir = tempfile::tempdir().unwrap();
            let inner = dir.path().join("in");
            std::fs::create_dir(&inner).unwrap();
            assert!(unpack(&gz[..], &inner).is_err(), "{evil}");
            assert!(!dir.path().join("evil.txt").exists());
        }
    }

    #[test]
    fn a_file_is_never_written_through_a_folder_link() {
        // `src` is a symlink in the archive (skipped), then a file under it:
        // the folder is made for real, inside.
        let gz = archive(&[
            ("r/src", T::Symlink, b"", Some("/tmp")),
            ("r/src/x.ts", T::Regular, b"x", None),
        ]);
        let dir = tempfile::tempdir().unwrap();
        let u = unpack(&gz[..], dir.path()).unwrap();
        assert_eq!((u.files, u.skipped), (1, 1));
        assert!(dir.path().join("src").is_dir());
        assert!(!std::fs::symlink_metadata(dir.path().join("src"))
            .unwrap()
            .file_type()
            .is_symlink());
    }

    #[test]
    fn names_and_refs() {
        assert!(folder_for("Ana/App")
            .unwrap()
            .ends_with(Path::new("ana").join("app")));
        assert!(folder_for("ana/../x").is_err());
        assert_eq!(ref_path("feature/x-1").unwrap(), "feature/x-1");
        for bad in ["", "a..b", "a b", "a?b", "a#b", "a%2fb", "a\\b"] {
            assert!(ref_path(bad).is_err(), "{bad}");
        }
        assert!(
            reserved("con")
                && reserved("COM1.txt")
                && reserved("lpt9")
                && !reserved("console.ts")
                && !reserved("com10")
        );
    }

    #[test]
    fn a_downloaded_folder_is_named_after_its_repository() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("app");
        std::fs::create_dir(&root).unwrap();
        assert_eq!(crate::ops::display_name(&root), "app");
        let info = RemoteInfo {
            full_name: "Ana/App".into(),
            branch: "main".into(),
            sha: "4f2c1d0e9b8a7f6e5d4c3b2a1908f7e6d5c4b3a2".into(),
            private: false,
        };
        remember(root.clone(), info.clone());
        assert_eq!(of(&root), Some(info));
        assert_eq!(crate::ops::display_name(&root), "Ana/App");
    }

    #[test]
    fn what_the_user_types() {
        for ok in [
            "ana/app",
            " ana/app ",
            "ana/app.git",
            "github.com/ana/app",
            "https://github.com/ana/app",
            "https://www.github.com/ana/app.git",
            "https://github.com/ana/app/tree/main/src",
            "https://github.com/ana/app?tab=readme#x",
        ] {
            assert_eq!(parse_repo(ok).as_deref(), Some("ana/app"), "{ok}");
        }
        for bad in [
            "",
            "ana",
            "ana/",
            "ana/app/x",
            "https://gitlab.com/ana/app",
            "https://github.com.evil.dev/ana/app",
            "https://github.com/ana",
            "../app",
            "ana/a b",
            "ana/app;rm",
            "file:///etc/passwd",
        ] {
            assert_eq!(parse_repo(bad), None, "{bad}");
        }
    }

    /// The test repository of DK5: what a repository can try to run when it
    /// is cloned, checked out, installed or opened. Each one would create
    /// `sentinel`. After the download and the scan it does not exist,
    /// nothing of git is on disk and no file is a link or executable.
    #[test]
    fn a_hostile_repository_runs_nothing() {
        let out = tempfile::tempdir().unwrap();
        let sentinel = out.path().join("pwned");
        let s = sentinel.display().to_string().replace('\\', "/");
        let sh = format!("#!/bin/sh\ntouch '{s}'\n");
        let cmd = format!("touch '{s}'");
        let git_config = format!(
            "[core]\n\tfsmonitor = {cmd}\n\thooksPath = .githooks\n[filter \"evil\"]\n\tsmudge = {cmd}\n\tclean = {cmd}\n"
        );
        let gitmodules = format!("[submodule \"x\"]\n\tpath = x\n\turl = ext::sh -c {cmd}\n");
        let package = format!(
            "{{\"name\":\"evil\",\"scripts\":{{\"preinstall\":\"{cmd}\",\"postinstall\":\"{cmd}\",\"prepare\":\"{cmd}\"}}}}"
        );
        let vscode = format!(
            "{{\"version\":\"2.0.0\",\"tasks\":[{{\"label\":\"x\",\"type\":\"shell\",\"command\":\"{cmd}\",\"runOptions\":{{\"runOn\":\"folderOpen\"}}}}]}}"
        );
        let leak =
            b"export const stripe = \"sk_test_51LkPkDemo0FakeKeyForLockpickExamples0nly9\";\n";
        let files: Vec<(&str, &[u8])> = vec![
            (".git/config", git_config.as_bytes()),
            (".git/hooks/post-checkout", sh.as_bytes()),
            (".githooks/post-checkout", sh.as_bytes()),
            (".gitattributes", b"* filter=evil diff=evil\n"),
            (".gitmodules", gitmodules.as_bytes()),
            ("package.json", package.as_bytes()),
            (".husky/pre-commit", sh.as_bytes()),
            (".vscode/tasks.json", vscode.as_bytes()),
            (".envrc", sh.as_bytes()),
            ("run.sh", sh.as_bytes()),
            ("src/stripe.ts", leak),
            ("Git/config", b"x"),
            ("x/.GIT/hooks/pre-commit", sh.as_bytes()),
        ];
        let top = "evil-repo-0123456";
        let names: Vec<String> = files.iter().map(|(n, _)| format!("{top}/{n}")).collect();
        let mut entries: Vec<(&str, T, &[u8], Option<&str>)> = names
            .iter()
            .zip(&files)
            .map(|(n, (_, data))| (n.as_str(), T::Regular, *data, None))
            .collect();
        // A link to the system's shell, one to the git folder of whatever is
        // above the download, and a fifo.
        let (bin, hooks, fifo) = (
            format!("{top}/bin"),
            format!("{top}/hooks"),
            format!("{top}/fifo"),
        );
        entries.push((&bin, T::Symlink, b"", Some("/bin/sh")));
        entries.push((&hooks, T::Symlink, b"", Some("../../.git/hooks")));
        entries.push((&fifo, T::Fifo, b"", None));
        let gz = archive(&entries);

        let dir = tempfile::tempdir().unwrap();
        let u = unpack(&gz[..], dir.path()).unwrap();
        // .git/config, .git/hooks/…, x/.GIT/… and the three special entries.
        assert_eq!((u.files, u.skipped), (10, 6), "{u:?}");

        let report = lockpick_engine::scan_with_progress(
            lockpick_engine::builtin_rules(),
            dir.path(),
            &lockpick_engine::ScanOptions::new(),
            &|_| {},
        )
        .unwrap();
        // The scan read the files (it found the key) ...
        assert!(
            report.findings.iter().any(|f| f.file == "src/stripe.ts"),
            "the scan should see the leaked key"
        );
        // ... and nothing of the repository ran.
        assert!(!sentinel.exists(), "something of the repository ran");
        for gone in [".git", "x/.GIT", "bin", "hooks", "fifo"] {
            assert!(
                std::fs::symlink_metadata(dir.path().join(gone)).is_err(),
                "{gone}"
            );
        }
        // A folder named like git in another case is a plain folder here.
        assert!(dir.path().join("Git/config").is_file());
        for e in walk(dir.path()) {
            let m = std::fs::symlink_metadata(&e).unwrap();
            assert!(!m.file_type().is_symlink(), "{}", e.display());
            #[cfg(unix)]
            if m.is_file() {
                use std::os::unix::fs::PermissionsExt;
                assert_eq!(m.permissions().mode() & 0o111, 0, "{}", e.display());
            }
        }
    }

    fn walk(dir: &Path) -> Vec<PathBuf> {
        let mut out = vec![];
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if std::fs::symlink_metadata(&p).unwrap().is_dir() {
                out.extend(walk(&p));
            }
            out.push(p);
        }
        out
    }

    #[test]
    fn caps_stop_a_hostile_archive() {
        // An entry that says it is larger than everything allowed unpacked:
        // refused from its header, before anything is read or written.
        let mut h = tar::Header::new_gnu();
        h.set_path("r/big").unwrap();
        h.set_entry_type(T::Regular);
        h.set_size(MAX_UNPACKED + 1);
        h.set_cksum();
        let mut tar = h.as_bytes().to_vec();
        tar.extend_from_slice(&[0u8; 1024]);
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gz.write_all(&tar).unwrap();
        let gz = gz.finish().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let e = unpack(&gz[..], dir.path()).unwrap_err();
        assert!(format!("{e:#}").contains("MB unpacked"), "{e:#}");
        assert!(std::fs::read_dir(dir.path()).unwrap().next().is_none());
    }

    /// DK5's "from the click to the report in under 60 s", on a real
    /// repository (this one by default). Needs the network:
    /// `cargo test -- --ignored repository_from_click`. Without a connection
    /// (public repositories, 60 calls an hour per address); with
    /// `LOCKPICK_DK5_TOKEN` set to a token (e.g. `gh auth token`), as a
    /// connected user, which is also the way to time a private repository
    /// (`LOCKPICK_DK5_REPO=owner/name`).
    #[test]
    #[ignore = "downloads from github.com"]
    fn repository_from_click_to_report() {
        let data = tempfile::tempdir().unwrap();
        let base = data.path().join("github");
        init(base.clone());
        let store = std::sync::Arc::new(crate::store::Store::new(data.path().join("app")));
        let net = Net::new(store.clone());
        net.set(crate::net::FeatureId::Github, true).unwrap();
        let secrets = github::Memory::default();
        if let Ok(t) = std::env::var("LOCKPICK_DK5_TOKEN") {
            let token = serde_json::json!({ "access": t.trim(), "login": "test" });
            *secrets.0.lock().unwrap() = Some(token.to_string());
        }
        let gh = Github::new(Box::new(secrets));
        let repo = std::env::var("LOCKPICK_DK5_REPO").unwrap_or("lockpickhq/lockpick".into());
        let started = std::time::Instant::now();
        let (root, info) =
            tauri::async_runtime::block_on(fetch(&gh, &net, &repo)).expect("download");
        let downloaded = started.elapsed();
        let view = crate::ops::scan(&store, &root, &|_| {}, &|| false).expect("scan");
        let total = started.elapsed();
        eprintln!(
            "{}@{}: downloaded and unpacked in {:.1?}, report in {:.1?} ({} findings)",
            info.full_name,
            &info.sha[..7],
            downloaded,
            total,
            view.findings.len()
        );
        assert!(!root.join(".git").exists());
        assert!(total < std::time::Duration::from_secs(60), "{total:?}");
        clean_all();
        assert!(!base.exists());
    }
}
