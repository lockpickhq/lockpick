// SPDX-License-Identifier: AGPL-3.0-only
//! Loads a project folder: walks it, reads text files and classifies each
//! one (env file, build output, browser code, ...). Nothing leaves the machine.

use crate::lang::Grammar;
use anyhow::{Context, Result};
use ignore::WalkBuilder;
use rayon::prelude::*;
use regex::Regex;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

const MAX_FILE_BYTES: u64 = 4 * 1024 * 1024;

/// Folders never worth scanning.
const SKIP_DIRS: &[&str] = &[
    "node_modules",
    ".git",
    "target",
    ".vercel",
    ".netlify",
    ".turbo",
    ".cache",
    "coverage",
    ".venv",
    "venv",
    "__pycache__",
    "bower_components",
    ".pnpm-store",
    ".yarn",
];

const BINARY_EXTS: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "webp", "avif", "ico", "bmp", "tiff", "svgz", "woff", "woff2",
    "ttf", "otf", "eot", "mp3", "mp4", "webm", "mov", "wav", "ogg", "zip", "gz", "tgz", "br",
    "zst", "7z", "rar", "pdf", "wasm", "exe", "dll", "so", "dylib", "bin", "lockb", "sqlite", "db",
    "pack", "idx", "node", "jar", "class", "pyc",
];

/// Folders whose content is served as-is to browsers.
pub const SERVED_DIRS: &[&str] = &["public", "static", "dist", "out", "build", "www"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    /// `.env`, `.env.local`, ...
    Env,
    /// `.env.example`, `.env.sample`, ...
    EnvExample,
    Code,
    Sql,
    Other,
}

#[derive(Debug)]
pub struct SourceFile {
    /// Relative path with `/` separators.
    pub rel: String,
    pub content: String,
    pub kind: FileKind,
    pub grammar: Option<Grammar>,
    /// Generated build output (dist/, .next/static/, ...).
    pub in_bundle: bool,
    /// Ships to the browser (build output, "use client", Vite `src/`).
    pub client: bool,
    /// Tracked by git, or not ignored by `.gitignore` (so it gets committed).
    pub committed: bool,
    line_starts: Vec<usize>,
}

impl SourceFile {
    pub fn new(rel: String, content: String, committed: bool, vite_roots: &[String]) -> Self {
        let name = rel.rsplit('/').next().unwrap_or(&rel).to_string();
        let kind = classify(&name);
        let grammar = Grammar::for_path(&rel);
        let in_bundle = is_bundle_path(&rel);
        let client = in_bundle
            || is_served_static(&rel)
            || (grammar.is_some_and(|g| g != Grammar::Sql)
                && (has_use_client(&content) || in_vite_src(&rel, vite_roots)));
        let mut line_starts = vec![0];
        line_starts.extend(content.match_indices('\n').map(|(i, _)| i + 1));
        SourceFile {
            rel,
            content,
            kind,
            grammar,
            in_bundle,
            client,
            committed,
            line_starts,
        }
    }

    pub fn name(&self) -> &str {
        self.rel.rsplit('/').next().unwrap_or(&self.rel)
    }

    /// 1-based (line, column) of a byte offset.
    pub fn position(&self, byte: usize) -> (usize, usize) {
        let line = match self.line_starts.binary_search(&byte) {
            Ok(i) => i,
            Err(i) => i - 1,
        };
        let start = self.line_starts[line];
        let col = self.content[start..byte.min(self.content.len())]
            .chars()
            .count();
        (line + 1, col + 1)
    }

    /// Text of a 1-based line, without the newline.
    pub fn line_text(&self, line: usize) -> &str {
        if line == 0 || line > self.line_starts.len() {
            return "";
        }
        let start = self.line_starts[line - 1];
        let end = self
            .line_starts
            .get(line)
            .map(|e| e - 1)
            .unwrap_or(self.content.len());
        self.content[start..end.max(start)].trim_end_matches('\r')
    }

    pub fn line_count(&self) -> usize {
        self.line_starts.len()
    }

    /// Byte offset where a 1-based line starts.
    pub fn line_start(&self, line: usize) -> usize {
        self.line_starts[(line.max(1) - 1).min(self.line_starts.len() - 1)]
    }
}

fn classify(name: &str) -> FileKind {
    let lower = name.to_ascii_lowercase();
    if lower == ".env" || lower.starts_with(".env.") {
        let example = [
            "example", "sample", "template", "dist", "defaults", "schema", "tpl",
        ];
        if example.iter().any(|e| lower.ends_with(e)) {
            FileKind::EnvExample
        } else {
            FileKind::Env
        }
    } else if lower.ends_with(".sql") {
        FileKind::Sql
    } else if Grammar::for_path(&lower).is_some() {
        FileKind::Code
    } else {
        FileKind::Other
    }
}

/// Build output that is generated from source and shipped to browsers.
pub fn is_bundle_path(rel: &str) -> bool {
    let parts: Vec<&str> = rel.split('/').collect();
    parts
        .windows(2)
        .any(|w| w[0] == ".next" && w[1] == "static")
        || parts
            .windows(2)
            .any(|w| w[0] == ".output" && w[1] == "public")
        || parts[..parts.len().saturating_sub(1)]
            .iter()
            .any(|p| matches!(*p, "dist" | "build" | "out"))
}

fn is_served_static(rel: &str) -> bool {
    let parts: Vec<&str> = rel.split('/').collect();
    parts[..parts.len().saturating_sub(1)]
        .iter()
        .any(|p| matches!(*p, "public" | "static" | "www"))
}

fn has_use_client(content: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"^\s*(?:(?://[^\n]*\n|/\*(?s:.*?)\*/)\s*)*["']use client["']"#).unwrap()
    })
    .is_match(content)
}

fn in_vite_src(rel: &str, vite_roots: &[String]) -> bool {
    vite_roots.iter().any(|root| {
        let prefix = if root.is_empty() {
            "src/".to_string()
        } else {
            format!("{root}/src/")
        };
        rel.starts_with(&prefix) && !rel.contains("/server/") && !rel.contains("/api/")
    })
}

pub struct Project {
    pub root: PathBuf,
    pub files: Vec<SourceFile>,
    /// Served folders (public/, dist/, ...) that contain a `.git` folder.
    pub served_git_dirs: Vec<String>,
}

#[derive(Debug, Default, Clone)]
pub struct LoadOptions {
    /// Replaces or adds file contents (relative path -> content). Used to
    /// verify fixes before writing them to disk.
    pub overlay: BTreeMap<String, String>,
    /// Ask `git ls-files` which files are tracked (local, read-only).
    pub use_git: bool,
}

fn rel_of(root: &Path, p: &Path) -> Option<String> {
    let r = p.strip_prefix(root).ok()?;
    let s = r
        .components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/");
    (!s.is_empty()).then_some(s)
}

fn walk(root: &Path, respect_gitignore: bool) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let walker = WalkBuilder::new(root)
        .hidden(false)
        .parents(false)
        .ignore(false)
        .git_global(false)
        .git_exclude(false)
        .git_ignore(respect_gitignore)
        .require_git(false)
        .add_custom_ignore_filename(".lockpickignore")
        .filter_entry(|e| {
            let name = e.file_name().to_string_lossy();
            let is_dir = e.file_type().is_some_and(|t| t.is_dir());
            !(is_dir
                && (SKIP_DIRS.contains(&name.as_ref())
                    || name == "cache" && e.path().parent().is_some_and(|p| p.ends_with(".next"))))
        })
        .build();
    for e in walker.flatten() {
        if e.file_type().is_some_and(|t| t.is_file()) {
            out.push(e.into_path());
        }
    }
    out
}

fn git_tracked(root: &Path) -> Option<HashSet<String>> {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["ls-files", "-z", "--cached"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    Some(
        String::from_utf8_lossy(&out.stdout)
            .split('\0')
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .collect(),
    )
}

fn read_text(path: &Path) -> Option<String> {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if BINARY_EXTS.contains(&ext.as_str()) {
        return None;
    }
    let meta = std::fs::metadata(path).ok()?;
    if meta.len() > MAX_FILE_BYTES {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    if bytes[..bytes.len().min(8000)].contains(&0) {
        return None;
    }
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

impl Project {
    pub fn load(root: &Path, opts: &LoadOptions) -> Result<Project> {
        let root = root
            .canonicalize()
            .with_context(|| format!("cannot open folder {}", root.display()))?;
        anyhow::ensure!(root.is_dir(), "{} is not a folder", root.display());

        let all = walk(&root, false);
        let not_ignored: HashSet<String> = walk(&root, true)
            .iter()
            .filter_map(|p| rel_of(&root, p))
            .collect();
        let tracked = if opts.use_git {
            git_tracked(&root)
        } else {
            None
        };

        let rels: Vec<(String, PathBuf)> = all
            .into_iter()
            .filter_map(|p| rel_of(&root, &p).map(|r| (r, p)))
            .collect();

        let vite_roots: Vec<String> = rels
            .iter()
            .filter(|(r, _)| {
                let name = r.rsplit('/').next().unwrap_or(r);
                name.starts_with("vite.config.") && !is_bundle_path(r)
            })
            .map(|(r, _)| {
                r.rsplit_once('/')
                    .map(|(d, _)| d.to_string())
                    .unwrap_or_default()
            })
            .collect();

        let mut files: Vec<SourceFile> = rels
            .par_iter()
            .filter_map(|(rel, path)| {
                let content = match opts.overlay.get(rel) {
                    Some(c) => c.clone(),
                    None => read_text(path)?,
                };
                let committed =
                    tracked.as_ref().is_some_and(|t| t.contains(rel)) || not_ignored.contains(rel);
                Some(SourceFile::new(
                    rel.clone(),
                    content,
                    committed,
                    &vite_roots,
                ))
            })
            .collect();

        let existing: HashSet<String> = files.iter().map(|f| f.rel.clone()).collect();
        for (rel, content) in &opts.overlay {
            if !existing.contains(rel) {
                files.push(SourceFile::new(
                    rel.clone(),
                    content.clone(),
                    true,
                    &vite_roots,
                ));
            }
        }
        files.sort_by(|a, b| a.rel.cmp(&b.rel));

        // Served folders that contain a whole `.git` directory.
        let mut served_git_dirs = Vec::new();
        let mut dirs: HashSet<String> = HashSet::new();
        for f in &files {
            let mut acc = String::new();
            for part in f
                .rel
                .split('/')
                .collect::<Vec<_>>()
                .iter()
                .rev()
                .skip(1)
                .rev()
            {
                if !acc.is_empty() {
                    acc.push('/');
                }
                acc.push_str(part);
                if SERVED_DIRS.contains(part) {
                    dirs.insert(acc.clone());
                }
            }
        }
        for d in dirs {
            if root.join(&d).join(".git").exists() {
                served_git_dirs.push(d);
            }
        }
        served_git_dirs.sort();

        Ok(Project {
            root,
            files,
            served_git_dirs,
        })
    }

    pub fn file(&self, rel: &str) -> Option<&SourceFile> {
        self.files.iter().find(|f| f.rel == rel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_paths() {
        assert!(is_bundle_path(".next/static/chunks/app.js"));
        assert!(is_bundle_path("dist/assets/index.js"));
        assert!(!is_bundle_path("src/dist.ts"));
        assert_eq!(classify(".env.local"), FileKind::Env);
        assert_eq!(classify(".env.example"), FileKind::EnvExample);
        assert!(has_use_client("// hi\n'use client';\nexport default 1"));
        assert!(!has_use_client("const a = 'use client'"));
    }

    #[test]
    fn positions() {
        let f = SourceFile::new("a.ts".into(), "ab\ncd\nef".into(), true, &[]);
        assert_eq!(f.position(4), (2, 2));
        assert_eq!(f.line_text(3), "ef");
        assert_eq!(f.line_text(1), "ab");
    }
}
