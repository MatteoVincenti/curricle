//! Draw a [`PrintDoc`] as PDF or DOCX. The same document always gives the same bytes.

mod docx;
mod typeset;

use std::borrow::Cow;

use curricle_core::print::{Contact, PrintDoc, SectionKind, Template};
use serde::Serialize;

/// A typeset resume.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pdf {
    pub bytes: Vec<u8>,
    pub pages: usize,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the template's font has no glyph for: {}", describe(.0))]
    Unsupported(Vec<char>),
    #[error("a word does not fit the width of the page: {0}")]
    TooWide(String),
    #[error("`created` is not an RFC 3339 time: {0}")]
    Created(String),
    #[error("layout failed: {0}")]
    Layout(String),
    #[error("PDF export failed: {0}")]
    Pdf(String),
    #[error("DOCX export failed: {0}")]
    Docx(String),
    #[error("PNG export failed: {0}")]
    Preview(String),
}

impl Error {
    /// Stable identifier for callers that react to the kind of failure.
    pub fn code(&self) -> &'static str {
        match self {
            Error::Unsupported(_) => "render.unsupported-characters",
            Error::TooWide(_) => "render.too-wide",
            Error::Created(_) => "render.bad-created",
            Error::Layout(_) => "render.layout",
            Error::Pdf(_) => "render.pdf",
            Error::Docx(_) => "render.docx",
            Error::Preview(_) => "render.preview",
        }
    }
}

/// Code points, because many of these characters cannot be seen.
fn describe(chars: &[char]) -> String {
    chars.iter().map(|c| format!("U+{:04X}", u32::from(*c))).collect::<Vec<_>>().join(", ")
}

/// What a person should know before choosing a template.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct TemplateInfo {
    pub name: &'static str,
    pub purpose: &'static str,
    /// Fonts embedded in the PDF.
    pub pdf_fonts: &'static [&'static str],
    /// Font that the DOCX names; the reader's computer supplies it.
    pub docx_font: &'static str,
    /// Left and right, then top and bottom, in millimetres.
    pub margins_mm: (u8, u8),
    pub recommended_pages: (u8, u8),
    pub ats_notes: &'static [&'static str],
}

pub fn profile(template: Template) -> TemplateInfo {
    let name = template.name();
    match template {
        Template::Classic => TemplateInfo {
            name,
            purpose: "General use: chronological, restrained, easy to scan.",
            pdf_fonts: &["Source Sans 3"],
            docx_font: "Arial",
            margins_mm: (18, 17),
            recommended_pages: (1, 2),
            ats_notes: &[
                "One column.",
                "No page headers, page footers or page numbers; contacts are body text.",
                "No icons, images, tables or small caps.",
                "Dates are on the line of the title, separated by a wide gap.",
            ],
        },
        Template::Technical => TemplateInfo {
            name,
            purpose: "Technical roles: skills first, dense text, one line per position.",
            pdf_fonts: &["Source Sans 3"],
            docx_font: "Arial",
            margins_mm: (16, 15),
            recommended_pages: (1, 2),
            ats_notes: &[
                "One column. Skill labels are aligned with indentation, not with a table.",
                "Skills sections are moved up, after an opening summary.",
                "Title and organisation share a line, which some parsers may not split correctly.",
                "No page headers, page footers, page numbers or icons.",
            ],
        },
        Template::Executive => TemplateInfo {
            name,
            purpose: "Senior roles: serif, wide margins, room for paragraphs.",
            pdf_fonts: &["Source Serif 4"],
            docx_font: "Georgia",
            margins_mm: (24, 22),
            recommended_pages: (2, 3),
            ats_notes: &[
                "One column; the name and contacts are centred.",
                "Section headings are slightly letterspaced (0.05 em) and keep normal case; \
                 some parsers dislike any letterspacing.",
                "No page headers, page footers, page numbers, icons or small caps.",
            ],
        },
    }
}

/// The document in the order in which its template prints it.
///
/// Only the technical template differs from the input: its skills sections come first, after an opening
/// summary. A check of the reading order of a rendered file has to start from this.
pub fn reading_order(doc: &PrintDoc) -> Cow<'_, PrintDoc> {
    if doc.template != Template::Technical {
        return Cow::Borrowed(doc);
    }
    let mut ordered = doc.clone();
    let (skills, mut rest): (Vec<_>, Vec<_>) =
        ordered.sections.into_iter().partition(|s| s.kind == SectionKind::Skills);
    let at = rest.iter().take_while(|s| s.kind == SectionKind::Summary).count();
    rest.splice(at..at, skills);
    ordered.sections = rest;
    Cow::Owned(ordered)
}

/// Characters that the PDF of this document cannot show, each once, in order of appearance.
///
/// Private-use characters are listed even when a font maps them: no reader can know what they mean.
pub fn unsupported(doc: &PrintDoc) -> Vec<char> {
    let ordered = reading_order(doc);
    let mut out = Vec::new();
    for c in ordered.strings().into_iter().flat_map(str::chars) {
        let layout = matches!(c, '\n' | '\r' | '\t');
        if !layout
            && (private_use(c) || c.is_control() || !typeset::has_glyph(doc.template, c))
            && !out.contains(&c)
        {
            out.push(c);
        }
    }
    out
}

fn private_use(c: char) -> bool {
    matches!(u32::from(c), 0xE000..=0xF8FF | 0xF_0000..=0xF_FFFD | 0x10_0000..=0x10_FFFD)
}

/// Typeset as a tagged PDF that declares PDF/A-2a and PDF/UA-1.
pub fn pdf(doc: &PrintDoc) -> Result<Pdf, Error> {
    typeset::pdf(&*printable(doc)?)
}

/// One PNG per page, `scale` pixels per point (kept between 0.1 and 8).
#[cfg(feature = "preview")]
pub fn png(doc: &PrintDoc, scale: f32) -> Result<Vec<Vec<u8>>, Error> {
    typeset::png(&*printable(doc)?, scale.clamp(0.1, 8.0))
}

/// A Word document with real styles and lists. Fonts are named, not embedded.
pub fn docx(doc: &PrintDoc) -> Result<Vec<u8>, Error> {
    docx::write(&reading_order(doc))
}

/// Refuse to typeset text that would come out as empty boxes.
fn printable(doc: &PrintDoc) -> Result<Cow<'_, PrintDoc>, Error> {
    let missing = unsupported(doc);
    if missing.is_empty() { Ok(reading_order(doc)) } else { Err(Error::Unsupported(missing)) }
}

/// The stored time of the resume, in UTC.
fn created(doc: &PrintDoc) -> Result<jiff::civil::DateTime, Error> {
    let time: jiff::Timestamp = doc.created.parse().map_err(|_| Error::Created(doc.created.clone()))?;
    Ok(jiff::tz::Offset::UTC.to_datetime(time))
}

/// `Name - Resume`, as the title of the file.
fn title(doc: &PrintDoc) -> String {
    let kind = match doc.lang {
        curricle_text::Lang::En => "Resume",
        curricle_text::Lang::It => "Curriculum vitae",
    };
    format!("{} - {kind}", doc.name)
}

/// The link of a contact, if it is one of the schemes that may be written into a file.
fn safe_href(contact: &Contact) -> Option<&str> {
    contact.href.as_deref().filter(|href| {
        ["https:", "mailto:", "tel:"]
            .iter()
            .any(|scheme| href.len() > scheme.len() && href.starts_with(scheme))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use curricle_core::print::{ContactKind, Paper, Section};
    use curricle_text::Lang;

    fn doc(template: Template) -> PrintDoc {
        let section =
            |kind: SectionKind| Section { kind, title: kind.title(Lang::En).into(), blocks: vec![] };
        PrintDoc {
            lang: Lang::En,
            paper: Paper::A4,
            template,
            name: "Alex Example".into(),
            headline: None,
            contacts: vec![],
            sections: [SectionKind::Summary, SectionKind::Experience, SectionKind::Skills]
                .map(section)
                .into(),
            footer: None,
            created: "2026-12-22T10:00:00Z".into(),
        }
    }

    #[test]
    fn only_the_technical_template_moves_skills_up() {
        let kinds = |t| reading_order(&doc(t)).sections.iter().map(|s| s.kind).collect::<Vec<_>>();
        use SectionKind::{Experience, Skills, Summary};
        assert_eq!(kinds(Template::Classic), [Summary, Experience, Skills]);
        assert_eq!(kinds(Template::Technical), [Summary, Skills, Experience]);
    }

    #[test]
    fn lists_what_the_font_lacks_and_private_use_characters() {
        for template in Template::ALL {
            let mut d = doc(template);
            d.name = "Ada 👩 \u{E000} 漢 👩 àèéìòù € «» – C# .NET\n".into();
            assert_eq!(unsupported(&d), ['👩', '\u{E000}', '漢']);
            let error = pdf(&d).map(|_| ()).err();
            assert_eq!(error.as_ref().map(Error::code), Some("render.unsupported-characters"));
            assert!(error.is_some_and(|e| e.to_string().contains("U+E000")));
        }
    }

    #[test]
    fn refuses_a_bad_time() {
        let mut d = doc(Template::Classic);
        d.created = "yesterday".into();
        assert_eq!(pdf(&d).err().map(|e| e.code()), Some("render.bad-created"));
        assert_eq!(docx(&d).err().map(|e| e.code()), Some("render.bad-created"));
    }

    #[test]
    fn drops_links_with_other_schemes() {
        let contact =
            |href: &str| Contact { kind: ContactKind::Link, text: "x".into(), href: Some(href.into()) };
        assert_eq!(safe_href(&contact("https://example.com")), Some("https://example.com"));
        for bad in ["javascript:alert(1)", "file:///etc/passwd", "http://example.com", "mailto:", ""] {
            assert_eq!(safe_href(&contact(bad)), None);
        }
    }

    /// Text colours of the templates must stay readable on paper, also in monochrome.
    #[test]
    fn colours_contrast_at_least_seven_to_one() {
        let sources = [typeset::LIB, typeset::CLASSIC, typeset::TECHNICAL, typeset::EXECUTIVE];
        let colours: Vec<&str> =
            sources.iter().flat_map(|s| s.split("rgb(\"#").skip(1)).filter_map(|s| s.get(..6)).collect();
        assert!(colours.len() >= 4);
        for hex in colours {
            let channel = |i: usize| {
                let v = f64::from(u8::from_str_radix(&hex[i..i + 2], 16).unwrap()) / 255.0;
                if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
            };
            let luminance = 0.2126 * channel(0) + 0.7152 * channel(2) + 0.0722 * channel(4);
            assert!(1.05 / (luminance + 0.05) >= 7.0, "#{hex}");
        }
    }
}
