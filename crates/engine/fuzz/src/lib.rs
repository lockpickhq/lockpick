// SPDX-License-Identifier: AGPL-3.0-only
//! Fuzz harnesses for the Lockpick engine.
//!
//! Every target in `fuzz_targets/` is a one-line call into this crate, so the
//! stable replay test (`tests/corpus.rs`) runs exactly what libFuzzer runs.
//! A harness panics only when a property breaks; the engine returning an
//! error on hostile input is fine, the engine panicking is not.
//!
//! Inputs may contain the fixture placeholders of
//! [`lockpick_engine::testing::expand`] (`{{JWT:service_role}}`, `{{FILL:40}}`,
//! ...). They are expanded before use, so the corpus can hold realistic keys
//! without a single credential-shaped string being committed.

use lockpick_engine::fix;
use lockpick_engine::project::LoadOptions;
use lockpick_engine::rule::Rule;
use lockpick_engine::safe_fs;
use lockpick_engine::scan::{scan_with, ScanOptions};
use lockpick_engine::secrets;
use lockpick_engine::{builtin_rules, Report, RuleSet};
use regex::Regex;
use std::collections::BTreeMap;
use std::path::{Component, Path};
use std::sync::OnceLock;

/// Bigger inputs only slow the fuzzer down: real findings sit in small files.
pub const MAX_INPUT: usize = 32 * 1024;
/// Files per multi-file input.
pub const MAX_FILES: usize = 8;

/// Lossy UTF-8 with the fixture placeholders expanded. `{{FILL:N}}` is
/// clamped, or one input could ask for gigabytes.
pub fn text(data: &[u8]) -> Option<String> {
    if data.len() > MAX_INPUT {
        return None;
    }
    static FILL: OnceLock<Regex> = OnceLock::new();
    let raw = String::from_utf8_lossy(data);
    let clamped = FILL
        .get_or_init(|| Regex::new(r"\{\{(FILLU|FILL):([0-9]+)\}\}").unwrap())
        .replace_all(&raw, |c: &regex::Captures| {
            let n = c[2].parse::<usize>().unwrap_or(0).min(256);
            format!("{{{{{}:{n}}}}}", &c[1])
        });
    Some(lockpick_engine::testing::expand(&clamped))
}

/// The one string a report must never carry in clear: the fixtures'
/// service_role key, which skips every RLS policy.
fn service_role_key() -> &'static str {
    static KEY: OnceLock<String> = OnceLock::new();
    KEY.get_or_init(|| lockpick_engine::testing::fake_jwt("service_role"))
}

/// An empty folder to scan, so that only overlay files exist.
fn empty_root() -> &'static Path {
    static DIR: OnceLock<tempfile::TempDir> = OnceLock::new();
    DIR.get_or_init(|| tempfile::tempdir().expect("temp dir"))
        .path()
}

fn scan_overlay(rules: &RuleSet, files: BTreeMap<String, String>, only: &[&str]) -> Report {
    let opts = ScanOptions {
        load: LoadOptions {
            overlay: files,
            use_git: false,
            supabase: None,
        },
        only_rules: only.iter().map(|s| s.to_string()).collect(),
        osv_paths: Vec::new(),
        advisory_db: None,
    };
    scan_with(rules, empty_root(), &opts).expect("scanning an existing empty folder")
}

/// Properties every report must have, whatever the input. Only the snippet
/// is checked for secrets: `meta` and `message` carry identifiers (a policy
/// or table name) verbatim by design, and `meta` never reaches the v1 report
/// (ADR 0001, section 1.3).
fn check_report(report: &Report, files: &BTreeMap<String, String>) {
    let key = service_role_key();
    for f in &report.findings {
        let lines = files.get(&f.file).map(|c| c.lines().count().max(1));
        if let Some(lines) = lines {
            assert!(
                f.line >= 1 && f.line <= lines + 1,
                "{} points at line {} of {} ({} lines)",
                f.rule_id,
                f.line,
                f.file,
                lines
            );
        }
        for s in &f.snippet {
            assert!(
                !s.text.contains(key),
                "{} printed a service_role key in its snippet",
                f.rule_id
            );
        }
    }
}

/// Splits a multi-file input:
///
/// ```text
/// === supabase/migrations/0001_init.sql
/// create table notes (id int);
/// === .env
/// SUPABASE_SERVICE_ROLE_KEY={{JWT:service_role}}
/// ```
///
/// Paths are restricted to a portable alphabet so the fix target can write
/// them on any OS; anything else is skipped, not rejected.
pub fn files(input: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut parts = input.split("=== ");
    parts.next();
    for part in parts.take(MAX_FILES) {
        let (path, body) = part.split_once('\n').unwrap_or((part, ""));
        let path = path.trim_end_matches('\r');
        if portable(path) {
            out.insert(path.to_string(), body.to_string());
        }
    }
    out
}

fn portable(path: &str) -> bool {
    path.len() <= 96
        && path.split('/').count() <= 6
        && path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-/[]()@+".contains(&b))
        && safe_fs::check_rel(path).is_ok()
        && path.split('/').all(|c| {
            // Windows device names and trailing dots/spaces.
            let stem = c.split('.').next().unwrap_or("").to_ascii_uppercase();
            !c.ends_with('.')
                && !matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
                && !(stem.len() == 4
                    && (stem.starts_with("COM") || stem.starts_with("LPT"))
                    && stem.as_bytes()[3].is_ascii_digit())
        })
}

fn ids_with_builtin(names: &[&str]) -> Vec<&'static str> {
    use lockpick_engine::rule::CompiledDetector;
    builtin_rules()
        .rules
        .iter()
        .filter(|r| {
            r.detectors.iter().any(
                |d| matches!(d, CompiledDetector::Builtin { name } if names.contains(&name.as_str())),
            )
        })
        .map(|r| r.rule.id.as_str())
        .collect()
}

/// Supabase schema replay: one hostile migration.
pub fn sql_replay(data: &[u8]) {
    let Some(sql) = text(data) else { return };
    static IDS: OnceLock<Vec<&'static str>> = OnceLock::new();
    let ids = IDS.get_or_init(|| {
        ids_with_builtin(&[
            "supabase-rls",
            "supabase-permissive-policy",
            "supabase-insecure-view",
            "supabase-any-user-policy",
            "supabase-anon-grant",
        ])
    });
    let files = BTreeMap::from([("supabase/migrations/0001_fuzz.sql".to_string(), sql)]);
    let report = scan_overlay(builtin_rules(), files.clone(), ids);
    check_report(&report, &files);
}

/// Lockfile parsers (npm, pnpm, yarn, bun) and the OSV lookup behind them.
/// The first byte picks the format.
pub fn lockfile(data: &[u8]) {
    const NAMES: [&str; 6] = [
        "package-lock.json",
        "npm-shrinkwrap.json",
        "pnpm-lock.yaml",
        "yarn.lock",
        "bun.lock",
        "package.json",
    ];
    let Some((&pick, rest)) = data.split_first() else {
        return;
    };
    let Some(body) = text(rest) else { return };
    static IDS: OnceLock<Vec<&'static str>> = OnceLock::new();
    let ids = IDS.get_or_init(|| ids_with_builtin(&["osv-dependencies"]));
    let name = NAMES[pick as usize % NAMES.len()];
    let files = BTreeMap::from([(name.to_string(), body)]);
    let report = scan_overlay(builtin_rules(), files.clone(), ids);
    check_report(&report, &files);
}

/// The loader for rules that did not go through `build.rs` (custom rules):
/// JSON in the bundled rules' format, validated and compiled by
/// [`RuleSet::from_rules`] (regexes, globs, tree-sitter queries). A rule set
/// that compiles is then run on the rest of the input:
///
/// ```text
/// [<rule json>, ...]
/// ---8<---
/// <file path>
/// <file content>
/// ```
pub fn rule_loader(data: &[u8]) {
    let Some(input) = text(data) else { return };
    let (json, sample) = input.split_once("\n---8<---\n").unwrap_or((&input, ""));
    let Ok(rules) = serde_json::from_str::<Vec<Rule>>(json) else {
        return;
    };
    let Ok(rules) = RuleSet::from_rules(rules) else {
        return;
    };
    let (path, body) = sample.split_once('\n').unwrap_or(("src/app.ts", sample));
    let path = if portable(path) { path } else { "src/app.ts" };
    let files = BTreeMap::from([(path.to_string(), body.to_string())]);
    let report = scan_overlay(&rules, files.clone(), &[]);
    check_report(&report, &files);
}

/// Secret helpers: masking, entropy, JWT claims, env-name heuristics.
pub fn secrets(data: &[u8]) {
    let Some(s) = text(data) else { return };

    let masked = secrets::mask(&s);
    let n = s.chars().count();
    if n > 12 {
        // Long enough to be a key: the mask keeps at most a third of it.
        assert!(!masked.contains(s.as_str()), "mask kept the whole secret");
        let kept = masked.chars().filter(|&c| c != '…').count();
        assert!(kept * 3 <= n + 12, "mask kept {kept} of {n} characters");
    } else {
        assert!(
            masked.chars().all(|c| c == '•'),
            "short secrets are fully hidden"
        );
    }

    let key = service_role_key();
    for line in s.lines() {
        let out = secrets::mask_all(line);
        if line.contains(key) {
            assert!(
                !out.contains(key),
                "mask_all left a service_role key in clear"
            );
        }
    }

    let e = secrets::entropy(&s);
    assert!(e.is_finite() && e >= 0.0, "entropy {e}");
    let _ = secrets::is_placeholder(&s);
    let _ = secrets::jwt_role(&s);
    let _ = secrets::supabase_url(&s);
    let _ = secrets::env_line_is_public(&s);
    if let Some(rest) = secrets::strip_public_prefix(&s) {
        assert!(s.ends_with(rest) && rest.len() < s.len());
    }
}

/// `check_rel` is the gate of every write: what it accepts must be a plain
/// relative path that cannot climb out of the project on any OS.
pub fn safe_paths(data: &[u8]) {
    let Ok(rel) = std::str::from_utf8(data) else {
        return;
    };
    if safe_fs::check_rel(rel).is_err() {
        return;
    }
    assert!(!rel.is_empty() && !rel.contains('\0'));
    let p = Path::new(rel);
    assert!(
        !p.is_absolute() && !p.has_root(),
        "accepted absolute {rel:?}"
    );
    assert!(
        p.components().all(|c| matches!(c, Component::Normal(_))),
        "accepted {rel:?}"
    );
    // On Windows `\` is a separator and `C:` a drive, so neither may let a
    // path climb out. Elsewhere `a\..\b` is one file name inside the root
    // (rejecting it on every OS is asked of the engine, not checked here);
    // CI replays this target on Windows too.
    if cfg!(windows) {
        for part in rel.split(['/', '\\']) {
            assert!(part != "..", "accepted a parent step in {rel:?}");
        }
        assert!(
            !(rel.len() >= 2
                && rel.as_bytes()[1] == b':'
                && rel.as_bytes()[0].is_ascii_alphabetic()),
            "accepted a drive path {rel:?}"
        );
    }
}

/// The whole per-file pipeline (tree-sitter JS/TS, regexes, secrets, env and
/// config analyzers) on a small hostile project.
pub fn scan_project(data: &[u8]) {
    let Some(input) = text(data) else { return };
    let files = files(&input);
    if files.is_empty() {
        return;
    }
    let report = scan_overlay(builtin_rules(), files.clone(), &[]);
    check_report(&report, &files);
}

/// Fix planners, on a real folder: scan, plan, apply in one transaction with
/// a backup, re-plan, undo. Properties:
///
/// - nothing outside the project root is created or changed;
/// - every patched path passes `check_rel`;
/// - the transaction writes exactly the plan's files, ends with no pending
///   journal, and refuses a token other than the plan's;
/// - a CRLF file stays CRLF and a BOM stays first;
/// - applying is idempotent: planning again right after does not touch the
///   files just written;
/// - undo puts every file back byte for byte.
pub fn fix_plan(data: &[u8]) {
    let Some(input) = text(data) else { return };
    let files = files(&input);
    if files.is_empty() {
        return;
    }
    let dir = tempfile::tempdir().expect("temp dir");
    let root = dir.path().join("project");
    let outside = dir.path().join("outside.txt");
    std::fs::create_dir(&root).unwrap();
    std::fs::write(&outside, "sentinel").unwrap();
    for (rel, content) in &files {
        if safe_fs::write(&root, rel, content).is_err() {
            // A file and a folder with the same name: not a project.
            return;
        }
    }
    let original = snapshot(&root);

    let opts = ScanOptions::default();
    let report = scan_with(builtin_rules(), &root, &opts).expect("scan");
    let plan = fix::plan(&root, &report, &[]).expect("plan");
    for p in &plan.patches {
        assert!(
            safe_fs::check_rel(&p.file).is_ok(),
            "patch path {:?}",
            p.file
        );
        if let Some(before) = &p.before {
            assert_eq!(original.get(&p.file), Some(before), "stale before");
            keeps_conventions(&p.file, before, &p.after);
        }
    }
    if plan.is_empty() {
        return;
    }
    // The transactional path the CLI and the desktop use (ADR 0001): the
    // approved token, a backup, and a journal that ends committed.
    let opts_tx = fix::ApplyOptions {
        expected_token: Some(plan.token()),
        backup: true,
        ..Default::default()
    };
    let applied = plan.apply_tx(&root, &opts_tx, &|_| {}).expect("apply");
    let backup = applied.backup_id.clone().expect("a backup was asked for");
    let mut written: Vec<_> = plan.patches.iter().map(|p| p.file.clone()).collect();
    written.sort();
    assert_eq!(applied.files, written, "applied files differ from the plan");
    assert!(
        fix::pending(&root, &fix::Journals::user().expect("journals"))
            .expect("pending")
            .is_empty(),
        "a committed fix left a pending journal"
    );
    // A stale approval writes nothing.
    let stale = fix::ApplyOptions {
        expected_token: Some("stale".into()),
        ..Default::default()
    };
    assert!(
        plan.apply_tx(&root, &stale, &|_| {}).is_err(),
        "stale token accepted"
    );
    assert_eq!(std::fs::read_to_string(&outside).unwrap(), "sentinel");
    assert_eq!(
        std::fs::read_dir(dir.path()).unwrap().count(),
        2,
        "a file appeared next to the project"
    );
    for p in &plan.patches {
        let now = safe_fs::read(&root, &p.file).unwrap();
        assert_eq!(
            now.as_deref(),
            Some(p.after.as_str()),
            "{} not written",
            p.file
        );
    }

    let again = scan_with(builtin_rules(), &root, &opts).expect("rescan");
    let replan = fix::plan(&root, &again, &[]).expect("replan");
    for p in &replan.patches {
        if let Some(first) = plan.patches.iter().find(|q| q.file == p.file) {
            let overlap: Vec<_> = p.rules.intersection(&first.rules).collect();
            assert!(
                overlap.is_empty(),
                "{} patched again for {overlap:?} right after its fix",
                p.file
            );
        }
    }

    let (id, _) = fix::undo(&root).expect("undo").expect("a backup to undo");
    assert_eq!(id, backup);
    let mut restored = snapshot(&root);
    restored.retain(|rel, _| !rel.starts_with(".lockpick/"));
    assert_eq!(restored, original, "undo did not restore the project");
}

fn keeps_conventions(file: &str, before: &str, after: &str) {
    const BOM: char = '\u{feff}';
    if before.starts_with(BOM) {
        assert!(after.starts_with(BOM), "{file}: lost its BOM");
        assert_eq!(after.matches(BOM).count(), before.matches(BOM).count());
    }
    let crlf = before.matches("\r\n").count();
    let lf = before.matches('\n').count();
    if crlf > 0 && crlf * 2 >= lf {
        let bare = after.matches('\n').count() - after.matches("\r\n").count();
        assert_eq!(bare, 0, "{file}: CRLF file got {bare} bare LF line endings");
    }
}

/// Every regular file under `root`, relative path -> bytes (lossy).
fn snapshot(root: &Path) -> BTreeMap<String, String> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, String>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            let t = e.file_type().unwrap();
            if t.is_dir() {
                walk(root, &p, out);
            } else if t.is_file() {
                let rel = p
                    .strip_prefix(root)
                    .unwrap()
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("/");
                let bytes = std::fs::read(&p).unwrap();
                out.insert(rel, String::from_utf8_lossy(&bytes).into_owned());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}
