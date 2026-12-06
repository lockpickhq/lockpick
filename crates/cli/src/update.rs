// SPDX-License-Identifier: AGPL-3.0-only
//! `lockpick update` (C9).
//!
//! A copy a package manager owns (npm, Homebrew, cargo, winget, Scoop) is
//! updated by that manager: this only prints its command. A copy from the
//! install script is replaced here, and only after:
//!
//! 1. `SHA256SUMS` of the release verifies against the minisign public key
//!    built into this binary ([`PUBLIC_KEY`]), with no cosign or other tool;
//! 2. the signed (trusted) comment names the release, `lockpick vX.Y.Z
//!    SHA256SUMS`, so an old signed release cannot be passed off as new,
//!    and it is newer than this one unless `--version` asks for it;
//! 3. the archive's SHA-256 is the one `SHA256SUMS` lists for it.
//!
//! The new executable then takes the old one's place atomically: a rename
//! over it on Unix; on Windows, where a running exe cannot be overwritten
//! but can be renamed, the old one moves aside first and is removed the
//! next time.
//!
//! Downloads go through the system `curl`: HTTPS only (redirects too), TLS
//! 1.2 or newer, size and time limits. This and `lockpick db update` (which
//! uses the same download) are the only commands that talk to the network.

use crate::install::Method;
use anyhow::{bail, Context, Result};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

/// The official release signing key (minisign, Ed25519, key id
/// C02DE9E95179E4D2). `SHA256SUMS.minisig` must verify against it.
pub const PUBLIC_KEY: &str = "RWTS5HlR6ektwBx9vvR4GweEQz/idn22NTeJliehDGUr1mNCSKc9pygS";

const RELEASES: &str = "https://github.com/lockpickhq/lockpick/releases";

/// The release asset of this platform, as the release workflow names it.
pub fn asset() -> Option<&'static str> {
    let a = match (std::env::consts::ARCH, std::env::consts::OS) {
        ("x86_64", "linux") => "lockpick-x86_64-unknown-linux-musl.tar.gz",
        ("aarch64", "linux") => "lockpick-aarch64-unknown-linux-musl.tar.gz",
        ("x86_64", "macos") => "lockpick-x86_64-apple-darwin.tar.gz",
        ("aarch64", "macos") => "lockpick-aarch64-apple-darwin.tar.gz",
        ("x86_64", "windows") => "lockpick-x86_64-pc-windows-msvc.zip",
        ("aarch64", "windows") => "lockpick-aarch64-pc-windows-msvc.zip",
        _ => return None,
    };
    Some(a)
}

/// `0.2.10` > `0.2.9`; pre-releases (`0.3.0-rc.1`) sort before the release.
pub fn newer(a: &str, b: &str) -> bool {
    fn parts(v: &str) -> (Vec<u64>, bool) {
        let v = v.trim_start_matches('v');
        let (core, pre) = match v.split_once('-') {
            Some((c, _)) => (c, true),
            None => (v, false),
        };
        (
            core.split('.').map(|p| p.parse().unwrap_or(0)).collect(),
            pre,
        )
    }
    let ((ca, pa), (cb, pb)) = (parts(a), parts(b));
    match ca.cmp(&cb) {
        std::cmp::Ordering::Equal => pb && !pa,
        o => o == std::cmp::Ordering::Greater,
    }
}

/// A version as typed: digits, dots, and a pre-release tag.
fn valid_version(v: &str) -> bool {
    let v = v.trim_start_matches('v');
    !v.is_empty()
        && v.len() <= 32
        && v.starts_with(|c: char| c.is_ascii_digit())
        && v.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
}

/// Checks the signature of `SHA256SUMS` and returns the version its signed
/// comment names.
pub fn verify_sums(public_key: &str, sums: &[u8], minisig: &str) -> Result<String> {
    let pk = minisign_verify::PublicKey::from_base64(public_key.trim())
        .map_err(|e| anyhow::anyhow!("bad public key: {e}"))?;
    let sig = minisign_verify::Signature::decode(minisig)
        .map_err(|e| anyhow::anyhow!("SHA256SUMS.minisig is not a signature: {e}"))?;
    pk.verify(sums, &sig, false)
        .map_err(|_| anyhow::anyhow!("SHA256SUMS does not match its signature"))?;
    let comment = sig.trusted_comment();
    let version = comment
        .strip_prefix("lockpick v")
        .and_then(|r| r.strip_suffix(" SHA256SUMS"))
        .filter(|v| valid_version(v))
        .with_context(|| format!("unexpected signed comment: {comment:?}"))?;
    Ok(version.to_string())
}

/// The SHA-256 `SHA256SUMS` lists for `name`.
pub fn expected_sha(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|l| {
        let (hash, file) = l.split_once(char::is_whitespace)?;
        let file = file.trim_start().trim_start_matches('*');
        (file == name && hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| hash.to_ascii_lowercase())
    })
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Downloads `url` into `dest` with the system curl.
pub(crate) fn download(url: &str, dest: &Path, max_bytes: u64) -> Result<()> {
    let o = std::process::Command::new("curl")
        .args([
            "--silent",
            "--show-error",
            "--fail",
            "--location",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--tlsv1.2",
            "--max-time",
            "300",
            "--max-redirs",
            "5",
            "--max-filesize",
            &max_bytes.to_string(),
            "--user-agent",
            &format!("lockpick/{}", lockpick_engine::VERSION),
            "--output",
        ])
        .arg(dest)
        .arg(url)
        .stdin(std::process::Stdio::null())
        .output()
        .context("running curl; is it installed?")?;
    if !o.status.success() {
        bail!(
            "downloading {url}: {}",
            crate::render::clean(String::from_utf8_lossy(&o.stderr).trim())
        );
    }
    Ok(())
}

/// The system `tar` (bsdtar on Windows 10 and later reads zip too).
fn tar() -> PathBuf {
    if cfg!(windows) {
        if let Some(root) = std::env::var_os("SystemRoot") {
            return PathBuf::from(root).join("System32").join("tar.exe");
        }
    }
    PathBuf::from("tar")
}

/// A release, downloaded and verified, ready to install.
pub struct Verified {
    pub version: String,
    /// Holds the files until the swap.
    _dir: tempfile::TempDir,
    pub exe: PathBuf,
}

/// The release `version` (`None`: the latest), or `None` when it is not
/// newer than this binary and was not asked for by name.
pub fn fetch(public_key: &str, version: Option<&str>) -> Result<Option<Verified>> {
    let base = match version {
        Some(v) if valid_version(v) => {
            format!("{RELEASES}/download/v{}", v.trim_start_matches('v'))
        }
        Some(v) => bail!("not a version: {v:?}"),
        None => format!("{RELEASES}/latest/download"),
    };
    let asset = asset().context("no release is built for this platform")?;
    let dir = tempfile::tempdir()?;
    let sums_path = dir.path().join("SHA256SUMS");
    download(&format!("{base}/SHA256SUMS"), &sums_path, 1 << 20)?;
    let sig_path = dir.path().join("SHA256SUMS.minisig");
    download(&format!("{base}/SHA256SUMS.minisig"), &sig_path, 1 << 16)?;
    let sums = std::fs::read(&sums_path)?;
    let release = verify_sums(public_key, &sums, &std::fs::read_to_string(&sig_path)?)?;
    if let Some(v) = version {
        if release != v.trim_start_matches('v') {
            bail!("asked for {v}, the signature is for {release}");
        }
    } else if !newer(&release, lockpick_engine::VERSION) {
        return Ok(None);
    }
    let want = expected_sha(&String::from_utf8_lossy(&sums), asset)
        .with_context(|| format!("SHA256SUMS has no entry for {asset}"))?;
    let archive = dir.path().join(asset);
    download(&format!("{base}/{asset}"), &archive, 200 << 20)?;
    let got = sha256_hex(&std::fs::read(&archive)?);
    if got != want {
        bail!("{asset} does not match SHA256SUMS (got {got}, want {want})");
    }
    let out = dir.path().join("unpacked");
    std::fs::create_dir(&out)?;
    let o = std::process::Command::new(tar())
        .arg("-xf")
        .arg(&archive)
        .arg("-C")
        .arg(&out)
        .stdin(std::process::Stdio::null())
        .output()
        .context("running tar")?;
    if !o.status.success() {
        bail!("could not unpack {asset}");
    }
    let name = if cfg!(windows) {
        "lockpick.exe"
    } else {
        "lockpick"
    };
    let exe = out.join(name);
    let meta = std::fs::symlink_metadata(&exe).with_context(|| format!("{asset} has no {name}"))?;
    if !meta.is_file() {
        bail!("{asset}: {name} is not a regular file");
    }
    Ok(Some(Verified {
        version: release,
        _dir: dir,
        exe,
    }))
}

/// Where the previous executable is moved on Windows.
fn aside(current: &Path) -> PathBuf {
    current.with_extension("old.exe")
}

/// Removes what an earlier update left aside (Windows).
pub fn clean_aside(current: &Path) {
    if cfg!(windows) {
        let _ = std::fs::remove_file(aside(current));
    }
}

/// Puts `new` in the place of `current`, atomically.
pub fn swap(new: &Path, current: &Path) -> Result<()> {
    let dir = current.parent().context("the executable has a folder")?;
    // Copy next to the target first, so the final step is a rename on the
    // same file system.
    let staged = tempfile::Builder::new()
        .prefix(".lockpick-update-")
        .tempfile_in(dir)
        .with_context(|| format!("cannot write to {}", dir.display()))?;
    std::fs::copy(new, staged.path())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(staged.path(), std::fs::Permissions::from_mode(0o755))?;
    }
    if cfg!(windows) {
        let old = aside(current);
        let _ = std::fs::remove_file(&old);
        std::fs::rename(current, &old).context("moving the running executable aside")?;
        if let Err(e) = staged.persist(current) {
            // Put the old one back: never leave no lockpick at all.
            let _ = std::fs::rename(&old, current);
            return Err(e.error).context("installing the new executable");
        }
    } else {
        staged
            .persist(current)
            .map_err(|e| e.error)
            .context("installing the new executable")?;
    }
    Ok(())
}

/// What `lockpick update` should do for a copy installed with `method`.
pub fn plan(method: Method) -> Result<(), &'static str> {
    match method.update_command() {
        Some(cmd) => Err(cmd),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> String {
        let p = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/update")
            .join(name);
        std::fs::read_to_string(p).unwrap()
    }

    #[test]
    fn the_built_in_key_is_the_release_key() {
        minisign_verify::PublicKey::from_base64(PUBLIC_KEY).expect("a minisign public key");
        // "Ed" + key id (little endian) + 32-byte Ed25519 key.
        assert_eq!(PUBLIC_KEY.len(), 56);
        assert!(PUBLIC_KEY.starts_with("RWTS5HlR6ekt"));
    }

    #[test]
    fn versions_compare() {
        assert!(newer("0.2.10", "0.2.9"));
        assert!(newer("v1.0.0", "0.9.9"));
        assert!(newer("0.3.0", "0.3.0-rc.1"));
        assert!(!newer("0.3.0-rc.1", "0.3.0"));
        assert!(!newer("0.2.0", "0.2.0"));
        assert!(!newer("0.1.9", "0.2.0"));
        assert!(valid_version("0.3.0-rc.1"));
        for bad in ["", "latest", "1.0/../x", "-1", "1.0 0"] {
            assert!(!valid_version(bad), "{bad}");
        }
    }

    #[test]
    fn a_signed_release_verifies() {
        let pk = fixture("test.pub");
        let sums = fixture("SHA256SUMS");
        let v = verify_sums(&pk, sums.as_bytes(), &fixture("SHA256SUMS.minisig")).unwrap();
        assert_eq!(v, "9.9.9");
        assert_eq!(
            expected_sha(&sums, "lockpick-x86_64-pc-windows-msvc.zip").as_deref(),
            Some("0000000000000000000000000000000000000000000000000000000000000000")
        );
        assert_eq!(expected_sha(&sums, "lockpick-other.zip"), None);
    }

    #[test]
    fn tampering_is_refused() {
        let pk = fixture("test.pub");
        let sums = fixture("SHA256SUMS");
        let sig = fixture("SHA256SUMS.minisig");
        // One changed checksum.
        let altered = sums.replacen('0', "1", 1);
        assert!(verify_sums(&pk, altered.as_bytes(), &sig).is_err());
        // A different key.
        let other = "RWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3";
        assert!(verify_sums(other, sums.as_bytes(), &sig).is_err());
        // A changed signed comment (a newer version claimed).
        let forged = sig.replace("lockpick v9.9.9", "lockpick v9.9.10");
        assert!(verify_sums(&pk, sums.as_bytes(), &forged).is_err());
        // Garbage.
        assert!(verify_sums(&pk, sums.as_bytes(), "not a signature").is_err());
    }

    #[test]
    fn an_old_signed_release_is_not_an_update() {
        let pk = fixture("test.pub");
        let sums = fixture("SHA256SUMS");
        let v = verify_sums(&pk, sums.as_bytes(), &fixture("SHA256SUMS.old.minisig")).unwrap();
        assert_eq!(v, "0.0.1");
        assert!(!newer(&v, lockpick_engine::VERSION));
    }

    #[test]
    fn swap_replaces_the_file_and_keeps_one_on_failure() {
        let tmp = tempfile::tempdir().unwrap();
        let name = if cfg!(windows) {
            "lockpick.exe"
        } else {
            "lockpick"
        };
        let current = tmp.path().join(name);
        std::fs::write(&current, "old").unwrap();
        let new = tmp.path().join("new");
        std::fs::write(&new, "new").unwrap();
        swap(&new, &current).unwrap();
        assert_eq!(std::fs::read_to_string(&current).unwrap(), "new");
        clean_aside(&current);
        let left: Vec<_> = std::fs::read_dir(tmp.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(left.len(), 2, "{left:?}");
        // A source that does not exist: the current file stays.
        assert!(swap(&tmp.path().join("missing"), &current).is_err());
        assert_eq!(std::fs::read_to_string(&current).unwrap(), "new");
    }

    /// Kept running by the next test, as the "lockpick in use".
    #[test]
    #[ignore]
    fn sleeper() {
        std::thread::sleep(std::time::Duration::from_secs(60));
    }

    #[test]
    fn swap_works_while_the_executable_runs() {
        let tmp = tempfile::tempdir().unwrap();
        let ext = std::env::consts::EXE_SUFFIX;
        let current = tmp.path().join(format!("lockpick{ext}"));
        std::fs::copy(std::env::current_exe().unwrap(), &current).unwrap();
        let mut running = std::process::Command::new(&current)
            .args(["update::tests::sleeper", "--ignored", "--exact", "--quiet"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        let new = tmp.path().join("new");
        std::fs::write(&new, "new").unwrap();
        let swapped = swap(&new, &current);
        let _ = running.kill();
        let _ = running.wait();
        swapped.unwrap();
        assert_eq!(std::fs::read_to_string(&current).unwrap(), "new");
        clean_aside(&current);
        assert!(!aside(&current).exists());
    }

    #[test]
    fn package_managers_keep_their_copies() {
        assert_eq!(plan(Method::Homebrew), Err("brew upgrade lockpick"));
        assert!(plan(Method::Script).is_ok());
    }

    #[test]
    fn this_platform_has_an_asset() {
        if cfg!(any(target_os = "linux", target_os = "macos", windows)) {
            assert!(asset().is_some());
        }
    }
}
