// SPDX-License-Identifier: AGPL-3.0-only
//! The OSV advisory base (M-O1): compact, signed, updatable.
//!
//! **Format.** A snapshot file is `LPDB`, one format byte, then a zstd frame
//! holding the [`Snapshot`] in postcard. Only what matching needs is kept:
//! the advisory id, its CVE, a one-line summary, the severity and, per
//! affected npm or PyPI package, the affected ranges (`introduced`, `fixed`,
//! `last_affected`). Explicit version lists are kept only when an entry has
//! no range. The enums below are encoded by position: add variants at the
//! end, and bump [`FORMAT`] for anything else.
//!
//! **Signature.** Each published snapshot comes with a minisign signature
//! (`.minisig`) whose *trusted* comment is
//! `lockpick-osv-db format=1 kind=full generated=<unix seconds>`: it is
//! covered by the signature, must match the snapshot's own header, and can
//! never be read as a release signature (`lockpick vX.Y.Z SHA256SUMS`) or
//! the other way round. [`verify`] checks the signature *before* decoding a
//! single byte, so nothing unsigned reaches the decompressor or the parser.
//!
//! **Fail closed.** An installed base that does not verify is never used
//! (the scan falls back to the base built into the binary and says so), and
//! `lockpick db update` keeps the previous base when a download does not
//! verify or is older than what is installed (a replayed old snapshot).
//!
//! The binary carries a "top packages" snapshot (`data/osv/top.lpdb`,
//! under 1 MB) so a fresh install already knows the advisories that matter
//! most; `lockpick db update` installs the full one.

use crate::model::{AdvisoryDbInfo, DbSource, Severity};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The key published snapshots must be signed with: the official release
/// key (minisign, Ed25519, key id C02DE9E95179E4D2), the same one
/// `lockpick update` trusts. The trusted comment keeps the two uses apart.
pub const DB_PUBLIC_KEY: &str = "RWTS5HlR6ektwBx9vvR4GweEQz/idn22NTeJliehDGUr1mNCSKc9pygS";

/// Where `lockpick db update` downloads from.
pub const DB_URL: &str =
    "https://github.com/lockpickhq/lockpick/releases/download/osv-db/lockpick-osv.lpdb";

const MAGIC: &[u8; 4] = b"LPDB";
/// Bumped whenever the encoding changes incompatibly.
pub const FORMAT: u8 = 1;
/// No snapshot file is larger than this (the full base is about 10 MB).
pub const MAX_FILE: u64 = 32 << 20;
/// No snapshot decompresses to more than this (a zstd bomb stops here).
const MAX_DECODED: u64 = 512 << 20;
/// A signature file is a few hundred bytes.
pub const MAX_SIG: u64 = 4 << 10;
const COMMENT_PREFIX: &str = "lockpick-osv-db";
/// Signed snapshots dated further ahead than this are refused.
const CLOCK_SKEW: u64 = 2 * 24 * 60 * 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Ecosystem {
    Npm,
    PyPI,
}

impl Ecosystem {
    pub fn from_osv(s: &str) -> Option<Self> {
        match s {
            "npm" => Some(Ecosystem::Npm),
            "PyPI" => Some(Ecosystem::PyPI),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Ecosystem::Npm => "npm",
            Ecosystem::PyPI => "PyPI",
        }
    }

    /// The form names are compared in: npm names as-is, PyPI names
    /// normalized (PEP 503: lower case, runs of `-_.` become `-`).
    pub fn normalize(self, name: &str) -> String {
        match self {
            Ecosystem::Npm => name.to_string(),
            Ecosystem::PyPI => {
                let mut out = String::with_capacity(name.len());
                let mut sep = false;
                for c in name.trim().chars() {
                    if matches!(c, '-' | '_' | '.') {
                        sep = true;
                    } else {
                        if sep && !out.is_empty() {
                            out.push('-');
                        }
                        sep = false;
                        out.push(c.to_ascii_lowercase());
                    }
                }
                out
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Event {
    Introduced(String),
    Fixed(String),
    LastAffected(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Affected {
    pub ecosystem: Ecosystem,
    /// Normalized with [`Ecosystem::normalize`].
    pub name: String,
    /// Each range is one list of events, in order.
    pub ranges: Vec<Vec<Event>>,
    /// Explicitly affected versions, only when there is no range.
    pub versions: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Advisory {
    pub id: String,
    /// The CVE alias, when there is one.
    pub cve: Option<String>,
    pub summary: String,
    /// 0 info, 1 low, 2 medium, 3 high, 4 critical.
    pub severity: u8,
    pub affected: Vec<Affected>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    /// Every npm and PyPI advisory (`lockpick db update`).
    Full,
    /// The most used packages only (built into the binary).
    Top,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Full => "full",
            Kind::Top => "top",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    /// When the snapshot was built (Unix seconds, UTC).
    pub generated: u64,
    pub kind: Kind,
    pub advisories: Vec<Advisory>,
}

impl Advisory {
    pub fn severity(&self) -> Severity {
        match self.severity {
            0 => Severity::Info,
            1 => Severity::Low,
            3 => Severity::High,
            4 => Severity::Critical,
            _ => Severity::Medium,
        }
    }

    /// The CVE alias if there is one, else the advisory id.
    pub fn display_id(&self) -> &str {
        self.cve.as_deref().unwrap_or(&self.id)
    }
}

pub fn severity_code(s: Severity) -> u8 {
    match s {
        Severity::Info => 0,
        Severity::Low => 1,
        Severity::Medium => 2,
        Severity::High => 3,
        Severity::Critical => 4,
    }
}

// ---------------------------------------------------------------- versions

/// A PEP 440 version, ordered as `packaging` orders them. The local part
/// (`+abc`) is ignored.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PyVersion {
    epoch: u64,
    /// Without trailing zeros: `1.0` == `1.0.0`.
    release: Vec<u64>,
    /// (0, ..) a dev release with no pre/post; (1, letter, n) a pre-release;
    /// (2, ..) none.
    pre: (u8, u8, u64),
    post: Option<u64>,
    /// (false, n) a dev release; (true, 0) none.
    dev: (bool, u64),
}

impl PyVersion {
    pub fn parse(s: &str) -> Option<PyVersion> {
        static RE: OnceLock<regex::Regex> = OnceLock::new();
        let re = RE.get_or_init(|| {
            regex::Regex::new(
                r"^v?(?:(?P<epoch>[0-9]+)!)?(?P<release>[0-9]+(?:\.[0-9]+)*)(?:[-_.]?(?P<pre_l>alpha|a|beta|b|preview|pre|c|rc)[-_.]?(?P<pre_n>[0-9]+)?)?(?:-(?P<post_n1>[0-9]+)|[-_.]?(?:post|rev|r)[-_.]?(?P<post_n2>[0-9]+)?(?P<post_l>))?(?:[-_.]?(?P<dev_l>dev)[-_.]?(?P<dev_n>[0-9]+)?)?(?:\+[a-z0-9]+(?:[-_.][a-z0-9]+)*)?$",
            )
            .expect("PEP 440 pattern")
        });
        let s = s.trim().to_ascii_lowercase();
        if s.len() > 64 {
            return None;
        }
        let c = re.captures(&s)?;
        let num = |n: &str| n.parse::<u64>().ok();
        let epoch = match c.name("epoch") {
            Some(e) => num(e.as_str())?,
            None => 0,
        };
        let mut release = c["release"]
            .split('.')
            .map(num)
            .collect::<Option<Vec<u64>>>()?;
        while release.len() > 1 && release.last() == Some(&0) {
            release.pop();
        }
        let pre = match c.name("pre_l") {
            Some(l) => {
                let letter = match l.as_str() {
                    "a" | "alpha" => 0,
                    "b" | "beta" => 1,
                    _ => 2,
                };
                let n = match c.name("pre_n") {
                    Some(n) => num(n.as_str())?,
                    None => 0,
                };
                Some((letter, n))
            }
            None => None,
        };
        let post = if let Some(n) = c.name("post_n1") {
            Some(num(n.as_str())?)
        } else if c.name("post_l").is_some() {
            match c.name("post_n2") {
                Some(n) => Some(num(n.as_str())?),
                None => Some(0),
            }
        } else {
            None
        };
        let dev = match c.name("dev_l") {
            Some(_) => Some(match c.name("dev_n") {
                Some(n) => num(n.as_str())?,
                None => 0,
            }),
            None => None,
        };
        Some(PyVersion {
            epoch,
            release,
            pre: match (pre, post, dev) {
                (Some((l, n)), _, _) => (1, l, n),
                (None, None, Some(_)) => (0, 0, 0),
                _ => (2, 0, 0),
            },
            post,
            dev: match dev {
                Some(n) => (false, n),
                None => (true, 0),
            },
        })
    }
}

/// A version as npm orders it (semver; `0` is 0.0.0).
pub fn npm_version(s: &str) -> Option<semver::Version> {
    if s == "0" {
        return Some(semver::Version::new(0, 0, 0));
    }
    semver::Version::parse(s.trim().trim_start_matches('v')).ok()
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AnyVersion {
    Npm(semver::Version),
    Py(PyVersion),
}

pub fn parse_version(eco: Ecosystem, s: &str) -> Option<AnyVersion> {
    match eco {
        Ecosystem::Npm => npm_version(s).map(AnyVersion::Npm),
        Ecosystem::PyPI => PyVersion::parse(s).map(AnyVersion::Py),
    }
}

impl Affected {
    /// Is `raw` affected? `Some(fixed)` when it is, with the first fixed
    /// version above it when one is listed.
    pub fn check(&self, raw: &str) -> Option<Option<String>> {
        let eco = self.ecosystem;
        let v = parse_version(eco, raw)?;
        if self.versions.iter().any(|x| x == raw) {
            return Some(None);
        }
        for r in &self.ranges {
            let mut intro: Option<AnyVersion> = None;
            for e in r {
                match e {
                    Event::Introduced(i) => {
                        if let Some(i) = parse_version(eco, i) {
                            intro = Some(i);
                        }
                    }
                    Event::Fixed(f) => {
                        if let (Some(fv), Some(i)) = (parse_version(eco, f), intro.take()) {
                            if v >= i && v < fv {
                                return Some(Some(f.clone()));
                            }
                        }
                    }
                    Event::LastAffected(l) => {
                        if let (Some(lv), Some(i)) = (parse_version(eco, l), intro.take()) {
                            if v >= i && v <= lv {
                                return Some(None);
                            }
                        }
                    }
                }
            }
            if let Some(i) = intro {
                if v >= i {
                    return Some(None);
                }
            }
        }
        None
    }
}

// ---------------------------------------------------------------- OSV JSON

#[derive(Deserialize)]
struct OsvEntry {
    id: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    details: String,
    #[serde(default)]
    aliases: Vec<String>,
    #[serde(default)]
    withdrawn: Option<String>,
    #[serde(default)]
    affected: Vec<OsvAffected>,
    #[serde(default)]
    database_specific: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct OsvAffected {
    package: Option<OsvPackage>,
    #[serde(default)]
    ranges: Vec<OsvRange>,
    #[serde(default)]
    versions: Vec<String>,
}

#[derive(Deserialize)]
struct OsvPackage {
    ecosystem: String,
    name: String,
}

#[derive(Deserialize)]
struct OsvRange {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    events: Vec<serde_json::Map<String, serde_json::Value>>,
}

/// Longest summary kept, in characters.
const SUMMARY: usize = 160;

fn short(s: &str) -> String {
    let line = s
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("");
    if line.chars().count() <= SUMMARY {
        line.to_string()
    } else {
        let mut out: String = line.chars().take(SUMMARY - 1).collect();
        out.push('…');
        out
    }
}

impl OsvEntry {
    fn compact(self) -> Option<Advisory> {
        if self.withdrawn.is_some() {
            return None;
        }
        let affected: Vec<Affected> = self
            .affected
            .into_iter()
            .filter_map(|a| {
                let p = a.package?;
                let eco = Ecosystem::from_osv(&p.ecosystem)?;
                let ranges: Vec<Vec<Event>> = a
                    .ranges
                    .into_iter()
                    .filter(|r| r.kind == "SEMVER" || r.kind == "ECOSYSTEM")
                    .map(|r| {
                        r.events
                            .into_iter()
                            .filter_map(|e| {
                                let (k, v) = e.into_iter().next()?;
                                let v = v.as_str()?.to_string();
                                match k.as_str() {
                                    "introduced" => Some(Event::Introduced(v)),
                                    "fixed" => Some(Event::Fixed(v)),
                                    "last_affected" => Some(Event::LastAffected(v)),
                                    _ => None,
                                }
                            })
                            .collect::<Vec<_>>()
                    })
                    .filter(|r| !r.is_empty())
                    .collect();
                let versions = if ranges.is_empty() {
                    a.versions
                } else {
                    Vec::new()
                };
                (!ranges.is_empty() || !versions.is_empty()).then(|| Affected {
                    ecosystem: eco,
                    name: eco.normalize(&p.name),
                    ranges,
                    versions,
                })
            })
            .collect();
        if affected.is_empty() {
            return None;
        }
        let severity = if self.id.starts_with("MAL-") {
            // A malicious package: installing it is the compromise.
            Severity::Critical
        } else {
            self.database_specific
                .as_ref()
                .and_then(|d| d.get("severity"))
                .and_then(|s| s.as_str())
                .and_then(|s| s.parse().ok())
                .unwrap_or(Severity::Medium)
        };
        let summary = if self.summary.trim().is_empty() {
            short(&self.details)
        } else {
            short(&self.summary)
        };
        Some(Advisory {
            cve: self.aliases.into_iter().find(|a| a.starts_with("CVE-")),
            id: self.id,
            summary,
            severity: severity_code(severity),
            affected,
        })
    }
}

/// The npm and PyPI advisories in one OSV JSON document (an entry or a
/// list of entries); anything else reads as none.
pub fn from_osv_json(text: &str) -> Vec<Advisory> {
    if let Ok(a) = serde_json::from_str::<OsvEntry>(text) {
        return a.compact().into_iter().collect();
    }
    serde_json::from_str::<Vec<OsvEntry>>(text)
        .unwrap_or_default()
        .into_iter()
        .filter_map(OsvEntry::compact)
        .collect()
}

// ---------------------------------------------------------------- files

impl Snapshot {
    /// What the signature's trusted comment must say.
    pub fn trusted_comment(&self) -> String {
        format!(
            "{COMMENT_PREFIX} format={FORMAT} kind={} generated={}",
            self.kind.name(),
            self.generated
        )
    }

    /// The uncompressed payload (postcard).
    pub fn to_postcard(&self) -> Vec<u8> {
        postcard::to_allocvec(self).expect("a snapshot always serializes")
    }

    /// The file: header and `compress(payload)`, which must be a zstd frame.
    pub fn to_file(&self, compress: impl FnOnce(&[u8]) -> Vec<u8>) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        out.push(FORMAT);
        out.extend(compress(&self.to_postcard()));
        out
    }

    /// Reads a snapshot file. Only call this on bytes whose signature was
    /// checked ([`verify`]) or that are built into the binary.
    pub fn decode(bytes: &[u8]) -> Result<Snapshot> {
        Snapshot::decode_within(bytes, MAX_DECODED)
    }

    fn decode_within(bytes: &[u8], max_decoded: u64) -> Result<Snapshot> {
        if bytes.len() as u64 > MAX_FILE {
            bail!("the advisory base is larger than {} MiB", MAX_FILE >> 20);
        }
        let body = bytes
            .strip_prefix(MAGIC.as_slice())
            .context("not a lockpick advisory base")?;
        let (&format, frame) = body.split_first().context("truncated advisory base")?;
        if format != FORMAT {
            bail!("advisory base format {format}; this lockpick reads format {FORMAT} (run lockpick update)");
        }
        let mut decoder = ruzstd::decoding::StreamingDecoder::new(frame)
            .map_err(|e| anyhow::anyhow!("advisory base is not zstd: {e}"))?;
        let mut raw = Vec::new();
        (&mut decoder)
            .take(max_decoded + 1)
            .read_to_end(&mut raw)
            .context("decompressing the advisory base")?;
        if raw.len() as u64 > max_decoded {
            bail!(
                "the advisory base decompresses to more than {} MiB",
                max_decoded >> 20
            );
        }
        let snap: Snapshot = postcard::from_bytes(&raw).context("reading the advisory base")?;
        Ok(snap)
    }

    /// `YYYY-MM-DD` of [`Snapshot::generated`].
    pub fn date(&self) -> String {
        date(self.generated)
    }
}

/// `YYYY-MM-DD` (UTC) of a Unix time.
pub fn date(unix: u64) -> String {
    let (y, m, d) = crate::fix::civil_from_days((unix / 86_400) as i64);
    format!("{y:04}-{m:02}-{d:02}")
}

pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Parses `lockpick-osv-db format=1 kind=<k> generated=<n>`, strictly.
fn parse_comment(c: &str) -> Result<(Kind, u64)> {
    let bad = || anyhow::anyhow!("the signature is not for an advisory base: {c:?}");
    let mut it = c.split(' ');
    if it.next() != Some(COMMENT_PREFIX) || it.next() != Some(&format!("format={FORMAT}")) {
        return Err(bad());
    }
    let kind = match it.next() {
        Some("kind=full") => Kind::Full,
        Some("kind=top") => Kind::Top,
        _ => return Err(bad()),
    };
    let generated = it
        .next()
        .and_then(|g| g.strip_prefix("generated="))
        .filter(|g| !g.is_empty() && g.len() <= 12 && g.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|g| g.parse::<u64>().ok())
        .ok_or_else(bad)?;
    if it.next().is_some() {
        return Err(bad());
    }
    Ok((kind, generated))
}

/// Checks `minisig` over `bytes` with `public_key`, then decodes. Refuses
/// (never repairs, never skips): a bad key, a signature that does not
/// match, a legacy (non-prehashed) signature, a trusted comment that is not
/// an advisory base's, a header that disagrees with the comment, or a date
/// in the future.
pub fn verify(bytes: &[u8], minisig: &str, public_key: &str) -> Result<Snapshot> {
    if bytes.len() as u64 > MAX_FILE || minisig.len() as u64 > MAX_SIG {
        bail!("the advisory base or its signature is too large");
    }
    let pk = minisign_verify::PublicKey::from_base64(public_key.trim())
        .map_err(|e| anyhow::anyhow!("bad public key: {e}"))?;
    let sig = minisign_verify::Signature::decode(minisig).map_err(|e| {
        anyhow::anyhow!("the advisory base signature is not a minisign signature: {e}")
    })?;
    pk.verify(bytes, &sig, false)
        .map_err(|_| anyhow::anyhow!("the advisory base does not match its signature"))?;
    let (kind, generated) = parse_comment(sig.trusted_comment())?;
    if generated > now() + CLOCK_SKEW {
        bail!(
            "the advisory base is dated in the future ({})",
            date(generated)
        );
    }
    let snap = Snapshot::decode(bytes)?;
    if snap.kind != kind || snap.generated != generated {
        bail!("the advisory base does not match its signed comment");
    }
    Ok(snap)
}

// ---------------------------------------------------------------- install

const STORE_MAGIC: &[u8; 4] = b"LPSG";
const STORE_NAME: &str = "osv.lpdb";

/// `<system cache folder>/lockpick/osv`, e.g. `~/.cache/lockpick/osv` on
/// Linux, `~/Library/Caches/lockpick/osv` on macOS and
/// `%LOCALAPPDATA%\lockpick\osv` on Windows.
pub fn default_dir() -> Option<PathBuf> {
    dirs::cache_dir().map(|d| d.join("lockpick").join("osv"))
}

pub fn store_path(dir: &Path) -> PathBuf {
    dir.join(STORE_NAME)
}

/// Saves a verified base with its signature, as one file renamed into
/// place, so a reader sees either the old pair or the new one.
pub fn store(dir: &Path, bytes: &[u8], minisig: &str) -> Result<PathBuf> {
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let mut out = STORE_MAGIC.to_vec();
    out.extend((minisig.len() as u32).to_le_bytes());
    out.extend(minisig.as_bytes());
    out.extend(bytes);
    let path = store_path(dir);
    let mut tmp = tempfile::Builder::new()
        .prefix(".osv-")
        .tempfile_in(dir)
        .with_context(|| format!("writing to {}", dir.display()))?;
    std::io::Write::write_all(&mut tmp, &out)?;
    tmp.as_file().sync_all()?;
    tmp.persist(&path)
        .map_err(|e| e.error)
        .with_context(|| format!("saving {}", path.display()))?;
    Ok(path)
}

/// The base `lockpick db update` installed: `Ok(None)` when there is none,
/// an error when there is one that does not verify (it is not used).
pub fn load_installed(dir: &Path, public_key: &str) -> Result<Option<Snapshot>> {
    let path = store_path(dir);
    let meta = match std::fs::symlink_metadata(&path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
    };
    if !meta.is_file() || meta.len() > MAX_FILE + MAX_SIG + 8 {
        bail!("{} is not an advisory base", path.display());
    }
    let buf = std::fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
    let rest = buf
        .strip_prefix(STORE_MAGIC.as_slice())
        .with_context(|| format!("{} is not an advisory base", path.display()))?;
    let (len, rest) = rest
        .split_at_checked(4)
        .context("truncated advisory base")?;
    let len = u32::from_le_bytes(len.try_into().expect("4 bytes")) as usize;
    if len as u64 > MAX_SIG {
        bail!("{}: signature too large", path.display());
    }
    let (sig, bytes) = rest
        .split_at_checked(len)
        .context("truncated advisory base")?;
    let sig = std::str::from_utf8(sig).context("the stored signature is not text")?;
    verify(bytes, sig, public_key)
        .with_context(|| format!("{} does not verify", path.display()))
        .map(Some)
}

/// What [`install`] did.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Installed {
        generated: u64,
        advisories: usize,
        previous: Option<u64>,
    },
    /// The offered base is the one installed.
    UpToDate { generated: u64 },
}

/// Verifies `bytes` with `minisig` and installs it in `dir`, unless it is
/// not newer than what is there (or than the built-in base): an old base
/// offered again is a replay. Nothing is written unless every check passes.
/// `lockpick db update` and the desktop app's "Update base" both call this.
pub fn install(dir: &Path, public_key: &str, bytes: &[u8], minisig: &str) -> Result<Outcome> {
    let snap = verify(bytes, minisig, public_key)?;
    if snap.kind != Kind::Full {
        bail!("this is the {} base, not the full one", snap.kind.name());
    }
    // A broken or missing install is replaced by any valid base.
    let previous = match load_installed(dir, public_key) {
        Ok(Some(s)) => Some(s.generated),
        Ok(None) | Err(_) => None,
    };
    if let Some(p) = previous {
        if snap.generated == p {
            return Ok(Outcome::UpToDate { generated: p });
        }
        if snap.generated < p {
            bail!(
                "the offered base ({}) is older than the installed one ({}); refusing to go back",
                date(snap.generated),
                date(p)
            );
        }
    }
    let builtin = embedded().generated;
    if snap.generated < builtin {
        bail!(
            "the offered base ({}) is older than the one built into this lockpick ({})",
            date(snap.generated),
            date(builtin)
        );
    }
    store(dir, bytes, minisig)?;
    Ok(Outcome::Installed {
        generated: snap.generated,
        advisories: snap.advisories.len(),
        previous,
    })
}

// ---------------------------------------------------------------- the base

/// The top-packages snapshot built into the binary.
pub fn embedded() -> &'static Snapshot {
    static SNAP: OnceLock<Snapshot> = OnceLock::new();
    SNAP.get_or_init(|| {
        let mut s =
            Snapshot::decode(crate::embedded::OSV_TOP).expect("the built-in advisory base decodes");
        // The curated advisories next to it (data/osv/*.json).
        for (_, t) in crate::embedded::OSV_FILES {
            for a in from_osv_json(t) {
                if !s.advisories.iter().any(|x| x.id == a.id) {
                    s.advisories.push(a);
                }
            }
        }
        s
    })
}

/// The base a scan matches against, for the report: the installed full
/// base when there is one, else the built-in one.
pub fn info(installed: Option<&AdvisoryDb>) -> AdvisoryDbInfo {
    let (db, source) = match installed {
        Some(db) => (db, DbSource::Downloaded),
        None => (bundled_db(), DbSource::Bundled),
    };
    AdvisoryDbInfo {
        date: date(db.generated),
        generated: db.generated,
        advisories: db.len(),
        source,
    }
}

/// Advisories indexed by package, for lookups.
pub struct AdvisoryDb {
    pub generated: u64,
    pub kind: Kind,
    advisories: Vec<Advisory>,
    by_name: HashMap<(Ecosystem, String), Vec<(u32, u32)>>,
}

impl std::fmt::Debug for AdvisoryDb {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdvisoryDb")
            .field("generated", &self.generated)
            .field("kind", &self.kind)
            .field("advisories", &self.advisories.len())
            .finish()
    }
}

impl AdvisoryDb {
    pub fn new(snapshot: Snapshot) -> Self {
        let mut by_name: HashMap<(Ecosystem, String), Vec<(u32, u32)>> = HashMap::new();
        for (ai, a) in snapshot.advisories.iter().enumerate() {
            for (fi, af) in a.affected.iter().enumerate() {
                by_name
                    .entry((af.ecosystem, af.name.clone()))
                    .or_default()
                    .push((ai as u32, fi as u32));
            }
        }
        AdvisoryDb {
            generated: snapshot.generated,
            kind: snapshot.kind,
            advisories: snapshot.advisories,
            by_name,
        }
    }

    pub fn from_advisories(advisories: Vec<Advisory>) -> Self {
        AdvisoryDb::new(Snapshot {
            generated: 0,
            kind: Kind::Full,
            advisories,
        })
    }

    pub fn len(&self) -> usize {
        self.advisories.len()
    }

    pub fn is_empty(&self) -> bool {
        self.advisories.is_empty()
    }

    /// Advisories affecting `name@version`, with the fixed version.
    pub fn lookup(
        &self,
        eco: Ecosystem,
        name: &str,
        version: &str,
    ) -> Vec<(&Advisory, Option<String>)> {
        let key = (eco, eco.normalize(name));
        let mut out: Vec<(&Advisory, Option<String>)> = Vec::new();
        for &(ai, fi) in self.by_name.get(&key).map(|v| v.as_slice()).unwrap_or(&[]) {
            let adv = &self.advisories[ai as usize];
            if out.iter().any(|(a, _)| a.id == adv.id) {
                continue;
            }
            if let Some(fixed) = adv.affected[fi as usize].check(version) {
                out.push((adv, fixed));
            }
        }
        out
    }
}

/// The base built into the binary, indexed.
pub fn bundled_db() -> &'static AdvisoryDb {
    static DB: OnceLock<AdvisoryDb> = OnceLock::new();
    DB.get_or_init(|| AdvisoryDb::new(embedded().clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn py(s: &str) -> PyVersion {
        PyVersion::parse(s).unwrap_or_else(|| panic!("{s}"))
    }

    #[test]
    fn pep440_orders_like_packaging() {
        let ordered = [
            "1.0.dev0",
            "1.0a1",
            "1.0a2.dev1",
            "1.0a2",
            "1.0b1",
            "1.0rc1",
            "1.0",
            "1.0.post1.dev0",
            "1.0.post1",
            "1.1",
            "1.10",
            "2!0.1",
        ];
        for w in ordered.windows(2) {
            assert!(py(w[0]) < py(w[1]), "{} < {}", w[0], w[1]);
        }
        assert_eq!(py("1.0"), py("1.0.0"));
        assert_eq!(py("1.0-1"), py("1.0.post1"));
        assert_eq!(py("1.0ALPHA1"), py("1.0a1"));
        assert_eq!(py("v2.0+local.7"), py("2.0"));
        for bad in ["", "abc", "1..0", "1.0-", "99999999999999999999999"] {
            assert!(PyVersion::parse(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn pypi_names_normalize() {
        assert_eq!(
            Ecosystem::PyPI.normalize("Django_REST.framework"),
            "django-rest-framework"
        );
        assert_eq!(Ecosystem::PyPI.normalize("a--b"), "a-b");
        assert_eq!(Ecosystem::Npm.normalize("@Scope/x"), "@Scope/x");
    }

    const OSV: &str = r#"[
      {"id":"GHSA-aaaa","summary":"Bad thing","aliases":["CVE-2025-1"],
       "database_specific":{"severity":"HIGH"},
       "affected":[{"package":{"ecosystem":"PyPI","name":"Django"},
         "ranges":[{"type":"ECOSYSTEM","events":[{"introduced":"4.0"},{"fixed":"4.2.1"}]},
                   {"type":"GIT","events":[{"introduced":"abc"}]}],
         "versions":["4.0","4.1"]}]},
      {"id":"MAL-1","summary":"","details":"\n  Malicious code in evil-pkg (npm)\nmore",
       "affected":[{"package":{"ecosystem":"npm","name":"evil-pkg"},
         "ranges":[{"type":"SEMVER","events":[{"introduced":"0"}]}]}]},
      {"id":"GHSA-gone","withdrawn":"2025-01-01T00:00:00Z","affected":[{"package":{"ecosystem":"npm","name":"x"},"versions":["1.0.0"]}]},
      {"id":"RUSTSEC-1","affected":[{"package":{"ecosystem":"crates.io","name":"x"},"versions":["1.0.0"]}]}
    ]"#;

    #[test]
    fn osv_json_compacts_to_ranges() {
        let advs = from_osv_json(OSV);
        assert_eq!(advs.len(), 2, "withdrawn and other ecosystems are dropped");
        let d = &advs[0];
        assert_eq!(d.display_id(), "CVE-2025-1");
        assert_eq!(d.severity(), Severity::High);
        assert_eq!(d.affected[0].name, "django");
        assert_eq!(d.affected[0].ranges.len(), 1, "GIT ranges are dropped");
        assert!(
            d.affected[0].versions.is_empty(),
            "lists only without ranges"
        );
        let m = &advs[1];
        assert_eq!(m.severity(), Severity::Critical);
        assert_eq!(m.summary, "Malicious code in evil-pkg (npm)");

        let db = AdvisoryDb::from_advisories(advs);
        assert_eq!(
            db.lookup(Ecosystem::PyPI, "DJANGO", "4.1.3")[0]
                .1
                .as_deref(),
            Some("4.2.1")
        );
        assert!(db.lookup(Ecosystem::PyPI, "django", "4.2.1").is_empty());
        assert!(db.lookup(Ecosystem::PyPI, "django", "3.2").is_empty());
        assert!(db.lookup(Ecosystem::PyPI, "django", "4.0rc1").is_empty());
        assert_eq!(db.lookup(Ecosystem::Npm, "evil-pkg", "9.9.9").len(), 1);
        assert!(db.lookup(Ecosystem::Npm, "django", "4.1").is_empty());
    }

    fn sample() -> Snapshot {
        Snapshot {
            generated: 1_764_900_000,
            kind: Kind::Full,
            advisories: from_osv_json(OSV),
        }
    }

    fn zstd(raw: &[u8]) -> Vec<u8> {
        ruzstd::encoding::compress_to_vec(raw, ruzstd::encoding::CompressionLevel::Fastest)
    }

    /// A fresh key pair and a signer, as the release machine would sign.
    fn keypair() -> (String, impl Fn(&[u8], &str) -> String) {
        let kp = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
        let pk = kp.pk.to_base64();
        let sk = kp.sk;
        let sign = move |data: &[u8], comment: &str| {
            minisign::sign(
                None,
                &sk,
                std::io::Cursor::new(data),
                Some(comment),
                Some("x"),
            )
            .unwrap()
            .to_string()
        };
        (pk, sign)
    }

    #[test]
    fn a_signed_snapshot_round_trips() {
        let snap = sample();
        let file = snap.to_file(zstd);
        let (pk, sign) = keypair();
        let sig = sign(&file, &snap.trusted_comment());
        assert_eq!(verify(&file, &sig, &pk).unwrap(), snap);
        assert_eq!(snap.date(), "2025-12-05");
    }

    #[test]
    fn anything_not_signed_right_is_refused() {
        let snap = sample();
        let file = snap.to_file(zstd);
        let (pk, sign) = keypair();
        let comment = snap.trusted_comment();
        let sig = sign(&file, &comment);

        // One flipped byte in the base.
        let mut altered = file.clone();
        let last = altered.len() - 1;
        altered[last] ^= 1;
        assert!(verify(&altered, &sig, &pk).is_err());
        // Another key (the official one, here: nobody but the release
        // machine can sign for it).
        assert!(verify(&file, &sig, DB_PUBLIC_KEY).is_err());
        // The signed comment edited (claims a newer date).
        let forged = sig.replace(&comment, &comment.replace("1764900000", "1764999999"));
        assert_ne!(forged, sig);
        assert!(verify(&file, &forged, &pk).is_err());
        // A real signature, but over a release's SHA256SUMS comment.
        let release = sign(&file, "lockpick v9.9.9 SHA256SUMS");
        assert!(verify(&file, &release, &pk).is_err());
        // Signed, but the comment disagrees with the header.
        let other = sign(&file, &comment.replace("kind=full", "kind=top"));
        assert!(verify(&file, &other, &pk).is_err());
        // Signed, but dated next year.
        let future = Snapshot {
            generated: now() + 365 * 86_400,
            ..sample()
        };
        let f2 = future.to_file(zstd);
        assert!(verify(&f2, &sign(&f2, &future.trusted_comment()), &pk).is_err());
        // Garbage.
        assert!(verify(&file, "not a signature", &pk).is_err());
        assert!(verify(b"", &sig, &pk).is_err());
    }

    #[test]
    fn signed_garbage_is_refused_after_the_signature() {
        let (pk, sign) = keypair();
        let comment = "lockpick-osv-db format=1 kind=full generated=1";
        for bytes in [
            b"LPDB\x01not zstd".to_vec(),
            b"LPDB\x09".to_vec(),
            b"PK\x03\x04".to_vec(),
        ] {
            assert!(verify(&bytes, &sign(&bytes, comment), &pk).is_err());
        }
    }

    #[test]
    fn comments_parse_strictly() {
        assert_eq!(
            parse_comment("lockpick-osv-db format=1 kind=top generated=42").unwrap(),
            (Kind::Top, 42)
        );
        for bad in [
            "lockpick-osv-db format=2 kind=top generated=42",
            "lockpick-osv-db format=1 kind=top generated=42 extra",
            "lockpick-osv-db format=1 kind=top generated=",
            "lockpick-osv-db format=1 kind=all generated=42",
            "lockpick-osv-db  format=1 kind=top generated=42",
            "lockpick v1.0.0 SHA256SUMS",
        ] {
            assert!(parse_comment(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_store_holds_one_verified_pair() {
        let tmp = tempfile::tempdir().unwrap();
        let (pk, sign) = keypair();
        assert!(load_installed(tmp.path(), &pk).unwrap().is_none());
        let snap = sample();
        let file = snap.to_file(zstd);
        store(tmp.path(), &file, &sign(&file, &snap.trusted_comment())).unwrap();
        assert_eq!(load_installed(tmp.path(), &pk).unwrap(), Some(snap));
        // Tampered on disk: refused, not used.
        let p = store_path(tmp.path());
        let mut b = std::fs::read(&p).unwrap();
        let n = b.len() - 3;
        b[n] ^= 0x40;
        std::fs::write(&p, b).unwrap();
        assert!(load_installed(tmp.path(), &pk).is_err());
        std::fs::write(&p, b"LPSG\xff\xff\xff\xff").unwrap();
        assert!(load_installed(tmp.path(), &pk).is_err());
    }

    #[test]
    fn a_zstd_bomb_stops_at_the_limit() {
        // 9 MiB of zeros compress to almost nothing.
        let raw = vec![0u8; 9 << 20];
        let mut file = MAGIC.to_vec();
        file.push(FORMAT);
        file.extend(zstd(&raw));
        assert!(file.len() < 64 << 10);
        let err = Snapshot::decode_within(&file, 8 << 20)
            .unwrap_err()
            .to_string();
        assert!(err.contains("more than"), "{err}");
    }

    #[test]
    fn the_built_in_base_is_small_and_recent_enough() {
        let bytes = crate::embedded::OSV_TOP;
        assert!(bytes.len() <= 1 << 20, "{} bytes", bytes.len());
        let s = embedded();
        assert_eq!(s.kind, Kind::Top);
        assert!(s.generated > 1_764_000_000);
        let db = bundled_db();
        assert!(db.len() >= 10);
        assert!(db
            .lookup(Ecosystem::Npm, "next", "14.1.0")
            .iter()
            .any(|(a, _)| a.display_id() == "CVE-2025-29927"));
    }

    #[test]
    fn the_db_key_is_the_release_key() {
        let pk = minisign_verify::PublicKey::from_base64(DB_PUBLIC_KEY).unwrap();
        drop(pk);
        assert!(DB_PUBLIC_KEY.starts_with("RWTS5HlR6ekt"));
    }

    fn base(generated: u64, kind: Kind) -> Snapshot {
        Snapshot {
            generated,
            kind,
            advisories: from_osv_json(
                r#"{"id":"GHSA-x","affected":[{"package":{"ecosystem":"npm","name":"left-pad"},"ranges":[{"type":"SEMVER","events":[{"introduced":"0"},{"fixed":"1.3.0"}]}]}]}"#,
            ),
        }
    }

    fn signed(s: &Snapshot, sign: &impl Fn(&[u8], &str) -> String) -> (Vec<u8>, String) {
        let f = s.to_file(zstd);
        let sig = sign(&f, &s.trusted_comment());
        (f, sig)
    }

    fn installed_date(dir: &Path, pk: &str) -> Option<u64> {
        load_installed(dir, pk).ok().flatten().map(|s| s.generated)
    }

    #[test]
    fn installs_a_newer_signed_base_and_refuses_the_rest() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let (pk, sign) = keypair();
        let t0 = embedded().generated + 86_400;

        let (f1, s1) = signed(&base(t0, Kind::Full), &sign);
        assert!(matches!(
            install(dir, &pk, &f1, &s1).unwrap(),
            Outcome::Installed { previous: None, .. }
        ));
        assert_eq!(installed_date(dir, &pk), Some(t0));
        assert_eq!(
            install(dir, &pk, &f1, &s1).unwrap(),
            Outcome::UpToDate { generated: t0 }
        );

        // A bad signature: refused, the installed base stays.
        let (f2, _) = signed(&base(t0 + 86_400, Kind::Full), &sign);
        assert!(install(dir, &pk, &f2, &s1).is_err());
        // Signed with another key (as anyone but the release machine would).
        let (_, other) = keypair();
        let (f3, s3) = signed(&base(t0 + 86_400, Kind::Full), &other);
        assert!(install(dir, &pk, &f3, &s3).is_err());
        // Signed, but older than the installed one (a replay).
        let (f4, s4) = signed(&base(t0 - 3600, Kind::Full), &sign);
        let e = install(dir, &pk, &f4, &s4).unwrap_err().to_string();
        assert!(e.contains("older"), "{e}");
        // Signed, but the top base, not the full one.
        let (f5, s5) = signed(&base(t0 + 86_400, Kind::Top), &sign);
        assert!(install(dir, &pk, &f5, &s5).is_err());
        assert_eq!(installed_date(dir, &pk), Some(t0));

        // Signed and newer: replaces it.
        let (f6, s6) = signed(&base(t0 + 86_400, Kind::Full), &sign);
        assert_eq!(
            install(dir, &pk, &f6, &s6).unwrap(),
            Outcome::Installed {
                generated: t0 + 86_400,
                advisories: 1,
                previous: Some(t0)
            }
        );
    }

    #[test]
    fn older_than_the_built_in_base_is_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let (pk, sign) = keypair();
        let (f, s) = signed(&base(embedded().generated - 86_400, Kind::Full), &sign);
        assert!(install(tmp.path(), &pk, &f, &s).is_err());
        assert!(load_installed(tmp.path(), &pk).unwrap().is_none());
    }

    #[test]
    fn a_tampered_install_is_replaced_by_any_valid_base() {
        let tmp = tempfile::tempdir().unwrap();
        let (pk, sign) = keypair();
        let (f, s) = signed(&base(embedded().generated + 1, Kind::Full), &sign);
        install(tmp.path(), &pk, &f, &s).unwrap();
        let p = store_path(tmp.path());
        let mut b = std::fs::read(&p).unwrap();
        let n = b.len() - 1;
        b[n] ^= 1;
        std::fs::write(&p, b).unwrap();
        assert!(load_installed(tmp.path(), &pk).is_err());
        let (f2, s2) = signed(&base(embedded().generated + 2, Kind::Full), &sign);
        assert!(install(tmp.path(), &pk, &f2, &s2).is_ok());
    }
}
