//! DOCX reading: a few parts of the zip, inflated in memory with a budget, then walked as trees.

mod body;
mod package;
mod xml;

use curricle_core::document::{Extracted, Format, NoteKind};

use crate::{Error, Limits, extracted, note, tidy};

pub(crate) fn read(bytes: &[u8], limits: &Limits) -> Result<Extracted, Error> {
    let mut package = package::Package::open(bytes, limits)?;
    let Some(document) = package.xml("word/document.xml")? else {
        return Err(Error::Corrupt("word/document.xml is missing".into()));
    };
    let relations = package::relations(package.xml("word/_rels/document.xml.rels")?.as_ref());
    let styles = body::Styles::new(package.xml("word/styles.xml")?.as_ref());
    let mut walker = body::Walker::new(&styles, &relations, limits.max_text);
    let mut text = walker.part(&document)?;

    if let Some(footnotes) = package.xml("word/footnotes.xml")? {
        text.push_str(&walker.part(&footnotes)?);
    }
    let mut extras: Vec<String> = Vec::new();
    for target in relations.values().filter(|r| r.is_page_furniture()).map(|r| r.part_name()) {
        let Some(part) = package.xml(&target)? else { continue };
        let found = tidy(&walker.part(&part)?);
        if !found.is_empty() && !extras.contains(&found) {
            extras.push(found);
        }
    }
    for extra in &extras {
        walker.notes.push(note(NoteKind::HeaderFooter, extra));
        text.push('\n');
        text.push_str(extra);
    }

    let mut out = extracted(Format::Docx, tidy(&text));
    out.links = walker.links;
    out.notes = walker.notes;
    for (part, pairs) in [
        ("docProps/core.xml", &[("title", "title"), ("creator", "author"), ("language", "lang")][..]),
        ("docProps/app.xml", &[("Application", "creator")][..]),
    ] {
        let Some(properties) = package.xml(part)? else { continue };
        for (element, key) in pairs {
            let value = properties.find(element).map(xml::Node::text).unwrap_or_default();
            if !value.trim().is_empty() {
                out.metadata.insert((*key).into(), value.trim().chars().take(500).collect());
            }
        }
    }
    Ok(out)
}
