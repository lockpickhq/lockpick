// SPDX-License-Identifier: AGPL-3.0-only
#![no_main]

libfuzzer_sys::fuzz_target!(|data: &[u8]| lockpick_engine_fuzz::scan_project(data));
