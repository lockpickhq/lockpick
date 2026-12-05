// SPDX-License-Identifier: AGPL-3.0-only
//! The crate carries copies of shared assets so it can be packaged on its
//! own. These tests keep the copies equal to the sources in the repository.

use std::path::Path;

fn same(copy: &str, source: &str) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let source = root.join(source);
    // Outside the repository (a packaged crate) there is nothing to compare.
    let Ok(want) = std::fs::read_to_string(&source) else {
        return;
    };
    let got = std::fs::read_to_string(root.join(copy)).unwrap();
    assert_eq!(
        got.replace("\r\n", "\n"),
        want.replace("\r\n", "\n"),
        "{copy} is out of date: copy {} over it",
        source.display()
    );
}

#[test]
fn tokens_are_in_sync() {
    same("assets/tokens.css", "../../packages/tokens/dist/tokens.css");
}

#[test]
fn lockup_is_in_sync() {
    same(
        "assets/lockup.svg",
        "../../apps/site/public/brand/lockup.svg",
    );
}
