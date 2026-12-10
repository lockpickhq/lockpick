// SPDX-License-Identifier: AGPL-3.0-only
//! The report as a document to hand over (`--format html|md|pdf`), rendered
//! by `lockpick-report`, with the agency's branding when one is given (D21).

use crate::errors::CliError;
use clap::{Args, ValueEnum};
use lockpick_report::{Brand, Date, Logo, Options};
use lockpick_report_schema as schema;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Format {
    /// One self-contained HTML file (no scripts, fonts and images inside).
    Html,
    /// GitHub-flavored Markdown, for pull requests and issues.
    Md,
    /// PDF, tagged for screen readers.
    Pdf,
    /// SVG badge with the grade alone, for a README. Made here, no badge
    /// server: it holds no path or finding.
    Badge,
}

/// How the document looks: who signs it, for whom, and when.
#[derive(Args, Clone, Debug, Default)]
pub struct DocArgs {
    /// Agency that signs the report (html, md, pdf).
    #[arg(long, value_name = "NAME")]
    pub agency: Option<String>,
    /// Client the report is for (needs --agency).
    #[arg(long, value_name = "NAME", requires = "agency")]
    pub client: Option<String>,
    /// Agency logo: PNG, JPEG or SVG up to 512 KB (needs --agency).
    #[arg(long, value_name = "FILE", requires = "agency")]
    pub logo: Option<PathBuf>,
    /// Accent color, #rrggbb (needs --agency).
    #[arg(long, value_name = "COLOR", requires = "agency")]
    pub accent: Option<String>,
    /// Leave Lockpick's mark off the cover and header (needs --agency).
    #[arg(long, requires = "agency")]
    pub white_label: bool,
    /// Project name on the cover [default: the folder's name].
    #[arg(long, value_name = "NAME")]
    pub project: Option<String>,
    /// Date on the cover, YYYY-MM-DD [default: the scan's date].
    #[arg(long, value_name = "DATE")]
    pub date: Option<String>,
}

fn bad(e: impl std::fmt::Display) -> anyhow::Error {
    CliError::bad_document(e.to_string()).into()
}

impl DocArgs {
    /// `date` is used when `--date` is not given.
    fn options(&self, date: Option<Date>) -> anyhow::Result<Options> {
        let date = match &self.date {
            Some(d) => Some(Date::parse_iso(d).ok_or_else(|| bad(format!("--date {d}")))?),
            None => date,
        };
        let brand = match &self.agency {
            None => None,
            Some(agency) => {
                let logo = match &self.logo {
                    None => None,
                    Some(p) => {
                        let bytes = std::fs::read(p)
                            .map_err(|e| bad(format!("--logo {}: {}", p.display(), e.kind())))?;
                        Some(Logo::sniff(bytes).map_err(bad)?)
                    }
                };
                Some(Brand {
                    agency: agency.clone(),
                    client: self.client.clone(),
                    logo,
                    accent: self.accent.clone(),
                    white_label: self.white_label,
                })
            }
        };
        Ok(Options {
            project: self.project.clone(),
            date,
            brand,
            ..Options::default()
        })
    }
}

/// Today in UTC, the date of a scan that just ran.
pub fn today() -> Option<Date> {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs();
    Date::from_unix(secs)
}

/// The day a file was last written (a saved report's scan date).
pub fn modified(path: &std::path::Path) -> Option<Date> {
    let secs = std::fs::metadata(path)
        .ok()?
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs();
    Date::from_unix(secs)
}

pub fn render(
    doc: &schema::Report,
    format: Format,
    args: &DocArgs,
    date: Option<Date>,
) -> anyhow::Result<Vec<u8>> {
    if format == Format::Badge {
        return Ok(crate::badge::svg(doc).into_bytes());
    }
    let opts = args.options(date)?;
    Ok(match format {
        Format::Badge => unreachable!("handled above"),
        Format::Html => lockpick_report::html(doc, &opts).map_err(bad)?.into_bytes(),
        Format::Md => lockpick_report::markdown(doc, &opts)
            .map_err(bad)?
            .into_bytes(),
        #[cfg(feature = "pdf")]
        Format::Pdf => lockpick_report::pdf(doc, &opts).map_err(bad)?,
        #[cfg(not(feature = "pdf"))]
        Format::Pdf => {
            return Err(bad(
                "this build of lockpick has no PDF engine: use --format html and print it to PDF, \
                 the desktop app, or `cargo install lockpick-cli` (feature `pdf`)",
            ))
        }
    })
}
