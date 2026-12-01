// SPDX-License-Identifier: AGPL-3.0-only
//! The PDF report (D20), typeset by Typst.
//!
//! The template (`assets/report.typ`) is fixed and compiled into the binary.
//! The report reaches it only as data: the view is serialized to JSON and the
//! template reads it with `json(...)`, so no text from a report is ever
//! parsed as Typst markup or code. The world the compiler sees has exactly
//! four kinds of files: the template, the data, the Lockpick lockup and the
//! agency logo. No file system, no packages, no system fonts, no clock: the
//! same input gives the same PDF on every machine.

use std::sync::OnceLock;

use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime, Duration, Smart};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_layout::PagedDocument;
use typst_pdf::{PdfOptions, PdfStandard, PdfStandards};

use crate::model::View;
use crate::Error;

const TEMPLATE: &str = include_str!("../assets/report.typ");
const LOCKUP: &[u8] = include_bytes!("../assets/lockup.svg");

/// Geist and Geist Mono (OFL-1.1, `fonts/OFL.txt`), static instances.
const FONTS: [&[u8]; 6] = [
    include_bytes!("../fonts/Geist-Regular.ttf"),
    include_bytes!("../fonts/Geist-Medium.ttf"),
    include_bytes!("../fonts/Geist-SemiBold.ttf"),
    include_bytes!("../fonts/Geist-Italic.ttf"),
    include_bytes!("../fonts/GeistMono-Regular.ttf"),
    include_bytes!("../fonts/GeistMono-Medium.ttf"),
];

struct Shared {
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
}

/// Parsed once per process: the library and the fonts do not change.
fn shared() -> &'static Shared {
    static SHARED: OnceLock<Shared> = OnceLock::new();
    SHARED.get_or_init(|| {
        let fonts: Vec<Font> = FONTS
            .iter()
            .flat_map(|data| Font::iter(Bytes::new(*data)))
            .collect();
        Shared {
            library: LazyHash::new(Library::default()),
            book: LazyHash::new(FontBook::from_fonts(&fonts)),
            fonts,
        }
    })
}

fn id(path: &str) -> FileId {
    let vpath = VirtualPath::new(path).expect("a fixed, valid path");
    RootedPath::new(VirtualRoot::Project, vpath).intern()
}

struct ReportWorld {
    main: FileId,
    data_id: FileId,
    lockup_id: FileId,
    logo_id: FileId,
    source: Source,
    data: Bytes,
    logo: Option<Bytes>,
}

impl World for ReportWorld {
    fn library(&self) -> &LazyHash<Library> {
        &shared().library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &shared().book
    }

    fn main(&self) -> FileId {
        self.main
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main {
            Ok(self.source.clone())
        } else {
            Err(FileError::NotSource)
        }
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if id == self.data_id {
            Ok(self.data.clone())
        } else if id == self.lockup_id {
            Ok(Bytes::new(LOCKUP))
        } else if id == self.logo_id {
            self.logo.clone().ok_or(FileError::AccessDenied)
        } else if id == self.main {
            Ok(Bytes::from_string(self.source.clone()))
        } else {
            Err(FileError::AccessDenied)
        }
    }

    fn font(&self, index: usize) -> Option<Font> {
        shared().fonts.get(index).cloned()
    }

    fn today(&self, _: Option<Duration>) -> Option<Datetime> {
        // The template never asks; a report shows the date it was given.
        None
    }
}

pub fn render(view: &View) -> Result<Vec<u8>, Error> {
    let data = serde_json::to_vec(view).map_err(|e| Error::Pdf(e.to_string()))?;
    let logo_ext = view
        .brand
        .as_ref()
        .and_then(|b| b.logo.as_ref())
        .map(|l| l.format.ext())
        .unwrap_or("png");
    let main = id("/report.typ");
    let world = ReportWorld {
        main,
        data_id: id("/data.json"),
        lockup_id: id("/lockup.svg"),
        logo_id: id(&format!("/logo.{logo_ext}")),
        source: Source::new(main, TEMPLATE.to_string()),
        data: Bytes::new(data),
        logo: view
            .brand
            .as_ref()
            .and_then(|b| b.logo.as_ref())
            .map(|l| Bytes::new(l.bytes.clone())),
    };

    let document: PagedDocument = typst::compile(&world)
        .output
        .map_err(|errors| Error::Pdf(diagnostics(&errors)))?;

    let options = PdfOptions {
        // Stable per report and project: the same input, the same PDF.
        ident: Smart::Custom(format!(
            "lockpick-report/{}/{}",
            view.project.as_deref().unwrap_or(""),
            view.date_iso.as_deref().unwrap_or("")
        )),
        creator: Smart::Custom(Some(view.tool.clone())),
        timestamp: None,
        standards: PdfStandards::new(&[PdfStandard::Ua_1])
            .map_err(|e| Error::Pdf(format!("{e:?}")))?,
        ..PdfOptions::default()
    };
    typst_pdf::pdf(&document, &options).map_err(|errors| Error::Pdf(diagnostics(&errors)))
}

fn diagnostics(errors: &[typst::diag::SourceDiagnostic]) -> String {
    errors
        .iter()
        .map(|e| e.message.to_string())
        .collect::<Vec<_>>()
        .join("; ")
}
