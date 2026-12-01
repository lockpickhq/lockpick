// SPDX-License-Identifier: AGPL-3.0-only
//! The folder the user asked for: is it there, is it a folder, may we read
//! it (C12), and when it holds no project, is there one just below (C13)?

use crate::errors::CliError;
use anyhow::Result;
use std::io::ErrorKind;
use std::path::Path;

/// Fails with a coded error when `path` is not a readable folder, before the
/// engine runs, so the message never carries the OS's own text.
pub fn check(path: &Path) -> Result<()> {
    check_folder(path).map_err(|e| anyhow::Error::new(*e))
}

fn check_folder(path: &Path) -> Result<(), Box<CliError>> {
    match std::fs::metadata(path) {
        Ok(m) if m.is_dir() => match std::fs::read_dir(path) {
            Ok(_) => Ok(()),
            Err(e) if e.kind() == ErrorKind::PermissionDenied => {
                Err(Box::new(CliError::no_permission(path, e.raw_os_error())))
            }
            Err(e) => Err(Box::new(CliError::unexpected(format!(
                "listing the folder ({:?}, os error {})",
                e.kind(),
                e.raw_os_error().unwrap_or(0)
            )))),
        },
        Ok(_) => Err(Box::new(CliError::not_a_folder(path))),
        Err(e) if e.kind() == ErrorKind::NotFound => {
            Err(Box::new(CliError::folder_not_found(path)))
        }
        Err(e) if e.kind() == ErrorKind::PermissionDenied => {
            Err(Box::new(CliError::no_permission(path, e.raw_os_error())))
        }
        Err(e) => Err(Box::new(CliError::unexpected(format!(
            "reading the folder ({:?}, os error {})",
            e.kind(),
            e.raw_os_error().unwrap_or(0)
        )))),
    }
}

/// Files that make a folder an app project, for the hint only (the engine
/// decides what is a project).
const MARKERS: &[&str] = &[
    "package.json",
    "deno.json",
    "firebase.json",
    "supabase",
    "pyproject.toml",
    "requirements.txt",
];

/// When `path` has nothing to scan, the folder of the app it sits in, if
/// any: someone ran `lockpick scan` from `public/` or `assets/`. Looks up
/// to 3 levels up; returns what to type after `lockpick scan`.
pub fn project_above(path: &Path) -> Option<String> {
    let start = std::fs::canonicalize(path).ok()?;
    for (up, dir) in start.ancestors().enumerate().skip(1).take(3) {
        if MARKERS.iter().any(|m| dir.join(m).exists()) {
            if path == Path::new(".") {
                return Some(vec![".."; up].join("/"));
            }
            let shown = dir.display().to_string();
            return Some(shown.strip_prefix(r"\\?\").unwrap_or(&shown).to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_app_a_subfolder_belongs_to() {
        let tmp = tempfile::tempdir().unwrap();
        let assets = tmp.path().join("my-app/public/assets");
        std::fs::create_dir_all(&assets).unwrap();
        assert_eq!(project_above(&assets), None);
        std::fs::write(tmp.path().join("my-app/package.json"), "{}").unwrap();
        let found = project_above(&assets).unwrap();
        assert!(found.ends_with("my-app"), "{found}");
        assert!(!found.starts_with(r"\\?\"), "{found}");
    }

    #[test]
    fn coded_errors_for_bad_paths() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(check(tmp.path()).is_ok());
        assert_eq!(
            check_folder(&tmp.path().join("nope")).unwrap_err().code,
            "LP-E001"
        );
        let file = tmp.path().join("a.txt");
        std::fs::write(&file, "x").unwrap();
        assert_eq!(check_folder(&file).unwrap_err().code, "LP-E002");
    }
}
