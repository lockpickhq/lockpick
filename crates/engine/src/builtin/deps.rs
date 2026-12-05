// SPDX-License-Identifier: AGPL-3.0-only
//! Known-vulnerable dependencies (npm and PyPI), read from lockfiles and
//! matched against OSV advisories (https://ossf.github.io/osv-schema/).
//!
//! Lookups are offline: the base built into the binary (top packages), the
//! full base `lockpick db update` installed (verified, see
//! [`crate::osvdb`]), and `--osv-db <folder>` with an OSV export. Package
//! names never leave the machine.

use super::Ctx;
use crate::i18n::L;
use crate::model::Finding;
use crate::osvdb::{self, Advisory, AdvisoryDb, Ecosystem};
use crate::project::{Project, SourceFile};
use crate::rule::CompiledRule;
use crate::scan::new_finding;
use regex::Regex;
use std::collections::BTreeMap;
use std::path::Path;

fn load_dir(path: &Path, out: &mut Vec<Advisory>) {
    if path.is_dir() {
        if let Ok(rd) = std::fs::read_dir(path) {
            for e in rd.flatten() {
                load_dir(&e.path(), out);
            }
        }
    } else if path.extension().is_some_and(|e| e == "json") {
        if let Ok(t) = std::fs::read_to_string(path) {
            out.extend(osvdb::from_osv_json(&t));
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dep {
    pub eco: Ecosystem,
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
                            eco: Ecosystem::Npm,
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
                                    eco: Ecosystem::Npm,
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
                    eco: Ecosystem::Npm,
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
                            eco: Ecosystem::Npm,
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
                    eco: Ecosystem::Npm,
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
                if osvdb::npm_version(s).is_some() {
                    let offset = text.find(&format!("\"{n}\"")).unwrap_or(0);
                    out.push(Dep {
                        eco: Ecosystem::Npm,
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

/// Python files that pin versions, by priority: a lockfile beats a
/// requirements file in the same folder.
const PY_LOCKS: &[&str] = &["poetry.lock", "uv.lock", "pdm.lock", "Pipfile.lock"];

fn is_requirements(name: &str) -> bool {
    name.starts_with("requirements") && name.ends_with(".txt")
}

/// Pinned Python packages in a lockfile or requirements file.
pub fn parse_python(name: &str, text: &str) -> Vec<Dep> {
    let mut deps = Vec::new();
    let mut push = |n: &str, v: &str, offset: usize| {
        let v = v.trim();
        if !n.is_empty() && osvdb::PyVersion::parse(v).is_some() {
            deps.push(Dep {
                eco: Ecosystem::PyPI,
                name: Ecosystem::PyPI.normalize(n),
                version: v.to_string(),
                offset,
            });
        }
    };
    if name == "Pipfile.lock" {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else {
            return deps;
        };
        for section in ["default", "develop"] {
            if let Some(m) = v.get(section).and_then(|d| d.as_object()) {
                for (n, info) in m {
                    if let Some(ver) = info
                        .get("version")
                        .and_then(|x| x.as_str())
                        .and_then(|x| x.strip_prefix("=="))
                    {
                        let offset = text.find(&format!("\"{n}\"")).unwrap_or(0);
                        push(n, ver, offset);
                    }
                }
            }
        }
    } else if PY_LOCKS.contains(&name) {
        // TOML `[[package]]` tables: `name = "..."` then `version = "..."`.
        let mut current: Option<(String, usize)> = None;
        let mut pos = 0;
        for line in text.split_inclusive('\n') {
            let l = line.trim();
            if l.starts_with('[') {
                current = None;
                if l == "[[package]]" {
                    current = Some((String::new(), pos));
                }
            } else if let Some((n, off)) = current.as_mut() {
                let value = |k: &str| {
                    l.strip_prefix(k)
                        .map(str::trim_start)
                        .and_then(|r| r.strip_prefix('='))
                        .map(|r| r.trim().trim_matches('"').to_string())
                };
                if n.is_empty() {
                    if let Some(v) = value("name") {
                        *n = v;
                    }
                } else if let Some(v) = value("version") {
                    push(n, &v, *off);
                    current = None;
                }
            }
            pos += line.len();
        }
    } else if is_requirements(name) {
        static RE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
        let re = RE.get_or_init(|| {
            Regex::new(r"(?m)^[ \t]*([A-Za-z0-9][A-Za-z0-9._-]*)[ \t]*(?:\[[^\]\n]*\])?[ \t]*===?[ \t]*([0-9A-Za-z.!+_-]+)").unwrap()
        });
        for c in re.captures_iter(text) {
            push(&c[1], &c[2], c.get(0).unwrap().start());
        }
    }
    deps.sort_by(|a, b| (&a.name, &a.version).cmp(&(&b.name, &b.version)));
    deps.dedup_by(|a, b| a.name == b.name && a.version == b.version);
    deps
}

/// Every file dependencies are read from, with what it lists, and whether
/// it is a lockfile (versions resolved) or a manifest (versions declared).
fn sources(project: &Project) -> Vec<(&SourceFile, Vec<Dep>, bool)> {
    let mut out = Vec::new();
    for f in project.files.iter().filter(|f| !f.in_bundle) {
        let dir = dir_of(&f.rel);
        let name = f.name();
        if LOCKFILES.contains(&name) {
            out.push((f, parse_lockfile(name, &f.content), true));
        } else if name == "package.json" {
            if !LOCKFILES.iter().any(|l| sibling(project, dir, l).is_some()) {
                out.push((f, declared(&f.content), false));
            }
        } else if PY_LOCKS.contains(&name)
            || (is_requirements(name)
                && !PY_LOCKS.iter().any(|l| sibling(project, dir, l).is_some()))
        {
            out.push((f, parse_python(name, &f.content), true));
        }
    }
    out
}

/// Distinct packages and versions found (lockfiles, package.json,
/// requirements).
pub fn package_count(project: &Project) -> usize {
    let mut all = std::collections::HashSet::new();
    for (_, deps, _) in sources(project) {
        all.extend(deps.into_iter().map(|d| (d.eco, d.name, d.version)));
    }
    all.len()
}

/// The command that installs `version` of `name`.
fn upgrade_command(eco: Ecosystem, file: &str, name: &str, version: &str) -> String {
    match eco {
        Ecosystem::Npm => format!("npm install {name}@{version}"),
        Ecosystem::PyPI => match file.rsplit('/').next().unwrap_or(file) {
            "poetry.lock" => format!("poetry add \"{name}>={version}\""),
            "uv.lock" => format!("uv add \"{name}>={version}\""),
            "pdm.lock" => format!("pdm add \"{name}>={version}\""),
            "Pipfile.lock" => format!("pipenv install \"{name}>={version}\""),
            _ => format!("pip install \"{name}>={version}\""),
        },
    }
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
        Some(AdvisoryDb::from_advisories(v))
    };
    let dbs: Vec<&AdvisoryDb> = std::iter::once(osvdb::bundled_db())
        .chain(ctx.advisory_db)
        .chain(extra.as_ref())
        .collect();

    let mut out = Vec::new();
    for (file, deps, from_lock) in sources(project) {
        let manifest = match deps.first().map(|d| d.eco) {
            Some(Ecosystem::Npm) => sibling(project, dir_of(&file.rel), "package.json"),
            _ => None,
        };
        for dep in deps {
            let mut hits: Vec<(&Advisory, Option<String>)> = Vec::new();
            for db in &dbs {
                for (a, fx) in db.lookup(dep.eco, &dep.name, &dep.version) {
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
                .filter_map(|(_, fx)| {
                    let s = fx.as_deref()?;
                    Some((osvdb::parse_version(dep.eco, s)?, s))
                })
                .max_by(|a, b| a.0.cmp(&b.0))
                .map(|(_, s)| s.to_string());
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
                Some(v) => {
                    let cmd = upgrade_command(dep.eco, &file.rel, &dep.name, v);
                    L::new(
                        format!(
                            "Installed version {} (from {src}). Fixed in {v}: run `{cmd}`.",
                            dep.version
                        ),
                        format!(
                            "Versão instalada {} (de {src}). Corrigido na {v}: rode `{cmd}`.",
                            dep.version
                        ),
                    )
                }
                None => L::new(
                    format!(
                        "Installed version {} (from {src}). No fixed version is listed yet.",
                        dep.version
                    ),
                    format!(
                        "Versão instalada {} (de {src}). Ainda não há versão corrigida.",
                        dep.version
                    ),
                ),
            });
            let mut meta = BTreeMap::new();
            meta.insert("package".to_string(), dep.name.clone());
            meta.insert("version".to_string(), dep.version.clone());
            if dep.eco != Ecosystem::Npm {
                meta.insert("ecosystem".to_string(), dep.eco.name().to_string());
            }
            meta.insert(
                "advisories".to_string(),
                hits.iter()
                    .map(|(a, _)| a.id.clone())
                    .collect::<Vec<_>>()
                    .join(","),
            );
            if let Some(v) = fix_to {
                meta.insert("fixed".to_string(), v);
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
    fn python_pins() {
        let req = "# deps\nDjango==4.1.0  # web\nrequests[socks] === 2.19.1\nflask>=2.0\n-r other.txt\nzope.interface==5.0 ; python_version > '3'\n";
        let d = parse_python("requirements.txt", req);
        let got: Vec<_> = d
            .iter()
            .map(|d| (d.name.as_str(), d.version.as_str()))
            .collect();
        assert_eq!(
            got,
            [
                ("django", "4.1.0"),
                ("requests", "2.19.1"),
                ("zope-interface", "5.0")
            ]
        );
        assert!(d.iter().all(|d| d.eco == Ecosystem::PyPI));

        let poetry = "[[package]]\nname = \"Jinja2\"\nversion = \"2.10\"\n\n[package.dependencies]\nversion = \"9\"\n\n[[package]]\nname = \"urllib3\"\nversion = \"1.26.4\"\n";
        let d = parse_python("poetry.lock", poetry);
        let got: Vec<_> = d
            .iter()
            .map(|d| (d.name.as_str(), d.version.as_str()))
            .collect();
        assert_eq!(got, [("jinja2", "2.10"), ("urllib3", "1.26.4")]);

        let pipfile = r#"{"default":{"django":{"version":"==3.2"}},"develop":{"pytest":{"version":"==7.0.0"},"x":{"version":"*"}}}"#;
        assert_eq!(parse_python("Pipfile.lock", pipfile).len(), 2);
        assert!(parse_python("setup.py", "django==1.0").is_empty());
    }

    #[test]
    fn upgrade_commands_follow_the_tool() {
        assert_eq!(
            upgrade_command(Ecosystem::Npm, "package-lock.json", "next", "14.2.25"),
            "npm install next@14.2.25"
        );
        assert_eq!(
            upgrade_command(Ecosystem::PyPI, "api/uv.lock", "django", "4.2.1"),
            "uv add \"django>=4.2.1\""
        );
        assert_eq!(
            upgrade_command(Ecosystem::PyPI, "requirements.txt", "django", "4.2.1"),
            "pip install \"django>=4.2.1\""
        );
    }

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
        let db = osvdb::bundled_db();
        assert!(db.len() >= 10);
        let hits = db.lookup(Ecosystem::Npm, "next", "14.1.0");
        assert!(hits.iter().any(|(a, _)| a.display_id() == "CVE-2025-29927"));
        assert!(db
            .lookup(Ecosystem::Npm, "next", "14.2.25")
            .iter()
            .all(|(a, _)| a.display_id() != "CVE-2025-29927"));
    }
}
