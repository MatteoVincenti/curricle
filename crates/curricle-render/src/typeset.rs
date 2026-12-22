//! Typst, embedded: a world with our templates and fonts and nothing else.
//!
//! No file, package or system font can be reached. The resume enters as JSON bytes, so none of its text is
//! ever read as Typst markup.

use std::sync::LazyLock;

use curricle_core::print::{PrintDoc, Template};
use sha2::{Digest, Sha256};
use typst::diag::{FileError, FileResult, SourceDiagnostic};
use typst::foundations::{Bytes, Datetime, Dict, Duration, Smart, Value};
use typst::layout::{Abs, Frame, FrameItem};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_layout::PagedDocument;
use typst_pdf::{PdfOptions, PdfStandard, PdfStandards, Timestamp};

use crate::{Error, Pdf, profile, safe_href};

pub(crate) const LIB: &str = include_str!("../templates/lib.typ");
pub(crate) const CLASSIC: &str = include_str!("../templates/classic.typ");
pub(crate) const TECHNICAL: &str = include_str!("../templates/technical.typ");
pub(crate) const EXECUTIVE: &str = include_str!("../templates/executive.typ");

static FONTS: LazyLock<Vec<Font>> = LazyLock::new(|| {
    let files: [&'static [u8]; 4] = [
        include_bytes!("../fonts/SourceSans3[wght].ttf"),
        include_bytes!("../fonts/SourceSans3-Italic[wght].ttf"),
        include_bytes!("../fonts/SourceSerif4[opsz,wght].ttf"),
        include_bytes!("../fonts/SourceSerif4-Italic[opsz,wght].ttf"),
    ];
    files.into_iter().flat_map(|data| Font::iter(Bytes::new(data))).collect()
});

static BOOK: LazyLock<LazyHash<FontBook>> =
    LazyLock::new(|| LazyHash::new(FontBook::from_fonts(FONTS.iter())));

pub(crate) fn has_glyph(template: Template, c: char) -> bool {
    let family = profile(template).pdf_fonts;
    FONTS
        .iter()
        .filter(|font| family.contains(&font.info().family.as_str()))
        .all(|font| font.info().coverage.contains(u32::from(c)))
}

struct Sandbox {
    library: LazyHash<Library>,
    main: Source,
    shared: Source,
}

impl World for Sandbox {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &BOOK
    }

    fn main(&self) -> FileId {
        self.main.id()
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        [&self.main, &self.shared].into_iter().find(|s| s.id() == id).cloned().ok_or(FileError::AccessDenied)
    }

    fn file(&self, _: FileId) -> FileResult<Bytes> {
        Err(FileError::AccessDenied)
    }

    fn font(&self, index: usize) -> Option<Font> {
        FONTS.get(index).cloned()
    }

    fn today(&self, _: Option<Duration>) -> Option<Datetime> {
        None
    }
}

fn source(path: &str, text: &str) -> Result<Source, Error> {
    let path = VirtualPath::new(path).map_err(|e| Error::Layout(format!("{e:?}")))?;
    Ok(Source::new(RootedPath::new(VirtualRoot::Project, path).intern(), text.into()))
}

/// The bytes that the templates read. Links that may not be written into a file are removed first.
fn data(doc: &PrintDoc) -> Result<Vec<u8>, Error> {
    let mut doc = doc.clone();
    for contact in &mut doc.contacts {
        contact.href = safe_href(contact).map(str::to_owned);
    }
    serde_json::to_vec(&doc).map_err(|e| Error::Layout(e.to_string()))
}

fn layout(doc: &PrintDoc, data: Vec<u8>) -> Result<PagedDocument, Error> {
    let template = match doc.template {
        Template::Classic => CLASSIC,
        Template::Technical => TECHNICAL,
        Template::Executive => EXECUTIVE,
    };
    let (x, y) = profile(doc.template).margins_mm;
    let mut inputs = Dict::new();
    inputs.insert("data".into(), Value::Bytes(Bytes::new(data)));
    inputs.insert("title".into(), Value::Str(crate::title(doc).into()));
    inputs.insert("margin-x".into(), Value::Int(x.into()));
    inputs.insert("margin-y".into(), Value::Int(y.into()));
    let world = Sandbox {
        library: LazyHash::new(Library::builder().with_inputs(inputs).build()),
        main: source("main.typ", template)?,
        shared: source("lib.typ", LIB)?,
    };
    let result = typst::compile::<PagedDocument>(&world).output.map_err(|e| Error::Layout(messages(&e)));
    // A long-running process would otherwise keep every resume it has ever laid out.
    typst::comemo::evict(10);
    let document = result?;
    let margin = Abs::mm(x.into());
    for page in document.pages() {
        let right = page.frame.width() - margin + Abs::pt(1.0);
        if let Some(word) = beyond(&page.frame, Abs::zero(), right) {
            return Err(Error::TooWide(word));
        }
    }
    Ok(document)
}

/// The first run of text that ends to the right of `right`: a word too long to be broken.
fn beyond(frame: &Frame, left: Abs, right: Abs) -> Option<String> {
    frame.items().find_map(|(position, item)| match item {
        FrameItem::Group(group) => beyond(&group.frame, left + position.x, right),
        FrameItem::Text(text) if left + position.x + text.width() > right => Some(text.text.to_string()),
        _ => None,
    })
}

fn messages(diagnostics: &[SourceDiagnostic]) -> String {
    diagnostics.iter().map(|d| d.message.as_str()).collect::<Vec<_>>().join("; ")
}

pub(crate) fn pdf(doc: &PrintDoc) -> Result<Pdf, Error> {
    let time = crate::created(doc)?;
    let timestamp = Datetime::from_ymd_hms(
        time.year().into(),
        time.month().unsigned_abs(),
        time.day().unsigned_abs(),
        time.hour().unsigned_abs(),
        time.minute().unsigned_abs(),
        time.second().unsigned_abs(),
    )
    .ok_or_else(|| Error::Created(doc.created.clone()))?;
    let data = data(doc)?;
    let identifier: String = Sha256::digest(&data).iter().map(|b| format!("{b:02x}")).collect();
    let document = layout(doc, data)?;
    let standards = PdfStandards::new(&[PdfStandard::A_2a, PdfStandard::Ua_1])
        .map_err(|e| Error::Pdf(format!("{e:?}")))?;
    let options = PdfOptions {
        ident: Smart::Custom(identifier),
        creator: Smart::Custom(Some("Curricle".into())),
        timestamp: Some(Timestamp::new_utc(timestamp)),
        standards,
        tagged: true,
        ..PdfOptions::default()
    };
    let bytes = typst_pdf::pdf(&document, &options).map_err(|e| Error::Pdf(messages(&e)))?;
    Ok(Pdf { bytes, pages: document.pages().len() })
}

#[cfg(feature = "preview")]
pub(crate) fn png(doc: &PrintDoc, scale: f32) -> Result<Vec<Vec<u8>>, Error> {
    let document = layout(doc, data(doc)?)?;
    let options = typst_render::RenderOptions { pixel_per_pt: f64::from(scale).into(), render_bleed: false };
    document
        .pages()
        .iter()
        .map(|page| {
            typst_render::render(page, &options).encode_png().map_err(|e| Error::Preview(e.to_string()))
        })
        .collect()
}
