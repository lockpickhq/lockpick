// SPDX-License-Identifier: AGPL-3.0-only
//! # Lockpick report renderer
//!
//! Turns a [`lockpick.report.v1`](lockpick_report_schema) document into the
//! report people read: a self-contained HTML page, Markdown, and (feature
//! `pdf`, on by default) a PDF typeset by Typst. The CLI (`--format html|md`)
//! and the desktop app call the same functions, so the same report renders to
//! the same bytes everywhere (C14).
//!
//! - **Deterministic.** Nothing reads the clock, the environment or the
//!   network: the date and the branding come in [`Options`].
//! - **Self-contained.** The HTML embeds its fonts and images as `data:` URLs
//!   and has no scripts; its Content Security Policy allows only its own
//!   stylesheet (by hash), fonts and images. The PDF embeds its fonts and is
//!   built from a fixed template that reads the report as data, never as code.
//! - **Branded (D21).** An agency's name, client, logo and accent color go on
//!   the report through [`Brand`], validated before use.
//!
//! ```
//! let text = include_str!("../../report-schema/tests/fixtures/empty-folder.json");
//! let report: lockpick_report_schema::Report = serde_json::from_str(text).unwrap();
//! let html = lockpick_report::html(&report, &lockpick_report::Options::default()).unwrap();
//! assert!(html.starts_with("<!doctype html>"));
//! assert!(!html.contains("<script"));
//! ```

mod brand;
mod html;
mod i18n;
mod markdown;
mod model;
#[cfg(feature = "pdf")]
mod pdf;

pub use brand::{Brand, Logo, LogoFormat, MAX_LOGO, MAX_NAME};
pub use i18n::Date;
use lockpick_report_schema::Report;

/// What the report itself does not carry.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// The project's name on the cover. Default: the last part of `root`
    /// (nothing when the root was redacted to `.`).
    pub project: Option<String>,
    /// When the scan ran. Without it the report shows no date.
    pub date: Option<Date>,
    pub brand: Option<Brand>,
    /// Findings fixed and then confirmed gone by a new scan.
    pub fixed: Vec<Fixed>,
    /// Digest of the scan's attestation (`sha256:…`), when there is one.
    pub attestation: Option<String>,
}

/// A finding that was fixed and verified.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fixed {
    pub rule_id: String,
    pub title: String,
    pub file: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The report breaks a rule of the format (see `Report::check`).
    Report(String),
    /// The branding was refused.
    Brand(String),
    /// An option was refused.
    Options(String),
    /// The PDF engine failed. Always a bug in the template: report it.
    Pdf(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Report(e) => write!(f, "invalid report: {e}"),
            Error::Brand(e) => write!(f, "invalid branding: {e}"),
            Error::Options(e) => write!(f, "invalid option: {e}"),
            Error::Pdf(e) => write!(f, "could not build the PDF: {e}"),
        }
    }
}

impl std::error::Error for Error {}

/// The report as one HTML file with everything inside.
pub fn html(report: &Report, opts: &Options) -> Result<String, Error> {
    let view = model::View::build(report, opts)?;
    Ok(html::render(&view))
}

/// The report as GitHub-flavored Markdown (for pull requests and issues).
/// It carries no images: the logo stays out, the agency name stays in.
pub fn markdown(report: &Report, opts: &Options) -> Result<String, Error> {
    let view = model::View::build(report, opts)?;
    Ok(markdown::render(&view))
}

/// The report as a PDF: cover, summary, scores, findings with their proof,
/// what was fixed, and a technical appendix. Tagged for screen readers.
#[cfg(feature = "pdf")]
pub fn pdf(report: &Report, opts: &Options) -> Result<Vec<u8>, Error> {
    let view = model::View::build(report, opts)?;
    pdf::render(&view)
}
