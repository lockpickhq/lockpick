// SPDX-License-Identifier: AGPL-3.0-only
//! Known-vulnerable npm dependencies, read from lockfiles and matched against
//! advisories in the OSV format (https://ossf.github.io/osv-schema/).
//!
//! Lookups are offline: a curated snapshot ships inside the binary, and
//! `--osv-db <folder>` adds a full OSV export downloaded by the user. Package
//! names never leave the machine.

use super::Ctx;
use crate::i18n::L;
use crate::model::{Finding, Severity};
use crate::project::{Project, SourceFile};
use crate::rule::CompiledRule;
use crate::scan::new_finding;
use regex::Regex;
use semver::Version;
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::OnceLock;

#[derive(Debug, Clone, Deserialize)]
pub struct Advisory {
    pub id: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub affected: Vec<Affected>,
    #[serde(default)]
    pub database_specific: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Affected {
    pub package: Package,
    #[serde(default)]
    pub ranges: Vec<Range>,
    #[serde(default)]
    pub versions: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Package {
    pub ecosystem: String,
    pub name: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Range {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub events: Vec<Event>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Event {
    pub introduced: Option<String>,
    pub fixed: Option<String>,
    pub last_affected: Option<String>,
}

impl Advisory {
    pub fn severity(&self) -> Severity {
        self.database_specific
            .as_ref()
            .and_then(|d| d.get("severity"))
            .and_then(|s| s.as_str())
            .and_then(|s| s.parse().ok())
            .unwrap_or(Severity::Medium)
    }

    /// The CVE alias if there is one, else the advisory id.
    pub fn display_id(&self) -> &str {
        self.aliases
            .iter()
            .find(|a| a.starts_with("CVE-"))
            .unwrap_or(&self.id)
    }
}

fn ver(s: &str) -> Option<Version> {
    if s == "0" {
        return Some(Version::new(0, 0, 0));
    }
    Version::parse(s.trim_start_matches('v')).ok()
}

impl Affected {
    /// Is `v` affected? Returns the first fixed version above it, if known.
    pub fn check(&self, v: &Version, raw: &str) -> Option<Option<String>> {
        if self.versions.iter().any(|x| x == raw) {
            return Some(None);
        }
        for r in &self.ranges {
            if r.kind != "SEMVER" && r.kind != "ECOSYSTEM" {
                continue;
            }
            let mut intro: Option<Version> = None;
            for e in &r.events {
                if let Some(i) = e.introduced.as_deref().and_then(ver) {
                    intro = Some(i);
                } else if let Some(f) = e.fixed.as_deref().and_then(ver) {
                    if let Some(i) = intro.take() {
                        if *v >= i && *v < f {
                            return Some(Some(f.to_string()));
                        }
                    }
                } else if let Some(l) = e.last_affected.as_deref().and_then(ver) {
                    if let Some(i) = intro.take() {
                        if *v >= i && *v <= l {
                            return Some(None);
                        }
                    }
                }
            }
            if let Some(i) = intro {
                if *v >= i {
                    return Some(None);
                }
            }
        }
        None
    }
}

pub struct AdvisoryDb {
    advisories: Vec<Advisory>,
    by_name: HashMap<String, Vec<(usize, usize)>>,
}

impl AdvisoryDb {
    pub fn new(advisories: Vec<Advisory>) -> Self {
        let mut by_name: HashMap<String, Vec<(usize, usize)>> = HashMap::new();
        for (ai, a) in advisories.iter().enumerate() {
            for (fi, af) in a.affected.iter().enumerate() {
                if af.package.ecosystem.eq_ignore_ascii_case("npm") {
                    by_name
                        .entry(af.package.name.clone())
                        .or_default()
                        .push((ai, fi));
                }
            }
        }
        AdvisoryDb {
            advisories,
            by_name,
        }
    }

    pub fn len(&self) -> usize {
        self.advisories.len()
    }

    /// Advisories affecting `name@version`, with the fixed version.
    pub fn lookup(&self, name: &str, version: &str) -> Vec<(&Advisory, Option<String>)> {
        let Some(v) = ver(version) else {
            return Vec::new();
        };
        let mut out: Vec<(&Advisory, Option<String>)> = Vec::new();
        for &(ai, fi) in self.by_name.get(name).map(|v| v.as_slice()).unwrap_or(&[]) {
            let adv = &self.advisories[ai];
            if out.iter().any(|(a, _)| a.id == adv.id) {
                continue;
            }
            if let Some(fixed) = adv.affected[fi].check(&v, version) {
                out.push((adv, fixed));
            }
        }
        out
    }
}

fn parse_entries(text: &str) -> Vec<Advisory> {
    if let Ok(a) = serde_json::from_str::<Advisory>(text) {
        return vec![a];
    }
    serde_json::from_str::<Vec<Advisory>>(text).unwrap_or_default()
}

/// The snapshot bundled with Lockpick.
pub fn bundled_db() -> &'static AdvisoryDb {
    static DB: OnceLock<AdvisoryDb> = OnceLock::new();
    DB.get_or_init(|| {
        AdvisoryDb::new(
            crate::embedded::OSV_FILES
                .iter()
                .flat_map(|(_, t)| parse_entries(t))
                .collect(),
        )
    })
}

fn load_dir(path: &Path, out: &mut Vec<Advisory>) {
    if path.is_dir() {
        if let Ok(rd) = std::fs::read_dir(path) {
            for e in rd.flatten() {
                load_dir(&e.path(), out);
            }
        }
    } else if path.extension().is_some_and(|e| e == "json") {
        if let Ok(t) = std::fs::read_to_string(path) {
            out.extend(parse_entries(&t));
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dep {
    pub name: String,
    pub version: String,
    /// Byte offset of the entry in the lockfile.
    pub offset: usize,
}

/// Packages and versions listed in a lockfile (npm, pnpm, yarn, bun).
pub fn parse_lockfile(name: &str, text: &str) -> Vec<Dep> {
    let mut deps = Vec::new();
    match name {
        "package-lock.json" | "npm-shrinkwrap.json" => {
            let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else {
                return deps;
            };
            if let Some(pkgs) = v.get("packages").and_then(|p| p.as_object()) {
                for (k, info) in pkgs {
                    let Some(n) = k
                        .rsplit("node_modules/")
                        .next()
                        .filter(|_| k.contains("node_modules/"))
                    else {
                        continue;
                    };
                    if let Some(ver) = info.get("version").and_then(|x| x.as_str()) {
                        let offset = text.find(&format!("\"{k}\"")).unwrap_or(0);
                        deps.push(Dep {
                            name: n.to_string(),
                            version: ver.to_string(),
                            offset,
                        });
                    }
                }
            } else if let Some(d) = v.get("dependencies") {
                fn walk(d: &serde_json::Value, text: &str, out: &mut Vec<Dep>) {
                    if let Some(m) = d.as_object() {
                        for (n, info) in m {
                            if let Some(ver) = info.get("version").and_then(|x| x.as_str()) {
                                let offset = text.find(&format!("\"{n}\": {{")).unwrap_or(0);
                                out.push(Dep {
                                    name: n.clone(),
                                    version: ver.to_string(),
                                    offset,
                                });
                            }
                            if let Some(sub) = info.get("dependencies") {
                                walk(sub, text, out);
                            }
                        }
                    }
                }
                walk(d, text, &mut deps);
            }
        }
        "pnpm-lock.yaml" => {
            let re =
                Regex::new(r#"(?m)^  '?/?((?:@[^@/\s']+/)?[^@/\s:'(]+)[@/](\d[^:('\s]*)"#).unwrap();
            for c in re.captures_iter(text) {
                deps.push(Dep {
                    name: c[1].to_string(),
                    version: c[2].to_string(),
                    offset: c.get(0).unwrap().start(),
                });
            }
        }
        "yarn.lock" => {
            let mut current: Option<(String, usize)> = None;
            let mut pos = 0;
            for line in text.split_inclusive('\n') {
                let l = line.trim_end();
                if !l.starts_with(' ') && l.ends_with(':') && !l.starts_with('#') {
                    let spec = l
                        .trim_end_matches(':')
                        .split(',')
                        .next()
                        .unwrap_or("")
                        .trim()
                        .trim_matches('"');
                    let at = spec.rfind('@').filter(|&i| i > 0);
                    current = at.map(|i| (spec[..i].to_string(), pos));
                } else if let Some((n, off)) = &current {
                    let t = l.trim_start();
                    if let Some(v) = t
                        .strip_prefix("version ")
                        .or_else(|| t.strip_prefix("version: "))
                    {
                        deps.push(Dep {
                            name: n.clone(),
                            version: v.trim().trim_matches('"').to_string(),
                            offset: *off,
                        });
                        current = None;
                    }
                }
                pos += line.len();
            }
        }
        "bun.lock" => {
            let re =
                Regex::new(r#"(?m)^\s*"[^"]+":\s*\[\s*"((?:@[^"/]+/)?[^"@]+)@([^"]+)""#).unwrap();
            for c in re.captures_iter(text) {
                deps.push(Dep {
                    name: c[1].to_string(),
                    version: c[2].to_string(),
                    offset: c.get(0).unwrap().start(),
                });
            }
        }
        _ => {}
    }
    deps.sort_by(|a, b| (&a.name, &a.version).cmp(&(&b.name, &b.version)));
    deps.dedup_by(|a, b| a.name == b.name && a.version == b.version);
    deps
}

const LOCKFILES: &[&str] = &[
    "package-lock.json",
    "npm-shrinkwrap.json",
    "pnpm-lock.yaml",
    "yarn.lock",
    "bun.lock",
];

/// Direct dependencies declared in package.json (used when no lockfile).
fn declared(text: &str) -> Vec<Dep> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for section in ["dependencies", "devDependencies"] {
        if let Some(m) = v.get(section).and_then(|d| d.as_object()) {
            for (n, spec) in m {
                let s = spec
                    .as_str()
                    .unwrap_or("")
                    .trim_start_matches(['^', '~', '=', 'v']);
                if ver(s).is_some() {
                    let offset = text.find(&format!("\"{n}\"")).unwrap_or(0);
                    out.push(Dep {
                        name: n.clone(),
                        version: s.to_string(),
                        offset,
                    });
                }
            }
        }
    }
    out
}

fn dir_of(rel: &str) -> &str {
    rel.rsplit_once('/').map(|(d, _)| d).unwrap_or("")
}

fn sibling<'a>(project: &'a Project, dir: &str, name: &str) -> Option<&'a SourceFile> {
    let rel = if dir.is_empty() {
        name.to_string()
    } else {
        format!("{dir}/{name}")
    };
    project.file(&rel)
}

/// Distinct `name@version` pairs found in lockfiles (or package.json).
pub fn package_count(project: &Project) -> usize {
    let mut all = std::collections::HashSet::new();
    for f in project.files.iter().filter(|f| !f.in_bundle) {
        let deps = if LOCKFILES.contains(&f.name()) {
            parse_lockfile(f.name(), &f.content)
        } else if f.name() == "package.json"
            && !LOCKFILES
                .iter()
                .any(|l| sibling(project, dir_of(&f.rel), l).is_some())
        {
            declared(&f.content)
        } else {
            continue;
        };
        all.extend(deps.into_iter().map(|d| (d.name, d.version)));
    }
    all.len()
}

pub fn vulnerable_dependencies(rule: &CompiledRule, ctx: &Ctx) -> Vec<Finding> {
    let project = ctx.project;
    let extra = if ctx.osv_paths.is_empty() {
        None
    } else {
        let mut v = Vec::new();
        for p in ctx.osv_paths {
            load_dir(p, &mut v);
        }
        Some(AdvisoryDb::new(v))
    };
    let dbs: Vec<&AdvisoryDb> = std::iter::once(bundled_db())
        .chain(extra.as_ref())
        .collect();

    // (lockfile or package.json, deps, from_lockfile)
    let mut sources: Vec<(&SourceFile, Vec<Dep>, bool)> = Vec::new();
    for f in project.files.iter().filter(|f| !f.in_bundle) {
        if LOCKFILES.contains(&f.name()) {
            sources.push((f, parse_lockfile(f.name(), &f.content), true));
        } else if f.name() == "package.json" {
            let dir = dir_of(&f.rel);
            if !LOCKFILES.iter().any(|l| sibling(project, dir, l).is_some()) {
                sources.push((f, declared(&f.content), false));
            }
        }
    }

    let mut out = Vec::new();
    for (file, deps, from_lock) in sources {
        let manifest = sibling(project, dir_of(&file.rel), "package.json");
        for dep in deps {
            let mut hits: Vec<(&Advisory, Option<String>)> = Vec::new();
            for db in &dbs {
                for (a, fx) in db.lookup(&dep.name, &dep.version) {
                    if !hits
                        .iter()
                        .any(|(h, _)| h.id == a.id || h.display_id() == a.display_id())
                    {
                        hits.push((a, fx));
                    }
                }
            }
            if hits.is_empty() {
                continue;
            }
            hits.sort_by_key(|h| std::cmp::Reverse(h.0.severity()));
            let severity = hits[0].0.severity();
            // Point at the line people edit (package.json) when it lists the package.
            let (at_file, at) = match manifest.and_then(|m| {
                Regex::new(&format!(r#""{}"\s*:"#, regex::escape(&dep.name)))
                    .ok()?
                    .find(&m.content)
                    .map(|o| (m, o.start()))
            }) {
                Some((m, o)) if from_lock => (m, o),
                _ => (file, dep.offset),
            };
            let mut f = new_finding(rule, at_file, at, None);
            f.severity = severity;
            let list_en: Vec<String> = hits
                .iter()
                .map(|(a, _)| format!("{} ({}): {}", a.display_id(), a.severity(), a.summary))
                .collect();
            let fix_to = hits
                .iter()
                .filter_map(|(_, fx)| fx.as_deref().and_then(ver))
                .max();
            let n = hits.len();
            let src = if from_lock {
                file.rel.clone()
            } else {
                format!("{} (declared)", file.rel)
            };
            f.message = Some(L::new(
                format!(
                    "{}@{} has {n} known vulnerabilit{}: {}",
                    dep.name,
                    dep.version,
                    if n == 1 { "y" } else { "ies" },
                    list_en.join("; ")
                ),
                format!(
                    "{}@{} tem {n} falha{} conhecida{}: {}",
                    dep.name,
                    dep.version,
                    if n == 1 { "" } else { "s" },
                    if n == 1 { "" } else { "s" },
                    list_en.join("; ")
                ),
            ));
            f.evidence = Some(match &fix_to {
                Some(v) => L::new(
                    format!("Installed version {} (from {src}). Fixed in {v}: run `npm install {}@{v}`.", dep.version, dep.name),
                    format!("Versão instalada {} (de {src}). Corrigido na {v}: rode `npm install {}@{v}`.", dep.version, dep.name),
                ),
                None => L::new(
                    format!("Installed version {} (from {src}). No fixed version is listed yet.", dep.version),
                    format!("Versão instalada {} (de {src}). Ainda não há versão corrigida.", dep.version),
                ),
            });
            let mut meta = BTreeMap::new();
            meta.insert("package".to_string(), dep.name.clone());
            meta.insert("version".to_string(), dep.version.clone());
            meta.insert(
                "advisories".to_string(),
                hits.iter()
                    .map(|(a, _)| a.id.clone())
                    .collect::<Vec<_>>()
                    .join(","),
            );
            if let Some(v) = fix_to {
                meta.insert("fixed".to_string(), v.to_string());
            }
            f.meta = meta;
            out.push(f);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lockfiles() {
        let npm = r#"{"lockfileVersion":3,"packages":{"":{},"node_modules/next":{"version":"14.1.0"},"node_modules/a/node_modules/@x/y":{"version":"1.0.0"}}}"#;
        let d = parse_lockfile("package-lock.json", npm);
        assert!(d.iter().any(|d| d.name == "next" && d.version == "14.1.0"));
        assert!(d.iter().any(|d| d.name == "@x/y"));

        let pnpm = "lockfileVersion: '9.0'\npackages:\n\n  next@14.1.0:\n    resolution: {}\n  '@firebase/app@0.9.0':\n    x\n  /vite@5.0.0(@types/node@20.0.0):\n";
        let d = parse_lockfile("pnpm-lock.yaml", pnpm);
        assert_eq!(d.len(), 3, "{d:?}");
        assert!(d
            .iter()
            .any(|d| d.name == "@firebase/app" && d.version == "0.9.0"));
        assert!(d.iter().any(|d| d.name == "vite" && d.version == "5.0.0"));

        let yarn = "\"next@^14.1.0\", next@14:\n  version \"14.1.0\"\n\n\"@scope/a@npm:^1\":\n  version: 1.2.3\n";
        let d = parse_lockfile("yarn.lock", yarn);
        assert!(d.iter().any(|d| d.name == "next" && d.version == "14.1.0"));
        assert!(d
            .iter()
            .any(|d| d.name == "@scope/a" && d.version == "1.2.3"));
    }

    #[test]
    fn bundled_snapshot_matches_ranges() {
        let db = bundled_db();
        assert!(db.len() >= 10);
        let hits = db.lookup("next", "14.1.0");
        assert!(hits.iter().any(|(a, _)| a.display_id() == "CVE-2025-29927"));
        assert!(db
            .lookup("next", "14.2.25")
            .iter()
            .all(|(a, _)| a.display_id() != "CVE-2025-29927"));
        assert!(db.lookup("next", "16.0.10").is_empty());
    }
}
