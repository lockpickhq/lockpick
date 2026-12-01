// SPDX-License-Identifier: AGPL-3.0-only
//! Replays the fuzz corpus on stable, plus a short deterministic mutation
//! pass, so every PR runs the same properties libFuzzer checks at night.
//!
//! - `cargo test` replays every file in `corpus/<target>/`;
//! - `LOCKPICK_FUZZ_ITERS=5000 cargo test --release` mutates harder;
//! - `cargo test -- --ignored write_seeds` regenerates the seeds taken from
//!   the bundled rules' own test cases.

use lockpick_engine_fuzz as h;
use std::path::{Path, PathBuf};

type Harness = fn(&[u8]);

const TARGETS: &[(&str, Harness)] = &[
    ("sql_replay", h::sql_replay),
    ("lockfile", h::lockfile),
    ("rule_loader", h::rule_loader),
    ("secrets", h::secrets),
    ("safe_paths", h::safe_paths),
    ("scan_project", h::scan_project),
    ("fix_plan", h::fix_plan),
];

fn corpus_dir(target: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("corpus")
        .join(target)
}

fn seeds(target: &str) -> Vec<(String, Vec<u8>)> {
    let mut out: Vec<(String, Vec<u8>)> = std::fs::read_dir(corpus_dir(target))
        .unwrap_or_else(|e| panic!("corpus/{target}: {e}"))
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| {
            (
                e.file_name().to_string_lossy().into_owned(),
                std::fs::read(e.path()).unwrap(),
            )
        })
        .collect();
    out.sort();
    out
}

/// Runs one input, naming it if a property breaks.
fn run(target: &str, name: &str, f: Harness, data: &[u8]) {
    if std::panic::catch_unwind(|| f(data)).is_err() {
        let dir = std::env::temp_dir().join("lockpick-fuzz-failures");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join(format!("{target}-{name}"));
        let _ = std::fs::write(&path, data);
        panic!(
            "{target}: input {name} broke a property; saved to {} \
             (replay: cargo fuzz run {target} <file>)",
            path.display()
        );
    }
}

#[test]
fn replay_corpus() {
    for (target, f) in TARGETS {
        let seeds = seeds(target);
        assert!(!seeds.is_empty(), "corpus/{target} is empty");
        for (name, data) in &seeds {
            run(target, name, *f, data);
        }
    }
}

/// The words of `fuzz.dict`, in libFuzzer's format (`"..."` per line, with
/// `\xHH`, `\\` and `\"` escapes).
fn dict() -> Vec<Vec<u8>> {
    let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("fuzz.dict"))
        .expect("fuzz.dict");
    let mut out = Vec::new();
    for line in text.lines().map(str::trim) {
        let Some(body) = line.strip_prefix('"').and_then(|l| l.strip_suffix('"')) else {
            assert!(
                line.is_empty() || line.starts_with('#'),
                "fuzz.dict: {line}"
            );
            continue;
        };
        let (mut word, b) = (Vec::new(), body.as_bytes());
        let mut i = 0;
        while i < b.len() {
            match (b[i], b.get(i + 1)) {
                (b'\\', Some(b'x')) => {
                    let hex = std::str::from_utf8(&b[i + 2..i + 4]).unwrap();
                    word.push(u8::from_str_radix(hex, 16).unwrap());
                    i += 4;
                }
                (b'\\', Some(&c)) => {
                    word.push(c);
                    i += 2;
                }
                (c, _) => {
                    word.push(c);
                    i += 1;
                }
            }
        }
        out.push(word);
    }
    out
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

fn mutate(rng: &mut Rng, dict: &[Vec<u8>], seed: &[u8], other: &[u8]) -> Vec<u8> {
    let mut d = seed.to_vec();
    for _ in 0..1 + rng.below(4) {
        let at = rng.below(d.len() + 1);
        match rng.below(6) {
            0 if !d.is_empty() => {
                let i = rng.below(d.len());
                d[i] ^= 1 << rng.below(8);
            }
            1 => d.truncate(at),
            2 => {
                let w = &dict[rng.below(dict.len())];
                d.splice(at..at, w.iter().copied());
            }
            3 if !other.is_empty() => {
                let from = rng.below(other.len());
                let to = (from + rng.below(256)).min(other.len());
                d.splice(at..at, other[from..to].iter().copied());
            }
            4 if at < d.len() => {
                let to = (at + rng.below(64)).min(d.len());
                d.drain(at..to);
            }
            _ => d.insert(at.min(d.len()), rng.below(256) as u8),
        }
    }
    d
}

#[test]
fn mutation_smoke() {
    let iters: usize = std::env::var("LOCKPICK_FUZZ_ITERS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(40);
    let dict = dict();
    assert!(dict.len() > 20, "fuzz.dict has {} words", dict.len());
    for (t, (target, f)) in TARGETS.iter().enumerate() {
        let seeds = seeds(target);
        // The fix target writes real folders: give it a smaller share.
        let n = if *target == "fix_plan" {
            iters / 4
        } else {
            iters
        };
        let mut rng = Rng(0x9e3779b97f4a7c15 ^ (t as u64 + 1));
        for i in 0..n {
            let a = &seeds[rng.below(seeds.len())].1;
            let b = &seeds[rng.below(seeds.len())].1;
            let data = mutate(&mut rng, &dict, a, b);
            run(target, &format!("mutation-{i}"), *f, &data);
        }
    }
}

/// Regenerates `corpus/{scan_project,fix_plan,sql_replay,lockfile}/rule-*`
/// from the bundled rules' test cases (placeholders kept, never expanded).
#[test]
#[ignore]
fn write_seeds() {
    for t in ["scan_project", "fix_plan", "sql_replay", "lockfile"] {
        let dir = corpus_dir(t);
        std::fs::create_dir_all(&dir).unwrap();
        for e in std::fs::read_dir(&dir).unwrap().flatten() {
            if e.file_name().to_string_lossy().starts_with("rule-") {
                std::fs::remove_file(e.path()).unwrap();
            }
        }
    }
    let lockfiles = [
        "package-lock.json",
        "npm-shrinkwrap.json",
        "pnpm-lock.yaml",
        "yarn.lock",
        "bun.lock",
        "package.json",
    ];
    for rule in &lockpick_engine::builtin_rules().rules {
        let r = &rule.rule;
        let cases = r
            .tests
            .positive
            .iter()
            .map(|c| ("v", c))
            .chain(r.tests.negative.iter().map(|c| ("s", c)));
        // The rule itself, as a custom rule, run on its first positive case.
        let sample = r
            .tests
            .positive
            .first()
            .and_then(|c| c.files.iter().next())
            .map(|(p, c)| format!("{p}\n{c}"))
            .unwrap_or_default();
        let json = serde_json::to_string_pretty(std::slice::from_ref(r)).unwrap();
        std::fs::write(
            corpus_dir("rule_loader").join(format!("rule-{}", r.id.to_ascii_lowercase())),
            format!("{json}\n---8<---\n{sample}"),
        )
        .unwrap();
        // Seed names keep v (positive) and s (negative) so old seeds stay put.
        for (i, (kind, case)) in cases.enumerate() {
            let name = format!("rule-{}-{kind}{i}", r.id.to_ascii_lowercase());
            let multi: String = case
                .files
                .iter()
                .map(|(p, c)| format!("=== {p}\n{c}"))
                .collect();
            std::fs::write(corpus_dir("scan_project").join(&name), &multi).unwrap();
            if r.autofix.is_some() {
                std::fs::write(corpus_dir("fix_plan").join(&name), &multi).unwrap();
            }
            for (p, c) in &case.files {
                if p.ends_with(".sql") {
                    std::fs::write(corpus_dir("sql_replay").join(&name), c).unwrap();
                }
                let file = p.rsplit('/').next().unwrap_or(p);
                if let Some(k) = lockfiles.iter().position(|l| *l == file) {
                    let mut data = vec![k as u8];
                    data.extend_from_slice(c.as_bytes());
                    std::fs::write(corpus_dir("lockfile").join(&name), data).unwrap();
                }
            }
        }
    }
}

/// A harness that silently returns early tests nothing: make sure the fix
/// seeds really produce patches (and so exercise apply, re-plan and undo).
#[test]
fn fix_seeds_reach_the_fixers() {
    let mut patched = 0;
    for (_, data) in seeds("fix_plan") {
        let files = h::files(&h::text(&data).unwrap());
        let dir = tempfile::tempdir().unwrap();
        for (rel, content) in &files {
            lockpick_engine::safe_fs::write(dir.path(), rel, content).unwrap();
        }
        let report = lockpick_engine::scan(dir.path(), &Default::default()).unwrap();
        let plan = lockpick_engine::fix::plan(dir.path(), &report, &[]).unwrap();
        patched += usize::from(!plan.is_empty());
    }
    assert!(patched >= 8, "only {patched} fix seeds produce a patch");
}

/// The same for custom rules: the rule seeds must load and compile, or the
/// rule_loader target only ever tests the JSON parser.
#[test]
fn rule_seeds_compile() {
    let mut compiled = 0;
    for (_, data) in seeds("rule_loader") {
        let input = h::text(&data).unwrap();
        let json = input.split_once("\n---8<---\n").map_or(&*input, |(j, _)| j);
        let rules: Vec<lockpick_engine::rule::Rule> = match serde_json::from_str(json) {
            Ok(r) => r,
            Err(_) => continue,
        };
        compiled += usize::from(lockpick_engine::RuleSet::from_rules(rules).is_ok());
    }
    assert!(compiled >= 20, "only {compiled} rule seeds compile");
}
