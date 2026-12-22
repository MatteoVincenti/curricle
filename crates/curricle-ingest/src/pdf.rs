//! PDF reading with hayro, and pdf-extract as a second opinion.

mod device;
mod layout;

use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};

use curricle_core::document::{Extracted, Format, NoteKind, Page};
use hayro_interpret::util::TransformExt;
use hayro_interpret::{Context, InterpreterCache, InterpreterSettings, interpret_page};
use hayro_syntax::object::{Array, Dict, String as PdfString};
use hayro_syntax::{LoadPdfError, Pdf};
use kurbo::Rect;

use crate::{Error, Limits, extracted, note, push_unique};

/// Raised through the parsing library to stop it when a budget is spent.
struct Spent(&'static str);

fn stop(what: &'static str) -> ! {
    resume_unwind(Box::new(Spent(what)))
}

/// Run a parsing library; its panics become errors.
fn guarded<T>(work: impl FnOnce() -> Result<T, Error>) -> Result<T, Error> {
    catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|payload| {
        Err(match payload.downcast_ref::<Spent>() {
            Some(Spent(what)) => Error::LimitExceeded(what),
            None => Error::Corrupt("the PDF parser failed".into()),
        })
    })
}

fn open(bytes: &[u8], limits: &Limits) -> Result<Pdf, Error> {
    if bytes.len() > limits.max_bytes {
        return Err(Error::TooLarge(limits.max_bytes));
    }
    let pdf = Pdf::new(bytes.to_vec()).map_err(|error| match error {
        LoadPdfError::Decryption(_) => Error::Encrypted,
        LoadPdfError::Invalid => Error::Corrupt("not a readable PDF".into()),
    })?;
    if pdf.pages().len() > limits.max_pages {
        return Err(Error::LimitExceeded("pages"));
    }
    Ok(pdf)
}

/// Read the same PDF with an independent library, to compare the two readings.
pub fn second_reader(bytes: &[u8], limits: &Limits) -> Result<String, Error> {
    guarded(|| {
        open(bytes, limits)?;
        let text = pdf_extract::extract_text_from_mem(bytes).map_err(|e| Error::Corrupt(e.to_string()))?;
        if text.len() > limits.max_text {
            return Err(Error::LimitExceeded("text"));
        }
        Ok(text)
    })
}

pub(crate) fn read(bytes: &[u8], limits: &Limits) -> Result<Extracted, Error> {
    guarded(|| read_pages(&open(bytes, limits)?, limits))
}

fn read_pages(pdf: &Pdf, limits: &Limits) -> Result<Extracted, Error> {
    let mut out = extracted(Format::Pdf, String::new());
    let cache = InterpreterCache::new();
    let mut budget = device::Budget::new(limits);
    let mut content = 0usize;
    let mut unmapped = 0;
    for (index, page) in pdf.pages().iter().enumerate() {
        content = content.saturating_add(page.page_stream().map_or(0, <[u8]>::len));
        if content > limits.max_unpacked {
            return Err(Error::LimitExceeded("unpacked size"));
        }
        let (width, height) = page.render_dimensions();
        let mut context = Context::new(
            page.initial_transform(true).to_kurbo(),
            Rect::new(0.0, 0.0, f64::from(width), f64::from(height)),
            &cache,
            pdf.xref(),
            InterpreterSettings::default(),
        );
        let mut device = device::Collector::new(f64::from(width), f64::from(height), &mut budget);
        interpret_page(page, &mut context, &mut device);
        let found = device.finish();
        unmapped += found.unmapped;

        let laid = layout::lay_out(found.visible, width);
        if laid.columns {
            let detail = format!("page {}: read as two columns", index + 1);
            out.notes.push(note(NoteKind::ComplexLayout, &detail));
        }
        if laid.lines.is_empty() && found.images > 0 {
            let detail = format!("page {} has images and no text", index + 1);
            out.notes.push(note(NoteKind::ImageOnlyPage, &detail));
        }
        for line in layout::lay_out(found.hidden, width).lines {
            out.notes.push(note(NoteKind::HiddenText, &line.text));
        }
        append_text(&mut out.text, &laid.lines);
        if out.text.len() > limits.max_text {
            return Err(Error::LimitExceeded("text"));
        }
        out.pages.push(Page { width, height, lines: laid.lines, images: found.images });
        add_links(&mut out.links, page.raw());
    }
    if unmapped > 0 {
        let detail = format!("{unmapped} characters have no Unicode mapping");
        out.notes.push(note(NoteKind::UnmappedGlyphs, &detail));
    }
    add_metadata(&mut out, pdf);
    Ok(out)
}

/// Lines in reading order, with a blank line between pages and between distant lines.
fn append_text(text: &mut String, lines: &[curricle_core::document::Line]) {
    if !text.is_empty() && !lines.is_empty() {
        text.push('\n');
    }
    let mut previous: Option<(f32, f32)> = None;
    for line in lines {
        if let Some((y, size)) = previous
            && line.y - y > 1.8 * size.max(line.size)
        {
            text.push('\n');
        }
        text.push_str(&line.text);
        text.push('\n');
        previous = Some((line.y, line.size));
    }
}

fn add_links(links: &mut Vec<String>, page: &Dict<'_>) {
    let Some(annotations) = page.get::<Array<'_>>(b"Annots") else { return };
    for annotation in annotations.filter_iter::<Dict<'_>>() {
        if let Some(uri) = annotation.get::<Dict<'_>>(b"A").and_then(|a| a.get::<PdfString<'_>>(b"URI")) {
            push_unique(links, decode_string(uri.as_bytes()));
        }
    }
}

fn add_metadata(out: &mut Extracted, pdf: &Pdf) {
    let info = pdf.metadata();
    let catalog = pdf.xref().get::<Dict<'_>>(pdf.xref().root_id());
    let lang = catalog.as_ref().and_then(|c| c.get::<PdfString<'_>>(b"Lang"));
    let tagged = catalog.as_ref().is_some_and(|c| c.contains_key(b"StructTreeRoot"));
    let entries = [
        ("title", info.title.as_deref()),
        ("author", info.author.as_deref()),
        ("creator", info.creator.as_deref()),
        ("producer", info.producer.as_deref()),
        ("lang", lang.as_ref().map(PdfString::as_bytes)),
    ];
    for (key, value) in entries {
        let value = value.map(decode_string).unwrap_or_default();
        if !value.is_empty() {
            out.metadata.insert(key.into(), value.chars().take(500).collect());
        }
    }
    out.metadata.insert("tagged".into(), tagged.to_string());
}

/// A PDF text string: UTF-16 or UTF-8 with a BOM, otherwise close enough to Latin-1.
fn decode_string(bytes: &[u8]) -> String {
    match encoding_rs::Encoding::for_bom(bytes) {
        Some((encoding, bom)) => encoding.decode_without_bom_handling(&bytes[bom..]).0.into_owned(),
        None => bytes.iter().map(|&b| char::from(b)).collect(),
    }
}
