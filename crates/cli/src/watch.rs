// SPDX-License-Identifier: AGPL-3.0-only
//! `lockpick scan --watch` / `lockpick watch` (C7): scan once, then scan
//! again whenever a file is saved, and print only what changed.
//!
//! Changes settle for [`QUIET`] before a scan (an editor's save is often
//! several events: write a temp file, rename it over, touch metadata), and
//! a stream of changes never delays a scan by more than [`MAX_WAIT`]. The
//! scan uses the scan cache (C6), so only files that changed are read by the
//! per-file rules again.
//!
//! Findings are compared by fingerprint (ADR 0001, 1.4): a finding that only
//! moves to another line is the same finding and is not printed again.
//!
//! What never triggers a scan: reads (our own scan opens every file, and on
//! Linux that is an event too), metadata changes, the folders the engine
//! skips anyway (`.git`, `node_modules`, ...), our own `.lockpick` folder,
//! and paths ignored by `.lockpickignore` or `[paths] ignore` in
//! lockpick.toml. Editing either of those two files reloads them.
//!
//! Read only: nothing is written to the project. Every piece of project text
//! goes through `render::clean` like the rest of the terminal output.

use crate::config::{self, Loaded};
use crate::render::{self, bold, dim, glyph, green, paint, sev, sev_style, t};
use crate::term;
use anyhow::Result;
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use lockpick_engine::{cache, output, scan_with_control, Lang, RuleSet, ScanControl, ScanOptions};
use lockpick_engine::{Report, Severity};
use lockpick_report_schema as schema;
use notify::{Event, EventKind, RecursiveMode, Watcher};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// How long the folder must stay quiet before a scan.
pub const QUIET: Duration = Duration::from_millis(150);
/// A scan starts at most this long after the first change, even if changes
/// keep coming (a `git checkout`, a formatter over the whole project).
pub const MAX_WAIT: Duration = Duration::from_millis(1000);

/// Folders whose changes never trigger a scan: the ones the engine skips,
/// build output, and our own backups and journals.
const IGNORED_DIRS: &[&str] = &[
    ".git",
    ".lockpick",
    "node_modules",
    "target",
    ".vercel",
    ".netlify",
    ".turbo",
    ".cache",
    ".next",
    ".svelte-kit",
    "coverage",
    ".venv",
    "venv",
    "__pycache__",
    "bower_components",
];

/// What the watch was asked for.
pub struct Settings {
    /// The folder as typed.
    pub path: PathBuf,
    /// `--rule` ids (lockpick.toml can add its own on reload).
    pub only: Vec<String>,
    pub osv_db: Vec<PathBuf>,
    /// `--min-severity`; lockpick.toml's applies when this is `None`.
    pub min: Option<Severity>,
    pub verbose: bool,
    /// `--config FILE`, `None` for the folder's lockpick.toml.
    pub config_file: Option<PathBuf>,
    pub no_config: bool,
    /// `--lang`; otherwise lockpick.toml, then the system.
    pub lang_flag: Option<Lang>,
}

/// Which changed paths are worth a scan.
pub struct Filter {
    /// The folder as given and its real path: events can come with either
    /// (macOS reports `/private/var/...` for a folder under `/var/...`).
    roots: Vec<PathBuf>,
    lockpickignore: Option<Gitignore>,
    config: Option<globset::GlobSet>,
    config_file: Option<PathBuf>,
}

/// What a batch of changes asks for.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Batch {
    /// Relative paths of the changed files that matter, sorted.
    pub files: BTreeSet<String>,
    /// lockpick.toml or .lockpickignore changed: reload them.
    pub reload: bool,
}

impl Filter {
    /// `root` is the absolute folder being watched.
    pub fn new(root: &Path, cfg: &Loaded) -> Filter {
        let mut b = GitignoreBuilder::new(root);
        let ignore_file = root.join(".lockpickignore");
        let lockpickignore = if ignore_file.is_file() && b.add(&ignore_file).is_none() {
            b.build().ok()
        } else {
            None
        };
        Filter {
            roots: std::iter::once(root.to_path_buf())
                .chain(std::fs::canonicalize(root).ok().filter(|c| c != root))
                .collect(),
            lockpickignore,
            config: cfg.ignore_set().cloned(),
            config_file: cfg.path.clone(),
        }
    }

    fn rel(&self, path: &Path) -> Option<String> {
        let rel = self.roots.iter().find_map(|r| path.strip_prefix(r).ok())?;
        let mut parts = Vec::new();
        for c in rel.components() {
            match c {
                Component::Normal(n) => parts.push(n.to_string_lossy().into_owned()),
                _ => return None,
            }
        }
        (!parts.is_empty()).then(|| parts.join("/"))
    }

    fn is_config(&self, path: &Path, rel: &str) -> bool {
        rel == "lockpick.toml"
            || rel == ".lockpickignore"
            || self
                .config_file
                .as_deref()
                .is_some_and(|c| same_file(c, path))
    }

    /// Adds what one event means to `batch`.
    pub fn add(&self, event: &Event, batch: &mut Batch) {
        if !relevant_kind(&event.kind) {
            return;
        }
        for path in &event.paths {
            // An explicit --config outside the folder still reloads.
            if self
                .config_file
                .as_deref()
                .is_some_and(|c| same_file(c, path))
            {
                batch.reload = true;
                continue;
            }
            let Some(rel) = self.rel(path) else {
                continue;
            };
            if self.is_config(path, &rel) {
                batch.reload = true;
                batch.files.insert(rel);
                continue;
            }
            if rel.split('/').any(|part| IGNORED_DIRS.contains(&part)) {
                continue;
            }
            if self.config.as_ref().is_some_and(|s| s.is_match(&rel)) {
                continue;
            }
            if let Some(gi) = &self.lockpickignore {
                // The path may be gone (a delete), so it is matched as a
                // file and through its parents as folders.
                if gi
                    .matched_path_or_any_parents(Path::new(&rel), false)
                    .is_ignore()
                {
                    continue;
                }
            }
            batch.files.insert(rel);
        }
    }
}

fn same_file(a: &Path, b: &Path) -> bool {
    a == b
        || match (std::path::absolute(a), std::path::absolute(b)) {
            (Ok(a), Ok(b)) => a == b,
            _ => false,
        }
}

/// Reads and metadata changes never change a finding; our own scan causes
/// plenty of them.
fn relevant_kind(kind: &EventKind) -> bool {
    use notify::event::ModifyKind;
    !matches!(
        kind,
        EventKind::Access(_) | EventKind::Modify(ModifyKind::Metadata(_))
    )
}

/// Findings that appeared and went away between two scans.
#[derive(Debug, Default)]
pub struct Delta<'a> {
    pub new: Vec<&'a schema::Finding>,
    pub gone: Vec<&'a schema::Finding>,
}

impl Delta<'_> {
    pub fn is_empty(&self) -> bool {
        self.new.is_empty() && self.gone.is_empty()
    }
}

/// Compares by fingerprint; both lists keep the reports' order (worst
/// first).
pub fn delta<'a>(before: &'a [schema::Finding], after: &'a [schema::Finding]) -> Delta<'a> {
    let b: BTreeSet<&str> = before.iter().map(|f| f.fingerprint.as_str()).collect();
    let a: BTreeSet<&str> = after.iter().map(|f| f.fingerprint.as_str()).collect();
    Delta {
        new: after
            .iter()
            .filter(|f| !b.contains(f.fingerprint.as_str()))
            .collect(),
        gone: before
            .iter()
            .filter(|f| !a.contains(f.fingerprint.as_str()))
            .collect(),
    }
}

/// Findings at or above `min`.
fn shown(findings: &[schema::Finding], min: Option<Severity>) -> Vec<schema::Finding> {
    findings
        .iter()
        .filter(|f| min.is_none_or(|m| sev(f.severity) >= m))
        .cloned()
        .collect()
}

/// Everything a scan needs, rebuilt when lockpick.toml changes.
struct State {
    cfg: Loaded,
    lang: Lang,
    min: Option<Severity>,
    opts: ScanOptions,
    filter: Filter,
}

fn load_state(s: &Settings, root: &Path, rules: &RuleSet) -> Result<State> {
    let cfg = if s.no_config {
        Loaded::default()
    } else {
        config::load(&s.path, s.config_file.as_deref(), rules)?
    };
    let lang = s
        .lang_flag
        .or(cfg.lang())
        .unwrap_or_else(|| crate::locale::detect(None));
    let mut opts = ScanOptions {
        only_rules: cfg.rules_to_run(&s.only, rules),
        osv_paths: s.osv_db.clone(),
        ..ScanOptions::new()
    };
    opts.load.supabase = cfg.config.project.supabase;
    let min = s.min.or(cfg.min_severity());
    let filter = Filter::new(root, &cfg);
    Ok(State {
        cfg,
        lang,
        min,
        opts,
        filter,
    })
}

fn scan_doc(
    path: &Path,
    st: &State,
    control: &ScanControl,
    rules: &RuleSet,
) -> Result<(Report, schema::Report)> {
    let mut report = scan_with_control(rules, path, &st.opts, control, &|_| {})?;
    report.root = path.display().to_string();
    st.cfg.apply(&mut report);
    let doc = output::to_report(&report, rules, st.lang);
    Ok((report, doc))
}

/// How change lines are drawn.
pub struct Look<'a> {
    pub lang: Lang,
    /// Absolute folder for `file:line` links; `None` when not linking.
    pub root: Option<&'a Path>,
    pub links: &'a term::Links,
    /// Also print what an attacker gets from each new finding.
    pub verbose: bool,
}

/// One line per finding: "+ NEW  ◆ HIGH  title  file:line  RULE".
fn finding_line(out: &mut String, f: &schema::Finding, new: bool, look: &Look) {
    let (lang, root, links) = (look.lang, look.root, look.links);
    let s = sev(f.severity);
    let mark = if new {
        paint(sev_style(s).bold(), &t(lang, "+ NEW  ", "+ NOVO "))
    } else {
        paint(green().bold(), &t(lang, "✓ FIXED", "✓ FECHOU"))
    };
    let level = paint(
        sev_style(s),
        &format!("{} {}", glyph(s), s.label().get(lang).to_uppercase()),
    );
    let place = paint(render::place(), &format!("{}:{}", f.file, f.line));
    let place = match root {
        Some(r) => term::link(
            links,
            r,
            &f.file,
            f.line as usize,
            f.column as usize,
            &place,
        ),
        None => place,
    };
    let _ = writeln!(
        out,
        "  {mark}  {level}  {}  {place}  {}",
        paint(bold(), &f.title),
        paint(dim(), &f.rule_id)
    );
    if look.verbose && new {
        if let Some(e) = &f.evidence {
            out.push_str(&render::wrap(e, 13, dim()));
        }
    }
}

/// What one rescan printed: the changed files, then only the findings that
/// appeared or went away.
pub fn render_change(
    files: &BTreeSet<String>,
    d: &Delta,
    open: &[schema::Finding],
    ms: u128,
    look: &Look,
) -> String {
    let lang = look.lang;
    let mut out = String::new();
    let what = match files.len() {
        0 => t(lang, "changes", "mudanças"),
        1 => files.iter().next().cloned().unwrap_or_default(),
        n => t(
            lang,
            &format!("{n} files changed"),
            &format!("{n} arquivos mudaram"),
        ),
    };
    let secs = format!("{:.1} s", ms as f64 / 1000.0);
    let _ = writeln!(
        out,
        "\n  {} {}",
        paint(dim(), "·"),
        paint(dim(), &format!("{what} · {secs}")),
    );
    for f in &d.new {
        finding_line(&mut out, f, true, look);
    }
    for f in &d.gone {
        finding_line(&mut out, f, false, look);
    }
    if d.is_empty() {
        let _ = writeln!(
            out,
            "  {}",
            paint(
                dim(),
                &t(
                    lang,
                    "  no change in what is open",
                    "  nada mudou no que está aberto"
                )
            )
        );
    }
    out.push_str(&open_line(open, lang));
    out
}

/// "3 open: 1 critical, 2 high" or "nothing open".
fn open_line(open: &[schema::Finding], lang: Lang) -> String {
    if open.is_empty() {
        return format!(
            "  {}\n",
            paint(green(), &t(lang, "  ✓ nothing open", "  ✓ nada aberto"))
        );
    }
    let mut count: BTreeMap<std::cmp::Reverse<Severity>, usize> = BTreeMap::new();
    for f in open {
        *count.entry(std::cmp::Reverse(sev(f.severity))).or_default() += 1;
    }
    let parts: Vec<String> = count
        .iter()
        .map(|(s, n)| format!("{n} {}", s.0.label().get(lang).to_lowercase()))
        .collect();
    format!(
        "  {}\n",
        paint(
            dim(),
            &format!(
                "  {} {}: {}",
                open.len(),
                t(
                    lang,
                    "open",
                    if open.len() == 1 { "aberto" } else { "abertos" }
                ),
                parts.join(", ")
            )
        )
    )
}

fn print(text: &str) -> Result<()> {
    let mut out = anstream::stdout().lock();
    out.write_all(text.as_bytes())?;
    out.flush()?;
    Ok(())
}

/// Collects one batch: blocks for the first relevant event, then waits for
/// [`QUIET`] without events, or [`MAX_WAIT`] in all. `None` when the watcher
/// is gone.
fn next_batch(
    rx: &mpsc::Receiver<notify::Result<Event>>,
    filter: &Filter,
    errors: &mut Vec<String>,
) -> Option<Batch> {
    let mut batch = Batch::default();
    let mut first: Option<Instant> = None;
    loop {
        let msg = match first {
            None => rx.recv().ok()?,
            Some(start) => {
                let left = MAX_WAIT.saturating_sub(start.elapsed());
                if left.is_zero() {
                    return Some(batch);
                }
                match rx.recv_timeout(QUIET.min(left)) {
                    Ok(m) => m,
                    Err(mpsc::RecvTimeoutError::Timeout) => return Some(batch),
                    Err(mpsc::RecvTimeoutError::Disconnected) => return Some(batch),
                }
            }
        };
        match msg {
            Ok(event) => {
                let before = (batch.files.len(), batch.reload);
                filter.add(&event, &mut batch);
                if first.is_none() && (batch.files.len(), batch.reload) != before {
                    first = Some(Instant::now());
                }
            }
            Err(e) => errors.push(e.to_string()),
        }
    }
}

/// Runs until interrupted (Ctrl-C) or the folder can no longer be watched.
pub fn run(s: &Settings, rules: &RuleSet, lang_out: &mut Lang) -> Result<()> {
    let root = std::path::absolute(&s.path)?;
    let mut st = load_state(s, &root, rules)?;
    *lang_out = st.lang;
    let control = ScanControl {
        cache_dir: cache::default_dir(),
        cancel: None,
    };
    let links = term::links(crate::stdout_colors(), &crate::env);
    let canon = std::fs::canonicalize(&s.path).ok();
    let shown_path = s.path.display().to_string();

    // Watch before the first scan, so a save during it is not missed.
    let (tx, rx) = mpsc::channel();
    let mut watcher = notify::recommended_watcher(move |res| {
        let _ = tx.send(res);
    })?;
    watcher.watch(&root, RecursiveMode::Recursive)?;
    if let Some(c) = st.cfg.path.as_deref().filter(|c| !c.starts_with(&root)) {
        // An explicit --config elsewhere: reload it too. Not fatal.
        let _ = watcher.watch(c, RecursiveMode::NonRecursive);
    }

    let (_, doc) = scan_doc(&s.path, &st, &control, rules)?;
    let view = render::ReportView {
        lang: st.lang,
        shown_path: &shown_path,
        root: canon.as_deref(),
        links: &links,
        min: st.min,
        verbose: s.verbose,
        previous: None,
        config: st.cfg.summary(st.lang),
        heading: None,
    };
    print(&render::report(&doc, &view))?;
    let mut open = shown(&doc.findings, st.min);
    let mut text = String::new();
    render::brand_line(&mut text, st.lang, &t(st.lang, "watch", "vigiando"));
    let _ = writeln!(
        text,
        "  {}",
        paint(
            dim(),
            &t(
                st.lang,
                &format!(
                    "  Watching {} ({} files). Save a file to scan again; Ctrl-C stops.",
                    shown_path, doc.stats.files_scanned
                ),
                &format!(
                    "  Vigiando {} ({} arquivos). Salve um arquivo para varrer de novo; Ctrl-C para.",
                    shown_path, doc.stats.files_scanned
                ),
            )
        )
    );
    print(&text)?;

    let mut errors = Vec::new();
    while let Some(batch) = next_batch(&rx, &st.filter, &mut errors) {
        for e in errors.drain(..) {
            print(&format!(
                "  {}\n",
                paint(
                    dim(),
                    &t(st.lang, &format!("  watch: {e}"), &format!("  vigia: {e}"))
                )
            ))?;
        }
        if batch.files.is_empty() && !batch.reload {
            continue;
        }
        if batch.reload {
            match load_state(s, &root, rules) {
                Ok(fresh) => st = fresh,
                Err(e) => {
                    // A half-typed lockpick.toml: say so and keep the last good one.
                    let err = crate::errors::classify(&e);
                    print(&render::error(&err, st.lang))?;
                }
            }
        }
        let started = Instant::now();
        match scan_doc(&s.path, &st, &control, rules) {
            Ok((_, doc)) => {
                let now = shown(&doc.findings, st.min);
                let d = delta(&open, &now);
                print(&render_change(
                    &batch.files,
                    &d,
                    &now,
                    started.elapsed().as_millis(),
                    &Look {
                        lang: st.lang,
                        root: canon.as_deref(),
                        links: &links,
                        verbose: s.verbose,
                    },
                ))?;
                open = now;
            }
            Err(e) => {
                // A file mid-write or the folder gone: wait for the next change.
                let err = crate::errors::classify(&e);
                print(&render::error(&err, st.lang))?;
                if !s.path.is_dir() {
                    return Err(e);
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use notify::event::{AccessKind, CreateKind, DataChange, MetadataKind, ModifyKind};

    fn ev(kind: EventKind, paths: &[&Path]) -> Event {
        let mut e = Event::new(kind);
        for p in paths {
            e = e.add_path(p.to_path_buf());
        }
        e
    }

    fn look(lang: Lang) -> Look<'static> {
        Look {
            lang,
            root: None,
            links: &term::Links::Off,
            verbose: false,
        }
    }

    fn finding(fp: &str) -> schema::Finding {
        serde_json::from_value(serde_json::json!({
            "fingerprint": fp,
            "rule_id": "LP-SUPA-001",
            "severity": "critical",
            "confidence": "high",
            "category": "database",
            "title": "Table without RLS",
            "file": "supabase/migrations/1.sql",
            "line": 1,
            "column": 1,
            "client_exposed": false,
            "explain": "",
            "attack": "",
            "fix": "",
        }))
        .unwrap()
    }

    #[test]
    fn ignores_reads_metadata_tool_folders_and_ignored_paths() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::write(root.join(".lockpickignore"), "legacy/\n*.snap\n").unwrap();
        std::fs::write(
            root.join("lockpick.toml"),
            "[paths]\nignore = [\"vendor/**\"]\n",
        )
        .unwrap();
        let cfg = config::load(root, None, lockpick_engine::builtin_rules()).unwrap();
        let f = Filter::new(root, &cfg);
        let write = EventKind::Modify(ModifyKind::Data(DataChange::Content));
        let mut b = Batch::default();
        f.add(
            &ev(EventKind::Access(AccessKind::Any), &[&root.join("a.ts")]),
            &mut b,
        );
        f.add(
            &ev(
                EventKind::Modify(ModifyKind::Metadata(MetadataKind::Any)),
                &[&root.join("a.ts")],
            ),
            &mut b,
        );
        for p in [
            ".git/index",
            ".lockpick/backups/1.json",
            "node_modules/x/index.js",
            "legacy/old.sql",
            "legacy/deep/old.sql",
            "src/a.snap",
            "vendor/lib.js",
        ] {
            f.add(&ev(write, &[&root.join(p)]), &mut b);
        }
        // Outside the folder.
        f.add(&ev(write, &[Path::new("/elsewhere/x.ts")]), &mut b);
        assert_eq!(b, Batch::default());

        f.add(
            &ev(
                EventKind::Create(CreateKind::File),
                &[&root.join("supabase/migrations/2.sql")],
            ),
            &mut b,
        );
        f.add(
            &ev(
                EventKind::Remove(notify::event::RemoveKind::Any),
                &[&root.join("src/app.ts")],
            ),
            &mut b,
        );
        assert_eq!(
            b.files.iter().map(String::as_str).collect::<Vec<_>>(),
            ["src/app.ts", "supabase/migrations/2.sql"]
        );
        assert!(!b.reload);
        f.add(&ev(write, &[&root.join("lockpick.toml")]), &mut b);
        assert!(b.reload);
        let mut b2 = Batch::default();
        f.add(&ev(write, &[&root.join(".lockpickignore")]), &mut b2);
        assert!(b2.reload);
    }

    #[test]
    fn events_under_the_real_path_count_too() {
        let dir = tempfile::tempdir().unwrap();
        let real = std::fs::canonicalize(dir.path()).unwrap();
        let f = Filter::new(dir.path(), &Loaded::default());
        let mut b = Batch::default();
        let write = EventKind::Modify(ModifyKind::Data(DataChange::Content));
        f.add(&ev(write, &[&real.join("src/a.ts")]), &mut b);
        f.add(&ev(write, &[&dir.path().join("src/b.ts")]), &mut b);
        assert_eq!(
            b.files.iter().map(String::as_str).collect::<Vec<_>>(),
            ["src/a.ts", "src/b.ts"]
        );
    }

    #[test]
    fn delta_is_by_fingerprint_and_keeps_order() {
        let before = vec![finding("a"), finding("b")];
        let mut moved = finding("b");
        moved.line = 40;
        let after = vec![finding("c"), moved, finding("d")];
        let d = delta(&before, &after);
        let ids =
            |v: &[&schema::Finding]| v.iter().map(|f| f.fingerprint.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&d.new), ["c", "d"]);
        assert_eq!(ids(&d.gone), ["a"]);
        assert!(delta(&after, &after).is_empty());
    }

    #[test]
    fn change_report_names_new_and_fixed_without_color() {
        let a = finding("a");
        let d = Delta {
            new: vec![&a],
            gone: vec![],
        };
        let files: BTreeSet<String> = ["supabase/migrations/1.sql".to_string()].into();
        let text = render_change(&files, &d, std::slice::from_ref(&a), 420, &look(Lang::En));
        let plain =
            String::from_utf8(anstream::adapter::strip_bytes(text.as_bytes()).into_vec()).unwrap();
        assert!(
            plain.contains("supabase/migrations/1.sql · 0.4 s"),
            "{plain}"
        );
        assert!(plain.contains("+ NEW"), "{plain}");
        assert!(plain.contains("■ CRITICAL"), "{plain}");
        assert!(plain.contains("LP-SUPA-001"), "{plain}");
        assert!(plain.contains("1 open: 1 critical"), "{plain}");

        let d = Delta {
            new: vec![],
            gone: vec![&a],
        };
        let text = render_change(&files, &d, &[], 300, &look(Lang::Pt));
        let plain =
            String::from_utf8(anstream::adapter::strip_bytes(text.as_bytes()).into_vec()).unwrap();
        assert!(plain.contains("✓ FECHOU"), "{plain}");
        assert!(plain.contains("nada aberto"), "{plain}");
    }

    #[test]
    fn project_text_cannot_reach_the_terminal_raw() {
        let mut a = finding("a");
        a.title = "evil\u{1b}]52;c;AAAA\u{7}".into();
        a.file = "x\u{1b}[2J.sql".into();
        let d = Delta {
            new: vec![&a],
            gone: vec![],
        };
        let files: BTreeSet<String> = ["x\u{1b}[2J.sql".to_string()].into();
        // Raw output: only our own color codes may hold an escape.
        let text = render_change(&files, &d, &[], 1, &look(Lang::En));
        for bad in ["\u{1b}]52", "\u{1b}[2J", "\u{7}"] {
            assert!(!text.contains(bad), "{text:?}");
        }
        assert!(text.contains("x\u{fffd}[2J.sql"), "{text:?}");
    }
}
