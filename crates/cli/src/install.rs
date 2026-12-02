// SPDX-License-Identifier: AGPL-3.0-only
//! How this `lockpick` was installed, from where its executable lives, and
//! the other copies on the PATH (C9, C10).

use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Npm,
    Homebrew,
    Cargo,
    Winget,
    Scoop,
    /// The install script (`install.sh`, `install.ps1`): updated in place.
    Script,
    /// A build from source or a copy somewhere else.
    Unknown,
}

impl Method {
    pub fn name(self) -> &'static str {
        match self {
            Method::Npm => "npm",
            Method::Homebrew => "Homebrew",
            Method::Cargo => "cargo",
            Method::Winget => "winget",
            Method::Scoop => "Scoop",
            Method::Script => "install script",
            Method::Unknown => "unknown",
        }
    }

    /// The command that updates a copy a package manager owns.
    pub fn update_command(self) -> Option<&'static str> {
        match self {
            Method::Npm => Some("npm install -g @lockpickhq/cli@latest"),
            Method::Homebrew => Some("brew upgrade lockpick"),
            Method::Cargo => Some("cargo install lockpick-cli --locked"),
            Method::Winget => Some("winget upgrade LockpickHQ.Lockpick"),
            Method::Scoop => Some("scoop update lockpick"),
            Method::Script | Method::Unknown => None,
        }
    }
}

/// The install method of the executable at `exe`. `script_dir` is where the
/// install script puts it (see [`script_dir`]).
pub fn method(exe: &Path, script_dir: Option<&Path>) -> Method {
    let s = exe.to_string_lossy().replace('\\', "/").to_lowercase();
    if s.contains("/node_modules/") {
        Method::Npm
    } else if s.contains("/cellar/") || s.contains("/homebrew/") || s.contains("/linuxbrew/") {
        Method::Homebrew
    } else if s.contains("/.cargo/bin/") {
        Method::Cargo
    } else if s.contains("/winget/") {
        Method::Winget
    } else if s.contains("/scoop/") {
        Method::Scoop
    } else if script_dir.is_some_and(|d| exe.parent() == Some(d))
        || s.contains("/appdata/local/lockpick/bin/")
    {
        Method::Script
    } else {
        Method::Unknown
    }
}

/// Where the install script puts the binary: `LOCKPICK_INSTALL_DIR`, else
/// `~/.local/bin`, or `%LOCALAPPDATA%\lockpick\bin` on Windows.
pub fn script_dir(env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    if let Some(d) = env("LOCKPICK_INSTALL_DIR") {
        return Some(PathBuf::from(d));
    }
    if cfg!(windows) {
        return Some(
            PathBuf::from(env("LOCALAPPDATA")?)
                .join("lockpick")
                .join("bin"),
        );
    }
    Some(PathBuf::from(env("HOME")?).join(".local").join("bin"))
}

/// Every distinct `lockpick` executable on the PATH, in PATH order (the
/// first one is what a shell runs). npm's `.cmd` shims count.
pub fn on_path(path_var: Option<&std::ffi::OsStr>) -> Vec<PathBuf> {
    let names: &[&str] = if cfg!(windows) {
        &["lockpick.exe", "lockpick.cmd"]
    } else {
        &["lockpick"]
    };
    let mut seen: Vec<PathBuf> = Vec::new();
    let mut found = Vec::new();
    for dir in std::env::split_paths(path_var.unwrap_or_default()) {
        for n in names {
            let p = dir.join(n);
            if !p.is_file() {
                continue;
            }
            let real = std::fs::canonicalize(&p).unwrap_or_else(|_| p.clone());
            if !seen.contains(&real) {
                seen.push(real);
                found.push(p);
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn methods_from_paths() {
        let m = |p: &str| method(Path::new(p), Some(Path::new("/home/a/.local/bin")));
        assert_eq!(
            m("/usr/lib/node_modules/@lockpickhq/cli-linux-x64/bin/lockpick"),
            Method::Npm
        );
        assert_eq!(
            m(
                r"C:\Users\a\AppData\Roaming\npm\node_modules\@lockpickhq\cli-win32-x64\lockpick.exe"
            ),
            Method::Npm
        );
        assert_eq!(
            m("/opt/homebrew/Cellar/lockpick/0.2.0/bin/lockpick"),
            Method::Homebrew
        );
        assert_eq!(m("/home/a/.cargo/bin/lockpick"), Method::Cargo);
        assert_eq!(
            m(r"C:\Users\a\AppData\Local\Microsoft\WinGet\Packages\Lockpick\lockpick.exe"),
            Method::Winget
        );
        assert_eq!(m("/home/a/.local/bin/lockpick"), Method::Script);
        assert_eq!(
            m(r"C:\Users\a\AppData\Local\lockpick\bin\lockpick.exe"),
            Method::Script
        );
        assert_eq!(
            m("/home/a/src/lockpick/target/release/lockpick"),
            Method::Unknown
        );
        assert!(Method::Script.update_command().is_none());
        assert!(Method::Npm
            .update_command()
            .unwrap()
            .contains("@lockpickhq/cli"));
    }

    #[test]
    fn finds_each_copy_once() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        let name = if cfg!(windows) {
            "lockpick.exe"
        } else {
            "lockpick"
        };
        std::fs::write(a.path().join(name), "x").unwrap();
        std::fs::write(b.path().join(name), "y").unwrap();
        let path = std::env::join_paths([a.path(), b.path(), a.path()]).unwrap();
        let found = on_path(Some(&path));
        assert_eq!(found, [a.path().join(name), b.path().join(name)]);
    }
}
