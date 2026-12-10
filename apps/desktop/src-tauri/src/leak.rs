// SPDX-License-Identifier: AGPL-3.0-only
//! Leaked key assistant (DK10): for a secret the scan found, which provider
//! it belongs to and how to rotate it there (`leak/providers.json`, also read
//! by the page), and whether the leaked value is still in the project's files
//! and in its git history.
//!
//! The value is read here from the file the finding points at and never
//! leaves Rust: the page gets file names and counts. The history is read from
//! the project's own `.git` with gix, read only: no git process, no hooks, no
//! config from outside the repository, no network.

use anyhow::Result;
use lockpick_engine::{safe_fs, Finding};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Mutex, OnceLock};

#[derive(Debug, Deserialize)]
pub struct Provider {
    pub id: String,
    pub name: String,
    pub url: String,
    /// Words of a variable name that say it is this provider's key.
    vars: Vec<String>,
    /// How this provider's keys start.
    prefixes: Vec<String>,
    // `steps` (the text, pt and en) is the page's: Rust never shows it.
}

#[derive(Deserialize)]
struct Table {
    providers: Vec<Provider>,
}

pub fn providers() -> &'static [Provider] {
    static P: OnceLock<Vec<Provider>> = OnceLock::new();
    P.get_or_init(|| {
        serde_json::from_str::<Table>(include_str!("leak/providers.json"))
            .expect("leak/providers.json")
            .providers
    })
}

fn by_id(id: &str) -> Option<&'static Provider> {
    providers().iter().find(|p| p.id == id)
}

/// Rules whose findings are a secret someone may already have copied.
pub fn is_leak(rule_id: &str) -> bool {
    matches!(
        rule_id,
        "LP-SEC-001"
            | "LP-SEC-002"
            | "LP-SEC-003"
            | "LP-SEC-004"
            | "LP-SEC-005"
            | "LP-SEC-006"
            | "LP-SEC-007"
            | "LP-SEC-009"
            | "LP-SEC-010"
            | "LP-AI-002"
    )
}

/// The variable names a finding is about, if any.
fn vars(f: &Finding) -> Vec<&str> {
    let mut v: Vec<&str> = ["var", "env_name"]
        .iter()
        .filter_map(|k| f.meta.get(*k).map(String::as_str))
        .collect();
    if let Some(list) = f.meta.get("vars") {
        v.extend(list.split([',', ' ']).filter(|s| !s.is_empty()));
    }
    v
}

/// The provider of a leaked secret: by rule, then by the variable's name,
/// then by how the value starts (when it is known).
pub fn provider_for(f: &Finding, value: Option<&str>) -> Option<&'static Provider> {
    let fixed = match f.rule_id.as_str() {
        "LP-SEC-001" => Some("supabase"),
        "LP-SEC-002" | "LP-SEC-003" => Some("stripe"),
        "LP-SEC-004" => Some("openai"),
        "LP-SEC-006" => Some("google"),
        "LP-SEC-007" => Some("aws"),
        _ => None,
    };
    if let Some(p) = fixed.and_then(by_id) {
        return Some(p);
    }
    if let Some(name) = f.meta.get("provider") {
        let name = name.to_ascii_lowercase();
        if let Some(p) = providers()
            .iter()
            .find(|p| name.contains(&p.id) || name.contains(&p.name.to_ascii_lowercase()))
        {
            return Some(p);
        }
    }
    for var in vars(f) {
        let up = var.to_ascii_uppercase();
        if let Some(p) = providers()
            .iter()
            .find(|p| p.vars.iter().any(|w| up.contains(w.as_str())))
        {
            return Some(p);
        }
    }
    let value = value?;
    // The longest prefix wins: `sk-ant-` is Anthropic, `sk-` OpenAI.
    providers()
        .iter()
        .flat_map(|p| p.prefixes.iter().map(move |x| (p, x)))
        .filter(|(_, x)| value.starts_with(x.as_str()))
        .max_by_key(|(_, x)| x.len())
        .map(|(p, _)| p)
}

/// The leaked value, read from the file the finding points at: the span the
/// secret rule matched, or the value assigned to its variable on that line.
pub fn value_of(root: &Path, f: &Finding) -> Option<String> {
    let text = safe_fs::read(root, &f.file).ok()??;
    let span =
        ["secret_start", "secret_end"].map(|k| f.meta.get(k).and_then(|s| s.parse::<usize>().ok()));
    if let [Some(s), Some(e)] = span {
        return text.get(s..e).map(str::to_string).filter(|v| v.len() >= 8);
    }
    let line = text.lines().nth(f.line.checked_sub(1)?)?;
    for var in vars(f) {
        let Some(rest) = line
            .trim_start()
            .strip_prefix("export ")
            .unwrap_or(line.trim_start())
            .strip_prefix(var)
        else {
            continue;
        };
        let Some(rest) = rest.trim_start().strip_prefix(['=', ':']) else {
            continue;
        };
        let v = rest.trim().trim_matches(['"', '\'', '`', ',', ';']).trim();
        if v.len() >= 8 {
            return Some(v.to_string());
        }
    }
    None
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct History {
    /// Commits (reachable from a branch or tag) whose files hold the value.
    pub commits: usize,
    /// Stored file versions that hold it, reachable or not.
    pub blobs: usize,
    /// The walk stopped at [`MAX_COMMITS`]: there may be more.
    pub truncated: bool,
}

#[derive(Debug, Serialize)]
pub struct LeakCheck {
    pub provider: Option<String>,
    /// False when the value could not be read (the finding is gone and was
    /// not checked before in this session): nothing else is known then.
    pub known: bool,
    /// Files of the project that still hold the value.
    pub files: Vec<String>,
    /// `None` when the folder has no `.git` of its own to read.
    pub history: Option<History>,
}

const MAX_FILES: usize = 100_000;
const MAX_FILE_BYTES: u64 = 4 << 20;
pub const MAX_COMMITS: usize = 20_000;
/// `.lockpick` holds the fix backups: local, git-ignored copies of the files
/// before the fix, which would keep the key "in the files" forever.
const SKIP_DIRS: [&str; 3] = [".git", "node_modules", ".lockpick"];

/// Files under `root` holding `value`: every file, also hidden and ignored
/// ones (a key in `.env.local` or in a build is still there), but no
/// dependency folder and no symlink.
fn files_with(root: &Path, value: &[u8]) -> Vec<String> {
    let finder = memchr::memmem::Finder::new(value);
    let mut out = Vec::new();
    let walk = ignore::WalkBuilder::new(root)
        .standard_filters(false)
        .follow_links(false)
        .filter_entry(|e| {
            !(e.depth() > 0
                && e.file_type().is_some_and(|t| t.is_dir())
                && SKIP_DIRS.iter().any(|d| e.file_name() == *d))
        })
        .build();
    for e in walk.flatten().take(MAX_FILES) {
        if !e.file_type().is_some_and(|t| t.is_file()) {
            continue;
        }
        if e.metadata()
            .map(|m| m.len() > MAX_FILE_BYTES)
            .unwrap_or(true)
        {
            continue;
        }
        let Ok(bytes) = std::fs::read(e.path()) else {
            continue;
        };
        if finder.find(&bytes).is_some() {
            if let Ok(rel) = e.path().strip_prefix(root) {
                out.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    out.sort();
    out
}

/// Whether the history in `root/.git` holds `value`. Only a real `.git`
/// folder inside the project is read: a `.git` file pointing elsewhere, a
/// symlink or borrowed object stores (alternates) are not followed.
fn history_with(root: &Path, value: &[u8]) -> Result<Option<History>> {
    let git = root.join(".git");
    match std::fs::symlink_metadata(&git) {
        Ok(m) if m.is_dir() => {}
        _ => return Ok(None),
    }
    if git.join("objects/info/alternates").exists() {
        return Ok(None);
    }
    let repo = gix::open_opts(&git, gix::open::Options::isolated())?;
    let finder = memchr::memmem::Finder::new(value);
    let mut hits = HashSet::new();
    for id in repo.objects.iter()?.flatten() {
        // The header says the kind and size without inflating the object:
        // trees, commits and huge blobs are never read.
        let Ok(head) = repo.find_header(id) else {
            continue;
        };
        if head.kind() != gix::object::Kind::Blob || head.size() > MAX_FILE_BYTES {
            continue;
        }
        let Ok(obj) = repo.find_object(id) else {
            continue;
        };
        if finder.find(&obj.data).is_some() {
            hits.insert(id);
        }
    }
    let mut h = History {
        commits: 0,
        blobs: hits.len(),
        truncated: false,
    };
    if hits.is_empty() {
        return Ok(Some(h));
    }
    let tips: Vec<gix::ObjectId> = repo
        .references()?
        .all()?
        .flatten()
        .filter_map(|mut r| r.peel_to_id().ok().map(|id| id.detach()))
        .collect();
    let mut trees: HashMap<gix::ObjectId, bool> = HashMap::new();
    for (n, info) in repo.rev_walk(tips).all()?.flatten().enumerate() {
        if n >= MAX_COMMITS {
            h.truncated = true;
            break;
        }
        let Ok(commit) = info.object() else { continue };
        let Ok(tree) = commit.tree() else { continue };
        let tid = tree.id;
        let has = *trees.entry(tid).or_insert_with(|| {
            let mut rec = gix::traverse::tree::Recorder::default();
            tree.traverse().breadthfirst(&mut rec).is_ok()
                && rec.records.iter().any(|e| hits.contains(&e.oid))
        });
        if has {
            h.commits += 1;
        }
    }
    Ok(Some(h))
}

/// Values read in this session, by fingerprint, so a check after the key was
/// removed from the files still knows what to look for. Memory only.
#[derive(Default)]
pub struct Seen(Mutex<HashMap<String, String>>);

pub fn check(
    root: &Path,
    seen: &Seen,
    f: Option<&Finding>,
    fingerprint: &str,
) -> Result<LeakCheck> {
    let read = f.and_then(|f| value_of(root, f));
    let mut map = seen.0.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(v) = &read {
        map.insert(fingerprint.to_string(), v.clone());
    }
    let value = read.or_else(|| map.get(fingerprint).cloned());
    drop(map);
    let provider = f
        .and_then(|f| provider_for(f, value.as_deref()))
        .map(|p| p.id.clone());
    let Some(value) = value else {
        return Ok(LeakCheck {
            provider,
            known: false,
            files: vec![],
            history: None,
        });
    };
    Ok(LeakCheck {
        provider,
        known: true,
        files: files_with(root, value.as_bytes()),
        history: history_with(root, value.as_bytes())?,
    })
}

/// Opens the provider's page in the system browser. Only the URLs of
/// `providers.json` are ever opened: the page names a provider, not a URL.
pub fn open(id: &str) -> Result<()> {
    let Some(p) = by_id(id) else {
        anyhow::bail!("unknown provider");
    };
    let url = p.url.as_str();
    debug_assert!(url.starts_with("https://"));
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn ten_providers_with_steps_in_both_languages() {
        #[derive(Deserialize)]
        struct Steps {
            steps: Vec<lockpick_engine::L>,
        }
        #[derive(Deserialize)]
        struct Texts {
            providers: Vec<Steps>,
        }
        let texts: Texts = serde_json::from_str(include_str!("leak/providers.json")).unwrap();
        let p = providers();
        assert_eq!(p.len(), 10);
        let mut ids = HashSet::new();
        for (x, t) in p.iter().zip(&texts.providers) {
            assert!(ids.insert(&x.id), "{} twice", x.id);
            assert!(x.url.starts_with("https://"), "{}", x.id);
            assert!(t.steps.len() >= 3, "{}", x.id);
            for s in &t.steps {
                assert!(
                    !s.en.trim().is_empty() && !s.pt.trim().is_empty(),
                    "{}",
                    x.id
                );
            }
            assert!(!x.vars.is_empty() && !x.prefixes.is_empty(), "{}", x.id);
        }
    }

    fn finding(rule: &str, meta: &[(&str, &str)]) -> Finding {
        Finding {
            rule_id: rule.into(),
            severity: lockpick_engine::Severity::Critical,
            file: ".env".into(),
            line: 1,
            column: 1,
            snippet: vec![],
            message: None,
            evidence: None,
            client_exposed: false,
            confidence: Default::default(),
            why: Vec::new(),
            fingerprint: "fp".into(),
            meta: meta
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        }
    }

    #[test]
    fn provider_by_rule_variable_and_value() {
        let id = |f: &Finding, v: Option<&str>| provider_for(f, v).map(|p| p.id.as_str());
        assert_eq!(id(&finding("LP-SEC-002", &[]), None), Some("stripe"));
        assert_eq!(
            id(
                &finding("LP-SEC-009", &[("var", "NEXT_PUBLIC_RESEND_API_KEY")]),
                None
            ),
            Some("resend")
        );
        assert_eq!(
            id(&finding("LP-SEC-009", &[("var", "VITE_ASAAS_KEY")]), None),
            Some("asaas")
        );
        assert_eq!(
            id(&finding("LP-SEC-005", &[]), Some("sk-ant-api03-xxxxxxxx")),
            Some("anthropic")
        );
        assert_eq!(
            id(&finding("LP-SEC-005", &[]), Some("sk-proj-xxxxxxxx")),
            Some("openai")
        );
        assert_eq!(
            id(&finding("LP-SEC-010", &[("vars", "MP_ACCESS_TOKEN")]), None),
            Some("mercadopago")
        );
        assert_eq!(id(&finding("LP-SEC-005", &[]), Some("gsk_unknown")), None);
    }

    fn git(dir: &Path, args: &[&str]) {
        let ok = Command::new("git")
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(args)
            .current_dir(dir)
            .output()
            .expect("git")
            .status
            .success();
        assert!(ok, "git {args:?}");
    }

    /// DK10: a key removed from the files but still in an old commit is
    /// found in the history, and only there.
    #[test]
    fn key_still_in_history() {
        if Command::new("git").arg("--version").output().is_err() {
            return; // no git to build the test repository with
        }
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        // Split so the repository holds no string that looks like a live key.
        let key = concat!("sk_", "live_51HxTestTestTestTestTestTestTest");
        std::fs::write(root.join(".env"), format!("STRIPE_SECRET_KEY={key}\n")).unwrap();
        std::fs::write(root.join("app.ts"), "export {};\n").unwrap();
        git(root, &["init", "-q"]);
        git(root, &["add", "-A"]);
        git(root, &["commit", "-q", "-m", "one"]);
        let f = finding(
            "LP-SEC-002",
            &[
                ("secret_start", "18"),
                ("secret_end", &(18 + key.len()).to_string()),
            ],
        );
        let seen = Seen::default();
        let c = check(root, &seen, Some(&f), "fp").unwrap();
        assert!(c.known);
        assert_eq!(c.provider.as_deref(), Some("stripe"));
        assert_eq!(c.files, [".env"]);
        assert_eq!(
            c.history,
            Some(History {
                commits: 1,
                blobs: 1,
                truncated: false
            })
        );

        // Rotated and removed: gone from the files, still in the history.
        std::fs::write(root.join(".env"), "STRIPE_SECRET_KEY=\n").unwrap();
        git(root, &["commit", "-q", "-am", "two"]);
        let c = check(root, &seen, None, "fp").unwrap();
        assert!(c.known && c.files.is_empty());
        assert_eq!(c.history.map(|h| h.commits), Some(1));

        // Nothing read before: nothing known.
        assert!(!check(root, &Seen::default(), None, "other").unwrap().known);
    }

    #[test]
    fn a_git_file_pointing_elsewhere_is_not_followed() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join(".git"), "gitdir: /somewhere/else\n").unwrap();
        assert_eq!(history_with(tmp.path(), b"whatever-value").unwrap(), None);
    }
}
