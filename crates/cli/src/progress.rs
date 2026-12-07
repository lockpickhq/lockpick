// SPDX-License-Identifier: AGPL-3.0-only
//! The steps of `lockpick scan` as they really happen (CL2): one line on
//! stderr that rewrites itself while a step runs, then one `✓` line per
//! step with what it covered and how long it took.
//!
//! Only a terminal on stderr sees any of it, so `--json`, pipes and saved
//! reports never change. Without motion (CI, `TERM=dumb`,
//! `LOCKPICK_NO_MOTION`, a screen reader) the line never rewrites: only the
//! finished steps are printed, once.

use crate::render::{self, t};
use lockpick_engine::{Lang, Progress, Report};
use std::io::Write;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Whether a line may rewrite itself: not in CI, not on a dumb terminal,
/// and not when asked to keep still (`LOCKPICK_NO_MOTION=1`, also meant
/// for screen readers, which read every rewrite aloud).
pub fn motion(env: &dyn Fn(&str) -> Option<String>) -> bool {
    env("CI").is_none()
        && env("LOCKPICK_NO_MOTION").is_none()
        && env("TERM").as_deref() != Some("dumb")
}

/// What is shown while scanning.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    /// Nothing (stderr is not a terminal, or machine output was asked for).
    Off,
    /// The finished steps only.
    Still,
    /// The live line, then the finished steps.
    Live,
}

impl Mode {
    pub fn pick(stderr_terminal: bool, machine_output: bool, motion: bool) -> Mode {
        match (stderr_terminal && !machine_output, motion) {
            (false, _) => Mode::Off,
            (true, false) => Mode::Still,
            (true, true) => Mode::Live,
        }
    }
}

#[derive(Default)]
struct Clock {
    /// When each step ended, measured from the start.
    read: Option<Duration>,
    files: Option<Duration>,
    sql: Option<Duration>,
    deps: Option<Duration>,
    last_draw: Option<Instant>,
    drawn: bool,
}

/// Follows a scan through [`Steps::observe`], then prints the steps.
pub struct Steps {
    mode: Mode,
    lang: Lang,
    start: Instant,
    clock: Mutex<Clock>,
}

/// The project-wide analyzers that replay the SQL migrations.
fn is_sql(name: &str) -> bool {
    matches!(
        name,
        "supabase-rls" | "supabase-permissive-policy" | "supabase-insecure-view"
    ) || name.starts_with("postgres-")
}

impl Steps {
    pub fn new(mode: Mode, lang: Lang) -> Steps {
        Steps {
            mode,
            lang,
            start: Instant::now(),
            clock: Mutex::new(Clock::default()),
        }
    }

    /// The progress callback of the scan (it may run on worker threads).
    pub fn observe(&self, p: Progress) {
        if self.mode == Mode::Off {
            return;
        }
        let now = self.start.elapsed();
        let Ok(mut c) = self.clock.lock() else {
            return;
        };
        let lang = self.lang;
        let live = match &p {
            Progress::Reading => Some(t(lang, "reading files…", "lendo arquivos…")),
            Progress::Read { files } => {
                c.read = Some(now);
                Some(t(
                    lang,
                    &format!("{} files read", number(*files, lang)),
                    &format!("{} arquivos lidos", number(*files, lang)),
                ))
            }
            Progress::Files { done, total } => {
                if done == total {
                    c.files = Some(now);
                }
                Some(t(
                    lang,
                    &format!(
                        "rules · {}/{} files",
                        number(*done, lang),
                        number(*total, lang)
                    ),
                    &format!(
                        "regras · {}/{} arquivos",
                        number(*done, lang),
                        number(*total, lang)
                    ),
                ))
            }
            Progress::Analyzer {
                name, done, total, ..
            } => {
                c.files.get_or_insert(now);
                if is_sql(name) {
                    c.sql = Some(now);
                } else if name == "osv-dependencies" {
                    c.deps = Some(now);
                }
                Some(t(
                    lang,
                    &format!("project checks · {done}/{total}"),
                    &format!("checagens do projeto · {done}/{total}"),
                ))
            }
            Progress::Finishing => {
                c.files.get_or_insert(now);
                None
            }
        };
        if self.mode != Mode::Live {
            return;
        }
        let Some(text) = live else {
            return;
        };
        // About 15 redraws a second at most: enough to see it move.
        let due = c
            .last_draw
            .is_none_or(|d| d.elapsed() >= Duration::from_millis(66));
        if !due {
            return;
        }
        c.last_draw = Some(Instant::now());
        c.drawn = true;
        let mut err = anstream::stderr().lock();
        let _ = write!(
            err,
            "\r\x1b[2K  {} {}",
            render::paint(render::dim(), "·"),
            render::paint(render::dim(), &text)
        );
        let _ = err.flush();
    }

    /// Clears the live line and prints one `✓` line per step.
    pub fn finish(&self, report: &Report) {
        if self.mode == Mode::Off {
            return;
        }
        let Ok(c) = self.clock.lock() else {
            return;
        };
        let mut err = anstream::stderr().lock();
        if c.drawn {
            let _ = write!(err, "\r\x1b[2K");
        }
        let _ = err.write_all(self.lines(&c, report).as_bytes());
        let _ = err.flush();
    }

    fn lines(&self, c: &Clock, report: &Report) -> String {
        let lang = self.lang;
        let total = self.start.elapsed();
        let read = c.read.unwrap_or(total);
        let files = c.files.unwrap_or(total).max(read);
        let mut rows = vec![
            (
                t(lang, "files", "arquivos"),
                number(report.files_scanned, lang),
                read,
            ),
            (
                t(lang, "rules", "regras"),
                number(report.rules_run, lang),
                files - read,
            ),
        ];
        if report.stats.sql_files > 0 {
            rows.push((
                "migrations".to_string(),
                number(report.stats.sql_files, lang),
                c.sql.unwrap_or(files).max(files) - files,
            ));
        }
        if report.stats.packages > 0 {
            let n = number(report.stats.packages, lang);
            rows.push((
                t(lang, "dependencies", "dependências"),
                t(lang, &format!("{n} packages"), &format!("{n} pacotes")),
                c.deps.unwrap_or(files).max(files) - files,
            ));
        }
        steps_text(&rows, lang)
    }
}

/// `  ✓ files          1,284          0.4 s`, one per step.
fn steps_text(rows: &[(String, String, Duration)], lang: Lang) -> String {
    let mut out = String::from("\n");
    for (name, what, took) in rows {
        out.push_str(&format!(
            "  {} {:<15}{:<15}{}\n",
            render::paint(render::green(), "✓"),
            name,
            what,
            render::paint(render::dim(), &seconds(*took, lang))
        ));
    }
    out
}

/// `1,284` / `1.284`.
pub fn number(n: usize, lang: Lang) -> String {
    let sep = match lang {
        Lang::En => ',',
        Lang::Pt => '.',
    };
    let digits = n.to_string();
    let mut out = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(sep);
        }
        out.push(d);
    }
    out
}

/// `0.4 s` / `0,4 s`, never `0.0 s` for a step that ran.
pub fn seconds(d: Duration, lang: Lang) -> String {
    let tenths = d.as_millis().div_ceil(100);
    let s = format!("{}.{} s", tenths / 10, tenths % 10);
    match lang {
        Lang::En => s,
        Lang::Pt => s.replace('.', ","),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env_of(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let v: Vec<(String, String)> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        move |k| v.iter().find(|(a, _)| a == k).map(|(_, b)| b.clone())
    }

    #[test]
    fn no_motion_in_ci_on_dumb_terminals_or_when_asked() {
        assert!(motion(&env_of(&[])));
        assert!(!motion(&env_of(&[("CI", "true")])));
        assert!(!motion(&env_of(&[("TERM", "dumb")])));
        assert!(!motion(&env_of(&[("LOCKPICK_NO_MOTION", "1")])));
        assert_eq!(Mode::pick(false, false, true), Mode::Off);
        assert_eq!(Mode::pick(true, true, true), Mode::Off);
        assert_eq!(Mode::pick(true, false, false), Mode::Still);
        assert_eq!(Mode::pick(true, false, true), Mode::Live);
    }

    #[test]
    fn numbers_and_seconds_follow_the_language() {
        assert_eq!(number(1284, Lang::Pt), "1.284");
        assert_eq!(number(1284, Lang::En), "1,284");
        assert_eq!(number(1234567, Lang::En), "1,234,567");
        assert_eq!(number(38, Lang::Pt), "38");
        assert_eq!(seconds(Duration::from_millis(400), Lang::Pt), "0,4 s");
        assert_eq!(seconds(Duration::from_millis(1), Lang::En), "0.1 s");
        assert_eq!(seconds(Duration::ZERO, Lang::En), "0.0 s");
        assert_eq!(seconds(Duration::from_millis(1100), Lang::En), "1.1 s");
    }

    #[test]
    fn steps_are_aligned_and_keep_their_words_without_color() {
        let rows = vec![
            (
                "arquivos".to_string(),
                "1.284".to_string(),
                Duration::from_millis(400),
            ),
            (
                "dependências".to_string(),
                "611 pacotes".to_string(),
                Duration::from_millis(300),
            ),
        ];
        let plain = String::from_utf8(
            anstream::adapter::strip_bytes(steps_text(&rows, Lang::Pt).as_bytes()).into_vec(),
        )
        .unwrap();
        assert_eq!(
            plain,
            "\n  ✓ arquivos       1.284          0,4 s\n  ✓ dependências   611 pacotes    0,3 s\n"
        );
    }

    #[test]
    fn a_silent_scan_prints_nothing() {
        let s = Steps::new(Mode::Off, Lang::En);
        s.observe(Progress::Reading);
        assert!(!s.clock.lock().unwrap().drawn);
    }
}
