// SPDX-License-Identifier: AGPL-3.0-only
//! Opens a page in the system browser. Callers pass fixed URLs of their
//! own (a provider's key page, GitHub's device page): the page never names
//! a URL, so nothing it says can make the app open anything else.

use anyhow::{bail, Result};

pub fn open(url: &str) -> Result<()> {
    let ok = tauri::Url::parse(url).is_ok_and(|u| u.scheme() == "https" && u.host_str().is_some());
    if !ok {
        bail!("not an https URL");
    }
    #[cfg(target_os = "windows")]
    let r = std::process::Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", url])
        .spawn();
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(url).spawn();
    r?;
    Ok(())
}
