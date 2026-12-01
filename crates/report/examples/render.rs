// SPDX-License-Identifier: AGPL-3.0-only
//! Renders a report.v1 JSON file to HTML, Markdown and PDF.
//!
//! ```sh
//! cargo run -p lockpick-report --example render -- report.json out/ \
//!     [--project NAME] [--date 2026-03-04] \
//!     [--agency NAME] [--client NAME] [--logo FILE] [--accent '#1f6feb'] [--white-label]
//! ```

use std::path::PathBuf;
use std::time::Instant;

use lockpick_report::{Brand, Date, Logo, Options};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let input = PathBuf::from(
        args.next()
            .ok_or("usage: render <report.json> <out-dir> [options]")?,
    );
    let out = PathBuf::from(args.next().ok_or("missing <out-dir>")?);
    let mut opts = Options::default();
    let mut brand: Option<Brand> = None;
    while let Some(flag) = args.next() {
        let mut value = || args.next().ok_or(format!("{flag} needs a value"));
        match flag.as_str() {
            "--project" => opts.project = Some(value()?),
            "--date" => {
                let v = value()?;
                let p: Vec<&str> = v.split('-').collect();
                let date = match p.as_slice() {
                    [y, m, d] => Date::new(y.parse()?, m.parse()?, d.parse()?),
                    _ => None,
                };
                opts.date = Some(date.ok_or("--date wants YYYY-MM-DD")?);
            }
            "--agency" => brand.get_or_insert_with(Brand::default).agency = value()?,
            "--client" => brand.get_or_insert_with(Brand::default).client = Some(value()?),
            "--accent" => brand.get_or_insert_with(Brand::default).accent = Some(value()?),
            "--logo" => {
                let bytes = std::fs::read(value()?)?;
                brand.get_or_insert_with(Brand::default).logo = Some(Logo::sniff(bytes)?);
            }
            "--white-label" => brand.get_or_insert_with(Brand::default).white_label = true,
            "--attestation" => opts.attestation = Some(value()?),
            other => return Err(format!("unknown option {other}").into()),
        }
    }
    opts.brand = brand;

    let report: lockpick_report_schema::Report = serde_json::from_slice(&std::fs::read(&input)?)?;
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("report");
    std::fs::create_dir_all(&out)?;

    let t = Instant::now();
    let html = lockpick_report::html(&report, &opts)?;
    let t_html = t.elapsed();
    std::fs::write(out.join(format!("{stem}.html")), &html)?;
    std::fs::write(
        out.join(format!("{stem}.md")),
        lockpick_report::markdown(&report, &opts)?,
    )?;
    let t = Instant::now();
    let pdf = lockpick_report::pdf(&report, &opts)?;
    let t_pdf = t.elapsed();
    std::fs::write(out.join(format!("{stem}.pdf")), &pdf)?;
    eprintln!(
        "{stem}: html {} KB in {t_html:?}, pdf {} KB in {t_pdf:?}",
        html.len() / 1024,
        pdf.len() / 1024
    );
    Ok(())
}
