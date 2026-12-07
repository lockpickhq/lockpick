// SPDX-License-Identifier: AGPL-3.0-only
//! `lockpick ui` / `lockpick scan -i` (C2): the findings in three panels
//! (list, detail, diff), keyboard only, vim and lazygit style keys. A fix is
//! previewed as a diff, proved by a re-scan with the patch applied in memory,
//! written only after `y`, then the project is scanned again and the cursor
//! moves on to the next finding. `u` undoes the last fix (`lockpick undo`).
//!
//! Accessible by design: severity is always a word, never only a color;
//! without color (`--no-color`, `NO_COLOR`) the focus and the selection stay
//! visible as text and border weight; every action is announced on one status
//! line, and the terminal cursor sits on the selected row so screen readers
//! and magnifiers follow it.

mod app;
pub mod theme;
mod view;

pub use app::{App, Job, Pane};

use anyhow::Result;
use lockpick_engine::{Lang, Report};
use ratatui::crossterm::event::{self, Event, KeyEventKind};
use std::path::PathBuf;

/// Scans the project again, with the caller's settings (lockpick.toml).
pub type Rescan<'a> = Box<dyn FnMut() -> Result<Report> + 'a>;

pub struct Options<'a> {
    /// The project folder being looked at.
    pub root: PathBuf,
    pub lang: Lang,
    /// False with --no-color or NO_COLOR: no styles at all, text markers only.
    pub color: bool,
    /// The first scan, already done by the caller.
    pub report: Report,
    pub rescan: Rescan<'a>,
}

/// What happened during the session, for the line printed after it.
#[derive(Debug)]
pub struct Outcome {
    /// The last scan.
    pub report: Report,
    /// Fixes written (and not undone).
    pub fixes: usize,
}

/// Columns of the terminal stdout is attached to, if it is one.
pub fn terminal_width() -> Option<u16> {
    ratatui::crossterm::terminal::size().ok().map(|(w, _)| w)
}

/// Runs the UI until `q`, `Esc` or `Ctrl-C`, then puts the terminal back as
/// it was (also on a panic).
pub fn run(opts: Options<'_>) -> Result<Outcome> {
    let mut app = App::new(opts);
    let mut terminal = ratatui::try_init()?;
    let result = event_loop(&mut terminal, &mut app);
    let restored = ratatui::try_restore();
    result?;
    restored?;
    Ok(app.outcome())
}

fn event_loop(terminal: &mut ratatui::DefaultTerminal, app: &mut App<'_>) -> Result<()> {
    while !app.done() {
        terminal.draw(|f| view::draw(f, app))?;
        let Event::Key(key) = event::read()? else {
            // Resizes and focus changes just redraw.
            continue;
        };
        // Windows also reports releases: act on presses only.
        if key.kind == KeyEventKind::Release {
            continue;
        }
        if let Some(job) = app.key(key) {
            // Scans take a moment: say so before starting.
            app.busy(job);
            terminal.draw(|f| view::draw(f, app))?;
            app.run(job);
        }
    }
    Ok(())
}

/// Draws one frame into a plain buffer (tests, and anything that wants the
/// screen as text).
pub fn render_to_text(app: &App<'_>, width: u16, height: u16) -> String {
    use ratatui::backend::TestBackend;
    let mut t = ratatui::Terminal::new(TestBackend::new(width, height)).expect("test backend");
    t.draw(|f| view::draw(f, app)).expect("draw");
    let buf = t.backend().buffer();
    let mut out = String::new();
    for y in 0..buf.area.height {
        let mut line = String::new();
        for x in 0..buf.area.width {
            line.push_str(buf[(x, y)].symbol());
        }
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out
}

/// Words in both languages.
pub(crate) fn t(lang: Lang, en: &str, pt: &str) -> String {
    match lang {
        Lang::En => en.to_string(),
        Lang::Pt => pt.to_string(),
    }
}

/// A key pressed at a menu (`lockpick` with no command).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuKey {
    Char(char),
    Enter,
    /// Esc or Ctrl-C.
    Quit,
}

/// Waits for one key press without echo or Enter, then puts the terminal
/// back. Nothing is drawn: the screen stays plain text for screen readers.
pub fn read_menu_key() -> Result<MenuKey> {
    use ratatui::crossterm::event::{KeyCode, KeyModifiers};
    use ratatui::crossterm::terminal;
    terminal::enable_raw_mode()?;
    let key = loop {
        let ev = event::read();
        let Ok(Event::Key(k)) = ev else {
            if let Err(e) = ev {
                let _ = terminal::disable_raw_mode();
                return Err(e.into());
            }
            continue;
        };
        if k.kind == KeyEventKind::Release {
            continue;
        }
        match k.code {
            KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => {
                break MenuKey::Quit
            }
            KeyCode::Char(c) => break MenuKey::Char(c),
            KeyCode::Enter => break MenuKey::Enter,
            KeyCode::Esc => break MenuKey::Quit,
            _ => continue,
        }
    };
    terminal::disable_raw_mode()?;
    Ok(key)
}
