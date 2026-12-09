// SPDX-License-Identifier: AGPL-3.0-only
//! The tray icon (0.3.1): the grade of the open project, drawn here as a small
//! tile in the grade's color, its project and score in the tooltip, and a
//! system notification when a new scan of a project scores lower than the scan
//! before it. Everything comes from the local history (store.rs): the tray
//! reads no file of the project and sends nothing anywhere.

use crate::store::{ScanSummary, Store};
use lockpick_engine::Lang;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Runtime};
use tauri_plugin_notification::NotificationExt;

const ID: &str = "main";
const SIZE: u32 = 32;

/// What the tray shows for one scan, read from the history.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub project: String,
    pub grade: String,
    pub score: u32,
    /// The scan before it scored higher: (its grade, its score).
    pub worse_than: Option<(String, u32)>,
}

/// A new scan is worse than the one before when its score is lower. Pure, so
/// the rule is tested without a tray.
pub fn worse(before: Option<u32>, now: u32) -> bool {
    before.is_some_and(|b| now < b)
}

/// The same rule as the watcher's notifications: only when the user left
/// them on (Settings, `watch_notify`) and the window is in the background
/// (in front, the page already shows the grade).
pub fn should_notify(enabled: bool, in_front: bool) -> bool {
    enabled && !in_front
}

/// The tray's view of `scan_id` in a history (newest first), and the scan right
/// before it. `None` when the scan is not in the history.
pub fn shown(project: &str, history: &[ScanSummary], scan_id: &str) -> Option<Shown> {
    let i = history.iter().position(|s| s.id == scan_id)?;
    let now = &history[i];
    let before = history.get(i + 1);
    let worse_than = before
        .filter(|b| worse(Some(b.score), now.score))
        .map(|b| (b.grade.to_string(), b.score));
    Some(Shown {
        project: project.to_string(),
        grade: now.grade.to_string(),
        score: now.score,
        worse_than,
    })
}

/// Tooltip text: "Lockpick · shop · grade F (28/100)".
pub fn tooltip(s: Option<&Shown>, lang: Lang) -> String {
    let pt = lang == Lang::Pt;
    match s {
        None if pt => "Lockpick · nenhum projeto aberto".into(),
        None => "Lockpick · no project open".into(),
        Some(s) => {
            let mut t = if pt {
                format!(
                    "Lockpick · {} · nota {} ({}/100)",
                    s.project, s.grade, s.score
                )
            } else {
                format!(
                    "Lockpick · {} · grade {} ({}/100)",
                    s.project, s.grade, s.score
                )
            };
            if let Some((g, _)) = &s.worse_than {
                t.push_str(&if pt {
                    format!(" · piorou, era {g}")
                } else {
                    format!(" · worse, was {g}")
                });
            }
            t
        }
    }
}

/// Title and body of the "the grade got worse" notification. Project name and
/// numbers only: never a file, a snippet or a secret.
pub fn notice(s: &Shown, lang: Lang) -> Option<(String, String)> {
    let (g, before) = s.worse_than.as_ref()?;
    Some(if lang == Lang::Pt {
        (
            format!("A nota de {} piorou: {} → {}", s.project, g, s.grade),
            format!("A varredura nova deu {}/100; a anterior, {}/100. Abra o Lockpick para ver o que mudou.", s.score, before),
        )
    } else {
        (
            format!("{}'s grade got worse: {} → {}", s.project, g, s.grade),
            format!("The new scan scored {}/100; the one before, {}/100. Open Lockpick to see what changed.", s.score, before),
        )
    })
}

/// Whether this system can show a tray icon. Linux: tray-icon loads
/// libayatana-appindicator3 (or libappindicator3) when the icon is built and
/// panics when neither is installed; without them the app opens with no tray.
#[cfg(target_os = "linux")]
pub fn available() -> bool {
    ["libayatana-appindicator3.so.1", "libappindicator3.so.1"]
        .iter()
        // SAFETY: both are plain GTK libraries with no load-time side effects;
        // the handle is dropped (dlclose) right away.
        .any(|name| unsafe { libloading::Library::new(name) }.is_ok())
}

#[cfg(not(target_os = "linux"))]
pub fn available() -> bool {
    true
}

/// Runs `make` (the tray's creation) so that neither an error nor a panic in
/// it stops the app: true when the tray is there.
pub fn guarded(make: impl FnOnce() -> tauri::Result<()>) -> bool {
    matches!(
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(make)),
        Ok(Ok(()))
    )
}

/// Creates the tray icon: no project yet, "Open" and "Quit" in its menu, a
/// left click brings the window to the front.
pub fn create<R: Runtime>(app: &AppHandle<R>, lang: Lang) -> tauri::Result<()> {
    let pt = lang == Lang::Pt;
    let open = MenuItem::with_id(
        app,
        "tray-open",
        if pt {
            "Abrir o Lockpick"
        } else {
            "Open Lockpick"
        },
        true,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(
        app,
        "tray-quit",
        if pt { "Sair" } else { "Quit" },
        true,
        None::<&str>,
    )?;
    let menu = Menu::with_items(app, &[&open, &quit])?;
    TrayIconBuilder::with_id(ID)
        .icon(icon(None, false))
        .tooltip(tooltip(None, lang))
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id.as_ref() {
            "tray-open" => crate::reveal(app),
            "tray-quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = e
            {
                crate::reveal(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

/// Shows `scan_id` of `project_id` in the tray and, the first time a scan is
/// worse than the one before it, sends the system notification. Called after
/// every scan, fix and undo, by the watcher, and when a project is opened.
pub fn show<R: Runtime>(
    app: &AppHandle<R>,
    store: &Store,
    project_id: &str,
    scan_id: &str,
    lang: Lang,
) {
    let Ok(history) = store.history(project_id) else {
        return;
    };
    let name = store
        .projects()
        .into_iter()
        .find(|p| p.id == project_id)
        .map(|p| p.name)
        .unwrap_or_else(|| "Lockpick".into());
    let Some(s) = shown(&name, &history, scan_id) else {
        return;
    };
    if let Some(tray) = app.tray_by_id(ID) {
        let _ = tray.set_icon(Some(icon(Some(&s.grade), s.worse_than.is_some())));
        let _ = tray.set_tooltip(Some(tooltip(Some(&s), lang)));
    }
    let Some((title, body)) = notice(&s, lang) else {
        return;
    };
    // Once per scan, also across restarts (the store keeps the id). A scan
    // seen with the window in front counts as warned: the page showed it.
    let first = store.mark_tray_warned(project_id, scan_id).unwrap_or(false);
    if first && should_notify(store.watch_notify(), crate::in_front(app)) {
        let _ = app.notification().builder().title(title).body(body).show();
    }
}

// ---------- the icon ----------

/// The grade's color, from the v3 tokens (dark set: the tray sits on the
/// system's bar, which is dark on every default Windows and macOS theme).
fn color(grade: Option<&str>) -> [u8; 3] {
    match grade.map(|g| g.trim_end_matches('+')) {
        Some("A") | Some("B") => [0x4c, 0xd4, 0x7f],
        Some("C") => [0xe2, 0xb8, 0x52],
        Some("D") => [0xff, 0x9f, 0x45],
        Some("F") => [0xff, 0x7a, 0x70],
        _ => [0x8f, 0x97, 0xff],
    }
}

/// 5×7 glyphs of the letters the tray draws, one byte per row, high bit left.
fn glyph(c: char) -> [u8; 7] {
    match c {
        'A' => [0x0e, 0x11, 0x11, 0x1f, 0x11, 0x11, 0x11],
        'B' => [0x1e, 0x11, 0x11, 0x1e, 0x11, 0x11, 0x1e],
        'C' => [0x0e, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0e],
        'D' => [0x1e, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1e],
        'F' => [0x1f, 0x10, 0x10, 0x1e, 0x10, 0x10, 0x10],
        _ => [0x0e, 0x11, 0x01, 0x06, 0x04, 0x00, 0x04],
    }
}

/// A 32×32 RGBA tile: rounded square in the grade's color, the letter in dark
/// ink, and a red dot in the corner when the last scan made the grade worse.
pub fn pixels(grade: Option<&str>, worse: bool) -> Vec<u8> {
    let n = SIZE as i32;
    let [r, g, b] = color(grade);
    let ink = [0x0c, 0x0e, 0x14];
    let mut px = vec![0u8; (SIZE * SIZE * 4) as usize];
    let radius = 7;
    let inside = |x: i32, y: i32| {
        let cx = x.clamp(radius, n - 1 - radius);
        let cy = y.clamp(radius, n - 1 - radius);
        let (dx, dy) = (x - cx, y - cy);
        dx * dx + dy * dy <= radius * radius
    };
    let mut put = |x: i32, y: i32, c: [u8; 3]| {
        let i = ((y * n + x) * 4) as usize;
        px[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 0xff]);
    };
    for y in 0..n {
        for x in 0..n {
            if inside(x, y) {
                put(x, y, [r, g, b]);
            }
        }
    }
    // The letter, 3 px per glyph pixel: 15×21, centered.
    let letter = grade.and_then(|g| g.chars().next()).unwrap_or('?');
    let rows = glyph(letter);
    let (ox, oy) = ((n - 15) / 2, (n - 21) / 2);
    for (gy, row) in rows.iter().enumerate() {
        for gx in 0..5 {
            if row & (0x10 >> gx) != 0 {
                for sy in 0..3 {
                    for sx in 0..3 {
                        put(ox + gx * 3 + sx, oy + gy as i32 * 3 + sy, ink);
                    }
                }
            }
        }
    }
    if worse {
        // Red dot with a dark ring, top right.
        let (cx, cy) = (n - 6, 5);
        for y in 0..12 {
            for x in n - 12..n {
                let d = (x - cx) * (x - cx) + (y - cy) * (y - cy);
                if d <= 30 {
                    put(x, y, if d <= 16 { [0xe5, 0x3e, 0x30] } else { ink });
                }
            }
        }
    }
    px
}

fn icon(grade: Option<&str>, worse: bool) -> Image<'static> {
    Image::new_owned(pixels(grade, worse), SIZE, SIZE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::ScanKind;

    fn scan(id: &str, score: u32, grade: &'static str) -> ScanSummary {
        ScanSummary {
            id: id.into(),
            scanned_at: 0,
            kind: ScanKind::Scan,
            rule_id: None,
            verified: 0,
            score,
            grade,
            open: 0,
            critical: 0,
            high: 0,
            categories: Vec::new(),
        }
    }

    #[test]
    fn a_failing_tray_never_stops_the_app() {
        assert!(guarded(|| Ok(())));
        assert!(!guarded(|| Err(tauri::Error::FailedToReceiveMessage)));
        assert!(!guarded(|| panic!("libayatana-appindicator3 not found")));
    }

    #[test]
    fn notifies_like_the_watcher() {
        assert!(should_notify(true, false));
        assert!(!should_notify(true, true), "in front: the page shows it");
        assert!(!should_notify(false, false), "turned off in Settings");
        assert!(!should_notify(false, true));
    }

    #[test]
    fn worse_only_when_the_score_drops() {
        assert!(worse(Some(60), 41));
        assert!(!worse(Some(60), 60));
        assert!(!worse(Some(41), 60));
        assert!(
            !worse(None, 10),
            "a first scan has nothing to be worse than"
        );
    }

    #[test]
    fn shown_compares_with_the_scan_right_before() {
        // Newest first, as store.history returns it.
        let h = [scan("c", 28, "F"), scan("b", 61, "D"), scan("a", 90, "A")];
        let s = shown("shop", &h, "c").unwrap();
        assert_eq!(s.worse_than, Some(("D".into(), 61)));
        assert_eq!(
            shown("shop", &h, "b").unwrap().worse_than,
            Some(("A".into(), 90))
        );
        assert_eq!(shown("shop", &h, "a").unwrap().worse_than, None);
        assert!(shown("shop", &h, "zz").is_none());
        let better = [scan("d", 70, "C"), scan("c", 28, "F")];
        assert_eq!(shown("shop", &better, "d").unwrap().worse_than, None);
    }

    #[test]
    fn texts_name_the_project_and_grades_only() {
        let s = Shown {
            project: "shop".into(),
            grade: "F".into(),
            score: 28,
            worse_than: Some(("D".into(), 61)),
        };
        let (t, b) = notice(&s, Lang::Pt).unwrap();
        assert_eq!(t, "A nota de shop piorou: D → F");
        assert!(b.contains("28/100") && b.contains("61/100"));
        let (t, _) = notice(&s, Lang::En).unwrap();
        assert_eq!(t, "shop's grade got worse: D → F");
        assert_eq!(
            tooltip(Some(&s), Lang::Pt),
            "Lockpick · shop · nota F (28/100) · piorou, era D"
        );
        let ok = Shown {
            worse_than: None,
            ..s
        };
        assert!(notice(&ok, Lang::Pt).is_none());
        assert_eq!(
            tooltip(Some(&ok), Lang::En),
            "Lockpick · shop · grade F (28/100)"
        );
    }

    #[test]
    fn icon_is_a_32px_tile_with_a_letter_and_the_worse_dot() {
        let px = pixels(Some("F"), false);
        assert_eq!(px.len(), 32 * 32 * 4);
        let at =
            |px: &[u8], x: usize, y: usize| px[(y * 32 + x) * 4..(y * 32 + x) * 4 + 4].to_vec();
        assert_eq!(at(&px, 0, 0)[3], 0, "rounded corner is transparent");
        assert_eq!(at(&px, 16, 30), vec![0xff, 0x7a, 0x70, 0xff], "F is red");
        assert_eq!(
            at(&px, 9, 6),
            vec![0x0c, 0x0e, 0x14, 0xff],
            "top bar of the F in ink"
        );
        let dot = pixels(Some("F"), true);
        assert_eq!(at(&dot, 26, 5), vec![0xe5, 0x3e, 0x30, 0xff]);
        assert_ne!(pixels(Some("A"), false), pixels(Some("C"), false));
    }
}
