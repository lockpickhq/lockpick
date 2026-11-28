// SPDX-License-Identifier: AGPL-3.0-only
// No console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    lockpick_desktop_lib::run()
}
