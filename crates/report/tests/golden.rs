// SPDX-License-Identifier: AGPL-3.0-only
//! Golden files: the HTML and Markdown of every report-schema fixture, byte
//! for byte. The CLI and the desktop render through this crate, so these
//! files are what both of them produce (C14).
//!
//! `LOCKPICK_BLESS=1 cargo test -p lockpick-report` rewrites them; review the
//! diff like any other change to the report.

use std::path::{Path, PathBuf};

use lockpick_report::{Brand, Date, Fixed, Logo, Options};
use lockpick_report_schema::Report;

const FIXTURES: [&str; 5] = [
    "why-and-confidence",
    "next-supabase-vulnerable",
    "next-supabase-safe",
    "vite-firebase-vulnerable",
    "empty-folder",
];

fn fixture(name: &str) -> Report {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../report-schema/tests/fixtures")
        .join(format!("{name}.json"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn golden(file: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(file)
}

/// The embedded fonts are the same bytes in every report (and 130 KB of
/// base64): the golden files keep everything else.
fn without_fonts(html: &str) -> String {
    const AT: &str = "url(data:font/woff2;base64,";
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(i) = rest.find(AT) {
        out.push_str(&rest[..i + AT.len()]);
        out.push_str("...");
        rest = &rest[i + AT.len()..];
        rest = &rest[rest.find(')').unwrap()..];
    }
    out.push_str(rest);
    out
}

fn check(file: &str, got: &str) {
    let got = &if file.ends_with(".html") {
        without_fonts(got)
    } else {
        got.to_string()
    };
    let path = golden(file);
    if std::env::var_os("LOCKPICK_BLESS").is_some() {
        std::fs::write(&path, got).unwrap();
        return;
    }
    let want = std::fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("{file} is missing: run with LOCKPICK_BLESS=1"))
        .replace("\r\n", "\n");
    assert!(
        want == *got,
        "{file} changed: run with LOCKPICK_BLESS=1 and review the diff"
    );
}

fn options() -> Options {
    Options {
        date: Date::new(2026, 3, 4),
        ..Options::default()
    }
}

/// The two clients of the D21 check: different names, colors and logos,
/// nothing but options.
fn agency(client: &str, accent: &str, logo: &str) -> Options {
    Options {
        project: Some("loja-demo".into()),
        brand: Some(Brand {
            agency: "Estúdio Exemplo".into(),
            client: Some(client.into()),
            logo: Some(Logo::sniff(logo.as_bytes().to_vec()).unwrap()),
            accent: Some(accent.into()),
            white_label: false,
        }),
        fixed: vec![Fixed {
            rule_id: "LP-SUPA-001".into(),
            title: "Tabela sem Row Level Security".into(),
            file: Some("supabase/migrations/0001_init.sql".into()),
        }],
        attestation: Some(format!("sha256:{}", "3f".repeat(32))),
        ..options()
    }
}

const LOGO_A: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 120 28\"><rect width=\"28\" height=\"28\" fill=\"#0f6e66\"/><text x=\"36\" y=\"20\" font-family=\"sans-serif\" font-size=\"16\" fill=\"#111\">Exemplo</text></svg>";
const LOGO_B: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 120 28\"><circle cx=\"14\" cy=\"14\" r=\"14\" fill=\"#7a3fc0\"/><text x=\"36\" y=\"20\" font-family=\"sans-serif\" font-size=\"16\" fill=\"#111\">Exemplo</text></svg>";

#[test]
fn html_and_markdown_match_the_golden_files() {
    for name in FIXTURES {
        let r = fixture(name);
        check(
            &format!("{name}.html"),
            &lockpick_report::html(&r, &options()).unwrap(),
        );
        check(
            &format!("{name}.md"),
            &lockpick_report::markdown(&r, &options()).unwrap(),
        );
    }
    let r = fixture("next-supabase-vulnerable");
    let a = agency("Padaria Aurora", "#0f6e66", LOGO_A);
    check("agency.html", &lockpick_report::html(&r, &a).unwrap());
    check("agency.md", &lockpick_report::markdown(&r, &a).unwrap());
}

#[test]
fn rendering_is_deterministic() {
    let r = fixture("next-supabase-vulnerable");
    let a = lockpick_report::html(&r, &options()).unwrap();
    let b = lockpick_report::html(&r.clone(), &options()).unwrap();
    assert_eq!(a, b);
}

/// The HTML has no script, loads nothing and declares a CSP that allows only
/// its own stylesheet.
#[test]
fn html_is_self_contained() {
    for name in FIXTURES {
        let html = lockpick_report::html(&fixture(name), &options()).unwrap();
        let lower = html.to_ascii_lowercase();
        assert!(!lower.contains("<script"), "{name}");
        for attr in ["src=\"", "url("] {
            for (i, _) in lower.match_indices(attr) {
                let v = &lower[i + attr.len()..];
                assert!(
                    v.starts_with("data:") || v.starts_with('#'),
                    "{name}: {attr}{}",
                    &v[..40.min(v.len())]
                );
            }
        }
        // Only reference links leave the page, and only to https.
        for (i, _) in lower.match_indices("href=\"") {
            let v = &lower[i + 6..];
            assert!(
                v.starts_with('#') || v.starts_with("https://"),
                "{name}: {}",
                &v[..40.min(v.len())]
            );
        }
        let csp_at = html.find("Content-Security-Policy").unwrap();
        assert!(
            csp_at < html.find("<style>").unwrap(),
            "the CSP comes before the style"
        );
        assert!(html.contains("default-src 'none'; style-src 'sha256-"));
        assert_eq!(html.matches("<style>").count(), 1);
        // Geist and Geist Mono, Latin and Latin Extended, inside the file.
        assert_eq!(html.matches("url(data:font/woff2;base64,").count(), 4);
        assert!(!lower.contains("style=\""), "no inline style attributes");
    }
}

/// The CSP hash is the hash of the one stylesheet, so the browser applies it.
#[test]
fn csp_hash_matches_the_stylesheet() {
    use base64::Engine as _;
    use sha2::Digest as _;
    let html = lockpick_report::html(&fixture("empty-folder"), &options()).unwrap();
    let style = &html[html.find("<style>").unwrap() + 7..html.find("</style>").unwrap()];
    let hash = base64::engine::general_purpose::STANDARD.encode(sha2::Sha256::digest(style));
    assert!(html.contains(&format!("'sha256-{hash}'")));
}

/// Text from a report is escaped wherever it lands.
#[test]
fn hostile_report_text_stays_text() {
    let mut r = fixture("next-supabase-vulnerable");
    let evil =
        "</style><script>alert(1)</script><img src=x onerror=alert(1)>[x](javascript:alert(1))";
    for f in &mut r.findings {
        f.title = evil.into();
        f.explain = format!("`{evil}` {evil}");
        f.file = evil.into();
        f.snippet[0].text = evil.into();
        f.references = vec!["javascript:alert(1)".into(), evil.into()];
        f.evidence = Some(evil.into());
    }
    for g in &mut r.groups {
        g.title = evil.into();
        g.rule_id = evil.into();
    }
    r.root = evil.into();
    let mut opts = options();
    opts.project = Some(evil.into());
    let html = lockpick_report::html(&r, &opts).unwrap();
    assert!(!html.contains("<script"));
    assert!(!html.contains("<img src=x"));
    assert!(!html.contains("href=\"javascript"));
    let md = lockpick_report::markdown(&r, &opts).unwrap();
    let prose = outside_code(&md);
    for bad in ["<script", "<img", "](javascript", "<javascript"] {
        assert!(!prose.contains(bad), "{bad} outside code");
    }
}

/// The Markdown with code spans and fences removed: what GitHub would read
/// as markup.
fn outside_code(md: &str) -> String {
    let mut out = String::new();
    let mut fenced = false;
    for line in md.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        let mut rest = line;
        while let Some(i) = rest.find('`') {
            out.push_str(&rest[..i]);
            let run = rest[i..].chars().take_while(|&c| c == '`').count();
            let fence = "`".repeat(run);
            let after = &rest[i + run..];
            match after.find(&fence) {
                Some(j) => rest = &after[j + run..],
                None => {
                    rest = after;
                    break;
                }
            }
        }
        out.push_str(rest);
        out.push('\n');
    }
    out
}

/// D21: two clients, two looks, the same code.
#[test]
fn two_agency_clients() {
    let r = fixture("next-supabase-vulnerable");
    let a = lockpick_report::html(&r, &agency("Padaria Aurora", "#0f6e66", LOGO_A)).unwrap();
    let b = lockpick_report::html(&r, &agency("Oficina Boreal", "#7a3fc0", LOGO_B)).unwrap();
    assert!(a.contains("Padaria Aurora") && a.contains("--accent:#0f6e66"));
    assert!(b.contains("Oficina Boreal") && b.contains("--accent:#7a3fc0"));
    assert!(!a.contains("Oficina Boreal"));
    assert!(a.contains("data:image/svg+xml;base64,"));

    let mut white = agency("Padaria Aurora", "#0f6e66", LOGO_A);
    white.brand.as_mut().unwrap().white_label = true;
    let w = lockpick_report::html(&r, &white).unwrap();
    assert!(!w.contains("aria-label=\"Lockpick\""));
    // The appendix still names the tool.
    assert!(w.contains("lockpick 0.1.2"));
}

#[test]
fn invalid_input_is_refused() {
    let mut r = fixture("next-supabase-vulnerable");
    r.summary.findings += 1;
    assert!(matches!(
        lockpick_report::html(&r, &options()),
        Err(lockpick_report::Error::Report(_))
    ));
    let mut opts = options();
    opts.attestation = Some("not-a-digest".into());
    assert!(lockpick_report::html(&fixture("empty-folder"), &opts).is_err());
}

#[cfg(feature = "pdf")]
mod pdf {
    use super::*;

    #[test]
    fn pdf_is_built_and_deterministic() {
        for name in FIXTURES {
            let r = fixture(name);
            let a = lockpick_report::pdf(&r, &options()).unwrap();
            assert!(a.starts_with(b"%PDF-"), "{name}");
            let b = lockpick_report::pdf(&r, &options()).unwrap();
            assert!(a == b, "{name}: two runs, two PDFs");
        }
    }

    #[test]
    fn branded_pdf() {
        let r = fixture("next-supabase-vulnerable");
        let a = lockpick_report::pdf(&r, &agency("Padaria Aurora", "#0f6e66", LOGO_A)).unwrap();
        let b = lockpick_report::pdf(&r, &agency("Oficina Boreal", "#7a3fc0", LOGO_B)).unwrap();
        assert!(a.starts_with(b"%PDF-") && b.starts_with(b"%PDF-"));
        assert_ne!(a, b);
    }

    #[test]
    fn hostile_text_does_not_run_in_typst() {
        let mut r = fixture("next-supabase-vulnerable");
        let evil = "#read(\"/etc/passwd\") ]#{panic()} $x$ #image(\"/data.json\") \\ ` *";
        for f in &mut r.findings {
            f.title = evil.into();
            f.explain = format!("`{evil}` {evil}");
            f.snippet[0].text = evil.into();
        }
        for g in &mut r.groups {
            g.title = evil.into();
        }
        let mut opts = options();
        opts.project = Some(evil.into());
        let pdf = lockpick_report::pdf(&r, &opts).unwrap();
        assert!(pdf.starts_with(b"%PDF-"));
    }
}
