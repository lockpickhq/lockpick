// SPDX-License-Identifier: AGPL-3.0-only
use super::*;
use std::sync::Condvar;

/// `(scan_id, new, gone)` of a `watch-update`.
type Update = (String, Vec<String>, Vec<String>);

/// Everything the watcher reported, in order.
#[derive(Default)]
struct Collect {
    states: Mutex<Vec<WatchState>>,
    updates: Mutex<Vec<Update>>,
    regressed: Mutex<Vec<Vec<String>>>,
    notices: Mutex<Vec<(String, String)>>,
    cv: Condvar,
    tick: Mutex<u64>,
}

impl Collect {
    fn bump(&self) {
        *lock(&self.tick) += 1;
        self.cv.notify_all();
    }

    /// Waits until the latest state satisfies `ok`; returns it.
    fn wait_state(
        &self,
        timeout: Duration,
        ok: impl Fn(&WatchState) -> bool,
    ) -> Option<WatchState> {
        let end = Instant::now() + timeout;
        let mut tick = lock(&self.tick);
        loop {
            if let Some(s) = lock(&self.states).last() {
                if ok(s) {
                    return Some(s.clone());
                }
            }
            let now = Instant::now();
            if now >= end {
                return None;
            }
            tick = self
                .cv
                .wait_timeout(tick, end - now)
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
    }

    fn scans(&self) -> usize {
        lock(&self.states)
            .iter()
            .filter(|s| s.status == Status::Scanning)
            .count()
    }
}

impl Sink for Collect {
    fn state(&self, state: &WatchState) {
        lock(&self.states).push(state.clone());
        self.bump();
    }

    fn update(&self, u: &WatchUpdate) {
        lock(&self.updates).push((u.scan_id.clone(), u.new.clone(), u.gone.clone()));
        self.bump();
    }

    fn regressed(&self, r: &WatchRegressed) {
        lock(&self.regressed).push(r.findings.iter().map(|f| f.rule_id.clone()).collect());
        self.bump();
    }

    fn notify(&self, n: &Notice) {
        lock(&self.notices).push(n.text());
        self.bump();
    }
}

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

const SAFE_TABLE: &str = "create table public.profiles (\n  id uuid primary key,\n  name text\n);\nalter table public.profiles enable row level security;\ncreate policy \"own\" on public.profiles for all to authenticated\n  using ((select auth.uid()) = id) with check ((select auth.uid()) = id);\n";
const OPEN_TABLE: &str = "create table public.orders (\n  id bigint generated always as identity primary key,\n  user_id uuid not null,\n  total numeric not null\n);\n";
const MIGRATION: &str = "supabase/migrations/20260101000000_orders.sql";

/// A Supabase app with `files` source files, scanned once by the user.
fn project(files: usize) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = crate::ops::folder(&dir.path().display().to_string()).unwrap();
    write(
        &root,
        "package.json",
        r#"{"name":"app","dependencies":{"@supabase/supabase-js":"2.45.0","react":"18.3.1"}}"#,
    );
    write(
        &root,
        "supabase/migrations/20250101000000_init.sql",
        SAFE_TABLE,
    );
    write(
        &root,
        "src/lib/supabase.ts",
        "import { createClient } from '@supabase/supabase-js';\nexport const supabase = createClient(import.meta.env.VITE_SUPABASE_URL, import.meta.env.VITE_SUPABASE_ANON_KEY);\n",
    );
    for i in 0..files.saturating_sub(3) {
        write(
            &root,
            &format!("src/components/c{}/Item{i}.tsx", i / 50),
            &format!("export function Item{i}({{ label }}: {{ label: string }}) {{\n  return <li className=\"item\">{{label}} {i}</li>;\n}}\n"),
        );
    }
    (dir, root)
}

struct Fixture {
    _dir: tempfile::TempDir,
    _data: tempfile::TempDir,
    root: PathBuf,
    store: Arc<Store>,
    sink: Arc<Collect>,
    watchers: Watchers,
}

fn fixture(files: usize) -> Fixture {
    let (dir, root) = project(files);
    let data = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::new(data.path().to_path_buf()));
    crate::ops::scan(&store, &root, &|_| {}, &|| false).unwrap();
    let sink = Arc::new(Collect::default());
    let watchers = Watchers::new(
        store.clone(),
        sink.clone(),
        Some(data.path().join("scan-cache")),
    );
    Fixture {
        _dir: dir,
        _data: data,
        root,
        store,
        sink,
        watchers,
    }
}

fn checked(f: &Fixture) -> WatchState {
    f.sink
        .wait_state(Duration::from_secs(60), |s| {
            s.status == Status::Watching && s.checked_at.is_some()
        })
        .expect("first check")
}

/// The D19 goal: saving a migration without RLS raises the alert in under
/// 2 s in a 500-file project (release build), and putting the file back
/// clears it.
#[test]
fn a_migration_without_rls_alerts_and_reverting_clears_it() {
    let f = fixture(500);
    let start = f.watchers.start(&f.root).unwrap();
    assert_eq!(start.status, Status::Watching);
    let first = checked(&f);
    assert!(first.alert.is_empty(), "{:?}", first.alert);
    // Nothing changed since the user's scan: no history item.
    assert!(lock(&f.sink.updates).is_empty());

    let t = Instant::now();
    write(&f.root, MIGRATION, OPEN_TABLE);
    let s = f
        .sink
        .wait_state(Duration::from_secs(30), |s| !s.alert.is_empty())
        .expect("alert");
    let took = t.elapsed();
    let budget = if cfg!(debug_assertions) {
        Duration::from_secs(5)
    } else {
        Duration::from_secs(2)
    };
    eprintln!("alert after {took:?} (500 files)");
    assert!(took < budget, "alert took {took:?}");
    assert_eq!(s.alert_total, s.alert.len());
    assert!(
        s.alert
            .iter()
            .any(|a| a.file == MIGRATION && a.rule_id.starts_with("LP-SUPA")),
        "{:?}",
        s.alert
    );
    assert!(s.alert.iter().all(|a| !a.regressed));
    // The re-scan is in the history as a watch scan.
    let h = f.store.history(&start.project_id).unwrap();
    assert_eq!(h[0].kind, ScanKind::Watch);
    assert_eq!(Some(h[0].id.clone()), s.last_scan_id);
    {
        let updates = lock(&f.sink.updates);
        let (_, new, gone) = updates.last().unwrap();
        assert!(!new.is_empty() && gone.is_empty());
    }
    // One notification, without code from the file.
    {
        let n = lock(&f.sink.notices);
        assert_eq!(n.len(), 1);
        assert!(n[0].1.contains(MIGRATION), "{:?}", n[0]);
        assert!(!n[0].1.contains("numeric"), "{:?}", n[0]);
    }

    std::fs::remove_file(f.root.join(MIGRATION)).unwrap();
    let s = f
        .sink
        .wait_state(Duration::from_secs(30), |s| {
            s.alert.is_empty() && s.status == Status::Watching
        })
        .expect("alert cleared");
    assert_eq!(s.alert_total, 0);
    let updates = lock(&f.sink.updates);
    let (_, new, gone) = updates.last().unwrap();
    assert!(new.is_empty() && !gone.is_empty());
    assert_eq!(lock(&f.sink.notices).len(), 1);
}

#[test]
fn ignored_paths_never_start_a_scan_and_stop_ends_it() {
    let f = fixture(20);
    write(&f.root, ".lockpickignore", "vendor/\n");
    write(
        &f.root,
        "lockpick.toml",
        "[paths]\nignore = [\"examples/**\"]\n",
    );
    let ignored = [
        "node_modules/pkg/index.js",
        ".git/objects/ab",
        ".lockpick/tx/1.json",
        ".next/cache/x.js",
        "vendor/lib/x.sql",
        "examples/demo/schema.sql",
    ];
    // The folders exist before the watch: on Linux a new folder that is not
    // skipped (`.next`, `vendor`) is re-scanned on purpose, for the files
    // written in it before its own watch. Here only the files change.
    for rel in ignored {
        std::fs::create_dir_all(f.root.join(rel).parent().unwrap()).unwrap();
    }
    let start = f.watchers.start(&f.root).unwrap();
    checked(&f);
    let scans = f.sink.scans();
    for rel in ignored {
        write(&f.root, rel, OPEN_TABLE);
    }
    std::thread::sleep(DEBOUNCE * 3);
    assert_eq!(f.sink.scans(), scans, "an ignored change started a scan");

    // The list and stop.
    assert_eq!(f.watchers.list().len(), 1);
    assert_eq!(
        f.watchers.project_at(&start.path).as_deref(),
        Some(start.project_id.as_str())
    );
    assert!(f.watchers.stop(&start.project_id));
    assert!(!f.watchers.stop(&start.project_id));
    assert!(f.watchers.list().is_empty());
    let states = lock(&f.sink.states).len();
    write(&f.root, MIGRATION, OPEN_TABLE);
    std::thread::sleep(DEBOUNCE * 3);
    assert_eq!(
        lock(&f.sink.states).len(),
        states,
        "a stopped watcher reported"
    );
}

/// New folders are watched too (on Linux each one needs its own watch).
#[test]
fn files_in_new_folders_are_seen() {
    let f = fixture(10);
    f.watchers.start(&f.root).unwrap();
    checked(&f);
    write(
        &f.root,
        "supabase/migrations/new/20260102_x.sql",
        OPEN_TABLE,
    );
    let s = f
        .sink
        .wait_state(Duration::from_secs(30), |s| !s.alert.is_empty())
        .expect("alert from a new folder");
    assert!(s.alert[0].file.ends_with("20260102_x.sql"));
}

/// A finding a fix had closed that comes back is flagged and announced.
#[test]
fn a_fixed_finding_that_returns_is_a_regression() {
    let f = fixture(10);
    let start = f.watchers.start(&f.root).unwrap();
    checked(&f);
    write(&f.root, MIGRATION, OPEN_TABLE);
    let s = f
        .sink
        .wait_state(Duration::from_secs(30), |s| !s.alert.is_empty())
        .unwrap();
    let fps: Vec<String> = s.alert.iter().map(|a| a.fingerprint.clone()).collect();
    // As if a fix had closed it: the reference is the project without it.
    std::fs::remove_file(f.root.join(MIGRATION)).unwrap();
    f.sink
        .wait_state(Duration::from_secs(30), |s| s.alert.is_empty())
        .unwrap();
    let clean = crate::ops::scan(&f.store, &f.root, &|_| {}, &|| false).unwrap();
    let findings: Vec<String> = clean
        .findings
        .iter()
        .map(|x| x.fingerprint.clone())
        .collect();
    f.watchers
        .rebase(&start.project_id, &clean.scan_id, &findings, &fps);
    write(&f.root, MIGRATION, OPEN_TABLE);
    let s = f
        .sink
        .wait_state(Duration::from_secs(30), |s| !s.alert.is_empty())
        .unwrap();
    assert!(s.alert[0].regressed);
    assert_eq!(lock(&f.sink.regressed).len(), 1);
    let n = lock(&f.sink.notices);
    assert!(n.last().unwrap().0.contains("is back"), "{:?}", n);
}

/// Turning notifications off keeps the alert in the page only.
#[test]
fn notifications_can_be_turned_off() {
    let f = fixture(10);
    f.watchers.set_notify(false);
    f.watchers.start(&f.root).unwrap();
    checked(&f);
    write(&f.root, MIGRATION, OPEN_TABLE);
    f.sink
        .wait_state(Duration::from_secs(30), |s| !s.alert.is_empty())
        .unwrap();
    assert!(lock(&f.sink.notices).is_empty());
}

#[test]
fn the_users_scan_resets_the_alert() {
    let f = fixture(10);
    let start = f.watchers.start(&f.root).unwrap();
    checked(&f);
    write(&f.root, MIGRATION, OPEN_TABLE);
    f.sink
        .wait_state(Duration::from_secs(30), |s| !s.alert.is_empty())
        .unwrap();
    let view = crate::ops::scan(&f.store, &f.root, &|_| {}, &|| false).unwrap();
    let findings: Vec<String> = view
        .findings
        .iter()
        .map(|x| x.fingerprint.clone())
        .collect();
    f.watchers
        .rebase(&start.project_id, &view.scan_id, &findings, &[]);
    let s = lock(&f.sink.states).last().cloned().unwrap();
    assert!(s.alert.is_empty());
    assert_eq!(s.last_scan_id.as_deref(), Some(view.scan_id.as_str()));
    // A watcher started later measures against that scan as well.
    f.watchers.stop(&start.project_id);
    let r = reference(&f.store, &start.project_id);
    assert_eq!(r.fingerprints.len(), findings.len());
}

#[test]
fn filter_follows_the_engine_and_the_project_files() {
    let dir = tempfile::tempdir().unwrap();
    let root = crate::ops::folder(&dir.path().display().to_string()).unwrap();
    write(&root, ".lockpickignore", "generated/\n*.snap\n");
    write(&root, "packages/api/.lockpickignore", "fixtures/\n");
    write(
        &root,
        "lockpick.toml",
        "[rules]\ndisable = [\"LP-CFG-003\"]\n[paths]\nignore = [\"examples/**\", \"[\"]\n",
    );
    let f = Filter::load(&root);
    let r = |rel: &str| f.relevance(&root, &root.join(rel));
    assert_eq!(r("src/App.tsx"), Relevance::Scan);
    assert_eq!(r(".env"), Relevance::Scan);
    assert_eq!(r("dist/assets/index.js"), Relevance::Scan);
    assert_eq!(r("node_modules/x/index.js"), Relevance::Ignore);
    assert_eq!(r("apps/web/node_modules/x.js"), Relevance::Ignore);
    assert_eq!(r(".git/index"), Relevance::Ignore);
    assert_eq!(r(".next/cache/a.js"), Relevance::Ignore);
    assert_eq!(r(".next/server/a.js"), Relevance::Scan);
    assert_eq!(r("generated/types.ts"), Relevance::Ignore);
    assert_eq!(r("src/a.snap"), Relevance::Ignore);
    assert_eq!(r("packages/api/fixtures/x.sql"), Relevance::Ignore);
    assert_eq!(r("packages/web/fixtures/x.sql"), Relevance::Scan);
    assert_eq!(r("examples/a/b.ts"), Relevance::Ignore);
    assert_eq!(r("lockpick.toml"), Relevance::Reload);
    assert_eq!(r("packages/api/.lockpickignore"), Relevance::Reload);
    assert_eq!(
        f.relevance(&root, root.parent().unwrap()),
        Relevance::Ignore
    );
    assert_eq!(f.relevance(&root, &root), Relevance::Ignore);
    let finding = |rule: &str, file: &str| Finding {
        rule_id: rule.into(),
        severity: Severity::High,
        file: file.into(),
        line: 1,
        column: 1,
        snippet: vec![],
        message: None,
        evidence: None,
        client_exposed: false,
        confidence: Default::default(),
        why: Vec::new(),
        fingerprint: "x".into(),
        meta: Default::default(),
    };
    assert!(f.hides(&finding("LP-CFG-003", "src/a.ts")));
    assert!(f.hides(&finding("LP-SUPA-001", "examples/a.sql")));
    assert!(!f.hides(&finding("LP-SUPA-001", "supabase/a.sql")));
    // An invalid lockpick.toml is ignored as a whole.
    write(&root, "lockpick.toml", "[paths\nignore = 1");
    let f = Filter::load(&root);
    assert_eq!(
        f.relevance(&root, &root.join("examples/a.ts")),
        Relevance::Scan
    );
}

/// Every folder the watcher skips is one the engine does not read either,
/// so skipping its changes can never hide a finding.
#[test]
fn skipped_dirs_are_skipped_by_the_engine() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(root, "index.js", "export const a = 1;\n");
    for d in SKIP_DIRS {
        write(root, &format!("{d}/x.js"), "export const b = 2;\n");
    }
    write(root, ".next/cache/x.js", "export const c = 3;\n");
    let r = lockpick_engine::scan(root, &lockpick_engine::ScanOptions::default()).unwrap();
    assert_eq!(r.files_scanned, 1, "the engine read a skipped folder");
}

#[test]
fn notices_name_the_rule_and_file_only() {
    let item = |regressed| AlertItem {
        fingerprint: "f".into(),
        rule_id: "LP-SUPA-001".into(),
        severity: Severity::Critical,
        title: L::new("Table without RLS", "Tabela sem RLS"),
        file: "supabase/migrations/x.sql".into(),
        line: 9,
        regressed,
    };
    let n = Notice {
        project_name: "shop".into(),
        items: vec![item(false)],
        total: 1,
        lang: Lang::Pt,
    };
    assert_eq!(
        n.text(),
        (
            "Brecha nova em shop".to_string(),
            "LP-SUPA-001 · Tabela sem RLS · supabase/migrations/x.sql:9".to_string()
        )
    );
    let n = Notice {
        project_name: "shop".into(),
        items: vec![item(false), item(true)],
        total: 3,
        lang: Lang::En,
    };
    let (title, body) = n.text();
    assert_eq!(title, "A fixed hole is back in shop");
    assert!(body.ends_with("(and 2 more)"), "{body}");
}

#[test]
fn the_alert_is_capped_worst_first() {
    let findings: Vec<Finding> = (0..ALERT_MAX + 5)
        .map(|i| Finding {
            rule_id: "LP-SUPA-001".into(),
            severity: if i == ALERT_MAX + 4 {
                Severity::Critical
            } else {
                Severity::Low
            },
            file: format!("f{i}.sql"),
            line: 1,
            column: 1,
            snippet: vec![],
            message: None,
            evidence: None,
            client_exposed: false,
            confidence: Default::default(),
            why: Vec::new(),
            fingerprint: format!("fp{i}"),
            meta: Default::default(),
        })
        .collect();
    let reference: HashSet<String> = ["fp0".to_string()].into();
    let (items, total) = alert_of(&findings, &reference, &HashSet::new(), &Filter::default());
    assert_eq!(total, ALERT_MAX + 4);
    assert_eq!(items.len(), ALERT_MAX);
    assert_eq!(items[0].severity, Severity::Critical);
    assert!(items.iter().all(|i| i.fingerprint != "fp0"));
}
