// SPDX-License-Identifier: AGPL-3.0-only
//! X9: the Windows installers as the plan has them. The installers
//! themselves are checked by hand (docs/desktop-install.md); this holds the
//! configuration that makes them, and the release step that renames them,
//! so a change to either shows here and not at the next tag.

use serde_json::Value;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../..");

fn conf() -> Value {
    serde_json::from_str(include_str!("../tauri.conf.json")).unwrap()
}

#[test]
fn nsis_installs_per_user_in_english_and_portuguese() {
    let nsis = &conf()["bundle"]["windows"]["nsis"];
    // No admin: the app goes to the user's own folder.
    assert_eq!(nsis["installMode"], "currentUser");
    // English first: it is the one a system in any other language gets.
    assert_eq!(
        nsis["languages"],
        serde_json::json!(["English", "PortugueseBR"])
    );
    // The system's language picks one; no extra question before installing.
    assert_eq!(nsis["displayLanguageSelector"], false);
}

#[test]
fn webview2_bootstrapper_is_inside_the_installer() {
    let mode = &conf()["bundle"]["windows"]["webviewInstallMode"];
    assert_eq!(mode["type"], "embedBootstrapper");
    assert_eq!(mode["silent"], true);
}

#[test]
fn one_msi_per_language_and_the_release_publishes_both() {
    let conf = conf();
    assert_eq!(
        conf["bundle"]["windows"]["wix"]["language"],
        serde_json::json!(["en-US", "pt-BR"])
    );
    let release = std::fs::read_to_string(format!("{ROOT}/.github/workflows/release.yml")).unwrap();
    // Each MSI is matched by its exact name: with two of them, a wildcard
    // would match both and stop the release.
    assert!(release
        .contains(r#"one "$B/msi/Lockpick_${V}_x64_en-US.msi" lockpick-desktop-windows-x64.msi"#));
    assert!(release.contains(
        r#"one "$B/msi/Lockpick_${V}_x64_pt-BR.msi" lockpick-desktop-windows-x64-pt-BR.msi"#
    ));
    assert!(!release.contains("_x64_*.msi"));
    // The updater's MSI entry is the English one, under the name it had.
    let sign = std::fs::read_to_string(format!("{ROOT}/packaging/updater-sign.sh")).unwrap();
    assert!(sign.contains("add lockpick-desktop-windows-x64.msi windows-x86_64-msi"));
    assert!(sign.contains("add lockpick-desktop-windows-x64-setup.exe windows-x86_64"));
}

#[test]
fn updater_installs_without_asking_again() {
    // The updater runs the NSIS installer it downloaded with a progress bar
    // and no questions: the user already said yes in the app.
    assert_eq!(
        conf()["plugins"]["updater"]["windows"]["installMode"],
        "passive"
    );
}
