// SPDX-License-Identifier: AGPL-3.0-only
//! The last score of each folder, so the next scan can show what moved
//! ("Data 12 → 58", C1). Kept in the user's state folder, never inside the
//! project and never in CI; only the scores are kept: no paths (the file
//! name is a hash of the folder), no code, no findings.

use lockpick_engine::model::{Category, Scorecard};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Tenths per category id, and the overall score, from a previous scan.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Previous {
    pub overall: u32,
    pub tenths: BTreeMap<String, u32>,
}

impl Previous {
    pub fn tenths_of(&self, c: Category) -> Option<u32> {
        self.tenths.get(c.as_str()).copied()
    }
}

/// `LOCKPICK_STATE_DIR`, else the platform's per-user state folder.
pub fn state_dir(env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    if let Some(d) = env("LOCKPICK_STATE_DIR") {
        return Some(PathBuf::from(d));
    }
    let base = if cfg!(windows) {
        PathBuf::from(env("LOCALAPPDATA")?)
    } else if cfg!(target_os = "macos") {
        PathBuf::from(env("HOME")?).join("Library/Application Support")
    } else {
        env("XDG_STATE_HOME")
            .map(PathBuf::from)
            .or_else(|| env("HOME").map(|h| PathBuf::from(h).join(".local/state")))?
    };
    Some(base.join("lockpick"))
}

pub struct History {
    file: PathBuf,
}

impl History {
    /// `None` in CI or when `LOCKPICK_NO_HISTORY` is set: nothing is kept.
    pub fn open(root: &Path, env: &dyn Fn(&str) -> Option<String>) -> Option<History> {
        if env("CI").is_some() || env("LOCKPICK_NO_HISTORY").is_some() {
            return None;
        }
        let canonical = std::fs::canonicalize(root).ok()?;
        let digest = Sha256::digest(canonical.to_string_lossy().as_bytes());
        let name: String = digest[..12].iter().map(|b| format!("{b:02x}")).collect();
        Some(History {
            file: state_dir(env)?.join("scores").join(format!("{name}.json")),
        })
    }

    pub fn previous(&self) -> Option<Previous> {
        let text = std::fs::read_to_string(&self.file).ok()?;
        let v: Value = serde_json::from_str(&text).ok()?;
        Some(Previous {
            overall: u32::try_from(v["overall"].as_u64()?).ok()?,
            tenths: v["tenths"]
                .as_object()?
                .iter()
                .filter_map(|(k, v)| Some((k.clone(), u32::try_from(v.as_u64()?).ok()?)))
                .collect(),
        })
    }

    /// Best effort: a read-only home must not fail a scan.
    pub fn record(&self, card: &Scorecard) {
        let Some(overall) = card.overall else {
            return;
        };
        let tenths: BTreeMap<&str, u32> = card
            .categories
            .iter()
            .map(|c| (c.category.as_str(), c.tenths))
            .collect();
        let doc = json!({ "v": 1, "overall": overall, "tenths": tenths });
        let Some(dir) = self.file.parent() else {
            return;
        };
        if std::fs::create_dir_all(dir).is_err() {
            return;
        }
        let tmp = self.file.with_extension("json.tmp");
        if std::fs::write(&tmp, doc.to_string()).is_ok()
            && std::fs::rename(&tmp, &self.file).is_err()
        {
            let _ = std::fs::remove_file(&tmp);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lockpick_engine::model::CategoryScore;

    #[test]
    fn round_trip_and_ci_keeps_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let s = state.to_string_lossy().into_owned();
        let env = move |k: &str| (k == "LOCKPICK_STATE_DIR").then(|| s.clone());
        let h = History::open(tmp.path(), &env).unwrap();
        assert_eq!(h.previous(), None);
        let card = Scorecard {
            overall: Some(41),
            grade: Some("D"),
            categories: vec![CategoryScore {
                category: Category::Data,
                score: 12,
                tenths: 121,
                grade: "F",
                findings: 3,
                worst: None,
            }],
        };
        h.record(&card);
        let p = h.previous().unwrap();
        assert_eq!(p.overall, 41);
        assert_eq!(p.tenths_of(Category::Data), Some(121));
        assert_eq!(p.tenths_of(Category::Secrets), None);
        // The file name says nothing about the folder.
        let name = std::fs::read_dir(state.join("scores"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap();
        assert!(!name.file_name().to_string_lossy().contains("tmp"));

        let ci = |k: &str| (k == "CI").then(|| "true".to_string());
        assert!(History::open(tmp.path(), &ci).is_none());
    }
}
