// SPDX-License-Identifier: AGPL-3.0-only
//! Builds the compact OSV advisory base (M-O1) from OSV exports.
//!
//! ```text
//! lockpick-osvdb-build --input npm/ --input pypi/ \
//!     --out lockpick-osv.lpdb --out-top top.lpdb [--seed top-packages.txt]
//!     [--top 2000] [--generated <unix seconds>]
//! ```
//!
//! `--input` folders hold OSV JSON files (the unzipped `all.zip` of
//! https://osv-vulnerabilities.storage.googleapis.com/<ecosystem>/all.zip).
//! Next to each output it writes `<out>.comment`: the trusted comment the
//! signature must carry. It only builds: signing happens in its own step,
//! the only one that sees the key.
//!
//! The top snapshot (built into the binary) holds every advisory, malware
//! reports aside, of the `--top` packages ranked first: the `--seed` list in
//! its order, then the packages with the most advisories.

use anyhow::{bail, Context, Result};
use lockpick_engine::osvdb::{Advisory, Ecosystem, Kind, Snapshot};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Plan budgets: the full base under 15 MB, the built-in one up to 1 MB.
const MAX_FULL: usize = 15_000_000;
const MAX_TOP: usize = 1 << 20;

struct Args {
    inputs: Vec<PathBuf>,
    out: PathBuf,
    out_top: PathBuf,
    seed: Option<PathBuf>,
    top: usize,
    generated: u64,
}

fn args() -> Result<Args> {
    let mut a = Args {
        inputs: Vec::new(),
        out: PathBuf::new(),
        out_top: PathBuf::new(),
        seed: None,
        top: 2000,
        generated: std::env::var("SOURCE_DATE_EPOCH")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or_else(lockpick_engine::osvdb::now),
    };
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        let mut v = || it.next().with_context(|| format!("{k} needs a value"));
        match k.as_str() {
            "--input" => a.inputs.push(v()?.into()),
            "--out" => a.out = v()?.into(),
            "--out-top" => a.out_top = v()?.into(),
            "--seed" => a.seed = Some(v()?.into()),
            "--top" => a.top = v()?.parse()?,
            "--generated" => a.generated = v()?.parse()?,
            _ => bail!("unknown argument {k}"),
        }
    }
    if a.inputs.is_empty() || a.out.as_os_str().is_empty() || a.out_top.as_os_str().is_empty() {
        bail!("usage: lockpick-osvdb-build --input <dir>... --out <file> --out-top <file> [--seed <file>] [--top N] [--generated <unix>]");
    }
    Ok(a)
}

fn read_dir(dir: &Path, out: &mut Vec<Advisory>, files: &mut usize) -> Result<()> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .with_context(|| format!("reading {}", dir.display()))?
        .map(|e| e.map(|e| e.path()))
        .collect::<std::io::Result<_>>()?;
    entries.sort();
    for p in entries {
        let meta = std::fs::symlink_metadata(&p)?;
        if meta.is_dir() {
            read_dir(&p, out, files)?;
        } else if meta.is_file() && p.extension().is_some_and(|e| e == "json") {
            let text =
                std::fs::read_to_string(&p).with_context(|| format!("reading {}", p.display()))?;
            *files += 1;
            out.extend(lockpick_engine::osvdb::from_osv_json(&text));
        }
    }
    Ok(())
}

/// One advisory per id; a PYSEC/other entry that is an alias of a GitHub
/// advisory in the set goes (the GHSA one carries the severity).
fn dedupe(mut all: Vec<Advisory>, aliases: &HashMap<String, Vec<String>>) -> Vec<Advisory> {
    all.sort_by(|a, b| a.id.cmp(&b.id));
    all.dedup_by(|a, b| a.id == b.id);
    let ghsa: HashSet<String> = all
        .iter()
        .filter(|a| a.id.starts_with("GHSA-"))
        .map(|a| a.id.clone())
        .collect();
    all.retain(|a| {
        a.id.starts_with("GHSA-")
            || !aliases
                .get(&a.id)
                .is_some_and(|al| al.iter().any(|x| ghsa.contains(x)))
    });
    all
}

/// Aliases are not kept in the snapshot (only the CVE is), so they are
/// read once more for [`dedupe`].
fn aliases_of(dir: &Path, out: &mut HashMap<String, Vec<String>>) -> Result<()> {
    for e in std::fs::read_dir(dir)? {
        let p = e?.path();
        if p.is_dir() {
            aliases_of(&p, out)?;
        } else if p.extension().is_some_and(|e| e == "json") {
            let name = p.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            if name.starts_with("GHSA-") || name.starts_with("MAL-") {
                continue;
            }
            let text = std::fs::read_to_string(&p)?;
            #[derive(serde::Deserialize)]
            struct A {
                id: String,
                #[serde(default)]
                aliases: Vec<String>,
            }
            if let Ok(a) = serde_json::from_str::<A>(&text) {
                out.insert(a.id, a.aliases);
            }
        }
    }
    Ok(())
}

fn compress(raw: &[u8]) -> Vec<u8> {
    zstd::bulk::compress(raw, 19).expect("zstd compresses")
}

/// The `--top` packages: seed list first, then by number of advisories.
fn ranked(
    all: &[Advisory],
    seed: &[(Ecosystem, String)],
    top: usize,
) -> HashSet<(Ecosystem, String)> {
    let mut count: BTreeMap<(Ecosystem, String), usize> = BTreeMap::new();
    for a in all.iter().filter(|a| !a.id.starts_with("MAL-")) {
        for af in &a.affected {
            *count.entry((af.ecosystem, af.name.clone())).or_default() += 1;
        }
    }
    let mut order: Vec<(Ecosystem, String)> = seed
        .iter()
        .filter(|k| count.contains_key(*k))
        .cloned()
        .collect();
    let mut rest: Vec<(&(Ecosystem, String), &usize)> = count.iter().collect();
    rest.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    let mut seen: HashSet<(Ecosystem, String)> = order.iter().cloned().collect();
    for (k, _) in rest {
        if seen.insert(k.clone()) {
            order.push(k.clone());
        }
    }
    order.truncate(top);
    order.into_iter().collect()
}

fn top_snapshot(all: &[Advisory], keep: &HashSet<(Ecosystem, String)>, generated: u64) -> Snapshot {
    let advisories = all
        .iter()
        .filter(|a| !a.id.starts_with("MAL-"))
        .filter_map(|a| {
            let affected: Vec<_> = a
                .affected
                .iter()
                .filter(|af| keep.contains(&(af.ecosystem, af.name.clone())))
                .cloned()
                .collect();
            (!affected.is_empty()).then(|| Advisory {
                affected,
                ..a.clone()
            })
        })
        .collect();
    Snapshot {
        generated,
        kind: Kind::Top,
        advisories,
    }
}

/// `npm:next` / `pypi:django` per line; `#` comments.
fn read_seed(p: &Path) -> Result<Vec<(Ecosystem, String)>> {
    let text = std::fs::read_to_string(p).with_context(|| format!("reading {}", p.display()))?;
    let mut out = Vec::new();
    for (n, l) in text.lines().enumerate() {
        let l = l.split('#').next().unwrap_or("").trim();
        if l.is_empty() {
            continue;
        }
        let (eco, name) = match l.split_once(':') {
            Some(("npm", n)) => (Ecosystem::Npm, n),
            Some(("pypi", n)) => (Ecosystem::PyPI, n),
            _ => bail!(
                "{}:{}: expected npm:<name> or pypi:<name>",
                p.display(),
                n + 1
            ),
        };
        out.push((eco, eco.normalize(name)));
    }
    Ok(out)
}

fn write(path: &Path, snap: &Snapshot, max: usize) -> Result<usize> {
    let bytes = snap.to_file(compress);
    // What the client will do with it.
    let back = Snapshot::decode(&bytes)?;
    if &back != snap {
        bail!("{} does not read back", path.display());
    }
    if bytes.len() > max {
        bail!(
            "{} would be {} bytes, over its budget of {max}",
            path.display(),
            bytes.len()
        );
    }
    std::fs::write(path, &bytes).with_context(|| format!("writing {}", path.display()))?;
    let mut comment = path.as_os_str().to_owned();
    comment.push(".comment");
    std::fs::write(PathBuf::from(comment), snap.trusted_comment())?;
    Ok(bytes.len())
}

fn main() -> Result<()> {
    let a = args()?;
    let mut all = Vec::new();
    let mut files = 0;
    let mut aliases = HashMap::new();
    for dir in &a.inputs {
        read_dir(dir, &mut all, &mut files)?;
        aliases_of(dir, &mut aliases)?;
    }
    let all = dedupe(all, &aliases);
    if all.is_empty() {
        bail!("no npm or PyPI advisory in the input");
    }
    let full = Snapshot {
        generated: a.generated,
        kind: Kind::Full,
        advisories: all,
    };
    let full_size = write(&a.out, &full, MAX_FULL)?;
    let seed = match &a.seed {
        Some(p) => read_seed(p)?,
        None => Vec::new(),
    };
    let keep = ranked(&full.advisories, &seed, a.top);
    let top = top_snapshot(&full.advisories, &keep, a.generated);
    let top_size = write(&a.out_top, &top, MAX_TOP)?;
    let mal = full
        .advisories
        .iter()
        .filter(|x| x.id.starts_with("MAL-"))
        .count();
    println!(
        "{files} OSV files -> full: {} advisories ({mal} malware reports), {full_size} bytes; top: {} packages, {} advisories, {top_size} bytes; generated {} ({})",
        full.advisories.len(),
        keep.len(),
        top.advisories.len(),
        a.generated,
        full.date(),
    );
    Ok(())
}
