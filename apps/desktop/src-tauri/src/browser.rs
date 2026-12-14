// SPDX-License-Identifier: AGPL-3.0-only
//! Opens a page in the system browser. Callers pass fixed URLs of their
//! own (a provider's key page, GitHub's device page): the page never names
//! a URL, so nothing it says can make the app open anything else.
//!
//! The opener is run by its absolute path (S6): a `rundll32.exe`,
//! `open` or `xdg-open` dropped in the working folder or early in `PATH`
//! is never the one that runs.

use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};

pub fn open(url: &str) -> Result<()> {
    let ok = tauri::Url::parse(url).is_ok_and(|u| u.scheme() == "https" && u.host_str().is_some());
    if !ok {
        bail!("not an https URL");
    }
    let opener = opener().context("no program to open the browser with")?;
    let mut cmd = std::process::Command::new(&opener);
    if cfg!(windows) {
        cmd.arg("url.dll,FileProtocolHandler");
    }
    cmd.arg(url).spawn()?;
    Ok(())
}

/// The system's own opener, by absolute path.
fn opener() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        // `SystemRoot` is set by Windows for every process; only an
        // absolute path is taken.
        let root = std::env::var_os("SystemRoot")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        first_file(&[root.join("System32").join("rundll32.exe")])
    }
    #[cfg(target_os = "macos")]
    {
        first_file(&[PathBuf::from("/usr/bin/open")])
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        first_file(&[
            PathBuf::from("/usr/bin/xdg-open"),
            PathBuf::from("/usr/local/bin/xdg-open"),
            PathBuf::from("/bin/xdg-open"),
        ])
    }
}

fn first_file(candidates: &[PathBuf]) -> Option<PathBuf> {
    candidates
        .iter()
        .find(|p| p.is_absolute() && Path::new(p).is_file())
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_https_urls() {
        assert!(open("http://example.com").is_err());
        assert!(open("file:///etc/passwd").is_err());
        assert!(open("javascript:alert(1)").is_err());
    }

    #[test]
    fn the_opener_is_an_absolute_path() {
        // CI machines have one; a minimal container may not.
        if let Some(p) = opener() {
            assert!(p.is_absolute(), "{}", p.display());
            let name = p.file_name().unwrap().to_string_lossy().to_lowercase();
            assert!(
                ["rundll32.exe", "open", "xdg-open"].contains(&name.as_str()),
                "{name}"
            );
        }
        assert_eq!(first_file(&[PathBuf::from("relative/xdg-open")]), None);
    }
}
