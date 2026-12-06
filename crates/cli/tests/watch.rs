// SPDX-License-Identifier: AGPL-3.0-only
//! `lockpick watch` end to end (C7): in a project of 500 files, saving a
//! migration without RLS prints the new finding, and removing it again
//! prints it as fixed.

use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// Generous for debug builds on shared CI runners; a release build meets
/// the 2 s goal (the time is printed, see the PR).
const LIMIT: Duration = Duration::from_secs(30);

struct Watching {
    child: Child,
    lines: mpsc::Receiver<String>,
    seen: Vec<String>,
}

impl Drop for Watching {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Watching {
    fn start(dir: &Path, extra: &[&str]) -> Watching {
        let mut child = Command::new(env!("CARGO_BIN_EXE_lockpick"))
            .arg("watch")
            .arg(dir)
            .args(extra)
            .env("NO_COLOR", "1")
            .env("LOCKPICK_NO_HISTORY", "1")
            .env("LOCKPICK_LANG", "en")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("run lockpick watch");
        let (tx, rx) = mpsc::channel();
        let out = child.stdout.take().unwrap();
        std::thread::spawn(move || {
            for line in BufReader::new(out).lines() {
                let Ok(line) = line else { break };
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        Watching {
            child,
            lines: rx,
            seen: Vec::new(),
        }
    }

    /// Waits for a line with every one of `parts`; returns how long it took.
    fn wait_for(&mut self, parts: &[&str]) -> Duration {
        let start = Instant::now();
        loop {
            let left = LIMIT.saturating_sub(start.elapsed());
            match self.lines.recv_timeout(left) {
                Ok(line) => {
                    let hit = parts.iter().all(|p| line.contains(p));
                    self.seen.push(line);
                    if hit {
                        return start.elapsed();
                    }
                }
                Err(_) => panic!(
                    "no line with {parts:?} after {:?}; output so far:\n{}",
                    start.elapsed(),
                    self.seen.join("\n")
                ),
            }
        }
    }

    /// Lines printed after the current point, until `parts` shows up.
    fn lines_until(&mut self, parts: &[&str]) -> Vec<String> {
        let from = self.seen.len();
        self.wait_for(parts);
        self.seen[from..].to_vec()
    }
}

fn project(files: usize) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::write(
        root.join("package.json"),
        r#"{"name":"app","dependencies":{"@supabase/supabase-js":"2.39.0"}}"#,
    )
    .unwrap();
    let m = root.join("supabase/migrations");
    std::fs::create_dir_all(&m).unwrap();
    std::fs::write(
        m.join("20240101000000_init.sql"),
        "create table public.profiles (id uuid primary key, name text);\n\
         alter table public.profiles enable row level security;\n\
         create policy \"own\" on public.profiles for select using (auth.uid() = id);\n",
    )
    .unwrap();
    for i in 0..files.saturating_sub(2) {
        let d = root.join(format!("src/feature{}", i / 25));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(
            d.join(format!("component{i}.tsx")),
            format!(
                "import {{ useState }} from 'react';\n\n\
                 export function Component{i}() {{\n  const [n, setN] = useState({i});\n  \
                 return <button onClick={{() => setN(n + 1)}}>{{n}}</button>;\n}}\n"
            ),
        )
        .unwrap();
    }
    dir
}

#[test]
fn a_migration_without_rls_shows_up_and_reverting_clears_it() {
    let dir = project(500);
    let mut w = Watching::start(dir.path(), &[]);
    w.wait_for(&["Watching", "500 files"]);

    let migration = dir
        .path()
        .join("supabase/migrations/20240201000000_orders.sql");
    std::fs::write(
        &migration,
        "create table public.orders (id bigint primary key, total_cents int);\n",
    )
    .unwrap();
    let took = w.wait_for(&["+ NEW", "LP-SUPA-001", "20240201000000_orders.sql"]);
    eprintln!("new finding printed {took:?} after the save");
    w.wait_for(&["open:"]);

    std::fs::remove_file(&migration).unwrap();
    let after = w.lines_until(&["nothing open"]);
    assert!(
        after
            .iter()
            .any(|l| l.contains("✓ FIXED") && l.contains("LP-SUPA-001")),
        "{after:#?}"
    );
}

#[test]
fn ignored_paths_and_unchanged_saves_print_nothing_new() {
    let dir = project(20);
    std::fs::write(dir.path().join(".lockpickignore"), "legacy/\n").unwrap();
    let mut w = Watching::start(dir.path(), &[]);
    w.wait_for(&["Watching"]);

    // Ignored: no scan at all.
    let legacy = dir.path().join("legacy");
    std::fs::create_dir_all(&legacy).unwrap();
    std::fs::write(
        legacy.join("old.sql"),
        "create table public.old (id int);\n",
    )
    .unwrap();
    // A save that changes nothing that is open.
    std::fs::write(
        dir.path().join("src/feature0/component0.tsx"),
        "export const x = 1;\n",
    )
    .unwrap();
    let lines = w.lines_until(&["no change in what is open"]);
    assert!(
        !lines
            .iter()
            .any(|l| l.contains("legacy") || l.contains("+ NEW")),
        "{lines:#?}"
    );
}
