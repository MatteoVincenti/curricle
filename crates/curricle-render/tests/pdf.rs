//! The PDF, read back by two independent readers.

// Helpers outside `#[test]` functions fail a test the same way.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::*;
use curricle_core::print::{Block, Paper, PrintDoc, SectionKind, Template};
use curricle_text::Lang;
use hayro_syntax::Pdf;
use hayro_syntax::object::{Array, Dict, Name, Object, String as PdfString};

fn every_variant() -> Vec<PrintDoc> {
    let mut out = Vec::new();
    for template in Template::ALL {
        for paper in PAPERS {
            out.push(english(template, paper));
            out.push(italian(template, paper));
        }
    }
    out
}

/// The strings of a document as they appear on the page: classic and executive set the dates beside the
/// title, ahead of the organisation.
fn page_order(doc: &PrintDoc) -> Vec<String> {
    let ordered = curricle_render::reading_order(doc);
    let mut doc = ordered.into_owned();
    if doc.template != Template::Technical {
        for block in doc.sections.iter_mut().flat_map(|s| &mut s.blocks) {
            if let Block::Entry { org, location, dates, .. } = block
                && dates.is_some()
            {
                let place =
                    [org.take(), location.take()].into_iter().flatten().collect::<Vec<_>>().join(", ");
                *org = dates.take();
                *location = Some(place).filter(|p| !p.is_empty());
            }
        }
    }
    doc.strings().into_iter().map(squeeze).collect()
}

/// Every string is there, in order, and nothing else is but separators, commas, colons and bullets.
/// So there are no page headers, page numbers or other additions.
#[test]
fn text_reads_back_complete_in_order_and_alone() {
    for doc in every_variant() {
        let what = format!("{:?} {:?} {:?}", doc.template, doc.paper, doc.lang);
        let pdf = curricle_render::pdf(&doc).unwrap();
        let sheets = sheets(pdf.bytes.clone());
        assert_eq!(sheets.len(), pdf.pages, "{what}");
        let text = squeeze(&hayro_text(&sheets));
        let mut rest = text.as_str();
        let mut extra = String::new();
        for wanted in page_order(&doc) {
            let at = rest.find(&wanted).unwrap_or_else(|| panic!("{what}: `{wanted}` not next in {rest}"));
            extra += &rest[..at];
            rest = &rest[at + wanted.len()..];
        }
        extra += rest;
        assert!(extra.chars().all(|c| "·|,:•".contains(c)), "{what}: unexpected text {extra}");

        let other = squeeze(&pdf_extract::extract_text_from_mem(&pdf.bytes).unwrap());
        for wanted in doc.strings() {
            assert!(other.contains(&squeeze(wanted)), "{what}: pdf-extract misses {wanted}");
        }
        assert!(!text.contains(['\u{AD}', '\u{FFFD}']), "{what}");
    }
}

#[test]
fn no_glyph_leaves_the_margins() {
    for doc in every_variant() {
        let (x, y) = curricle_render::profile(doc.template).margins_mm;
        let points = |mm: u8| f64::from(mm) * 72.0 / 25.4;
        // Side bearings let a letter such as `j` reach a fraction of a point past the side. Text is placed
        // from the height of a capital to the baseline, so accents rise above the first line and
        // descenders hang below the last one.
        let (side, top, bottom) = (points(x) - 1.0, points(y) - 8.0, points(y) - 3.0);
        let pdf = curricle_render::pdf(&doc).unwrap();
        for sheet in sheets(pdf.bytes) {
            let (width, height) = match doc.paper {
                Paper::A4 => (595.28, 841.89),
                Paper::Letter => (612.0, 792.0),
            };
            assert!((sheet.width - width).abs() < 0.1 && (sheet.height - height).abs() < 0.1);
            let ink = sheet.ink.unwrap();
            assert!(
                ink.x0 >= side && ink.x1 <= width - side && ink.y0 >= bottom && ink.y1 <= height - top,
                "{:?} {:?} {:?}: {ink:?}",
                doc.template,
                doc.paper,
                doc.lang
            );
        }
    }
}

/// A word with no place to break would leave the page, where nobody sees it: that is an error.
#[test]
fn refuses_a_word_wider_than_the_page() {
    let word = "x".repeat(200);
    for template in Template::ALL {
        let mut as_bullet = english(template, Paper::A4);
        as_bullet.sections[0].blocks = vec![entry("Role", "", "", "2024", &[&word])];
        let mut as_name = english(template, Paper::A4);
        as_name.name = word.clone();
        for doc in [as_bullet, as_name] {
            let code = curricle_render::pdf(&doc).err().map(|e| e.code());
            assert_eq!(code, Some("render.too-wide"), "{template:?}");
        }
    }
}

#[test]
fn long_documents_have_several_pages() {
    for template in Template::ALL {
        assert!(curricle_render::pdf(&italian(template, Paper::A4)).unwrap().pages >= 3);
    }
}

/// Shift the page breaks line by line: a heading or an entry header is never the last thing on a page, and a
/// bullet that breaks leaves and takes at least two lines.
#[test]
fn page_breaks_keep_headers_with_their_text_and_leave_no_single_lines() {
    let long = "a sentence long enough to fill several lines of the page, repeated to make a tall bullet; "
        .repeat(4);
    let mut split_bullets = 0;
    for template in Template::ALL {
        for shift in 0..32 {
            let filler: Vec<String> = (0..shift).map(|i| format!("Filler {i}")).collect();
            let filler: Vec<&str> = filler.iter().map(String::as_str).collect();
            let mut jobs = vec![entry("Filler role", "Filler Org", "", "2024", &filler)];
            for i in 0..12 {
                let bullet = format!("Point {i}: {long}");
                jobs.push(entry(&format!("Role {i}"), &format!("Org {i}"), "", "2020", &[&bullet, "Short"]));
            }
            let mut doc = english(template, Paper::A4);
            doc.sections.retain(|s| s.kind == SectionKind::Experience);
            let mut second = doc.sections[0].clone();
            second.title = "Volunteering".into();
            second.blocks = jobs.split_off(7);
            doc.sections[0].blocks = jobs;
            doc.sections.push(second);

            let pages = sheets(curricle_render::pdf(&doc).unwrap().bytes);
            let margin = f64::from(curricle_render::profile(template).margins_mm.0) * 72.0 / 25.4;
            let continuation = |line: &Line| line.x > margin + 3.0 && !line.text.starts_with('•');
            for (number, pair) in pages.windows(2).enumerate() {
                let what = format!("{template:?} shift {shift} page {}", number + 1);
                let last = &pair[0].lines[pair[0].lines.len() - 1].text;
                let header = ["Role", "Org", "Filler role", "Filler Org", "Work Experience", "Volunteering"];
                assert!(!header.iter().any(|h| last.starts_with(h)), "{what} ends with {last}");
                let first = &pair[1].lines[0];
                if continuation(first) {
                    split_bullets += 1;
                    assert!(continuation(&pair[1].lines[1]), "{what}: one line carried over: {}", first.text);
                    assert!(continuation(&pair[0].lines[pair[0].lines.len() - 1]), "{what}: one line left");
                }
            }
        }
    }
    assert!(split_bullets > 0, "the test never split a bullet");
}

#[test]
fn text_is_printed_literally() {
    let hostile = [
        "#import \"@preview/x:1.0.0\": *",
        "$x$ and *a* and _b_ and `c`",
        "#read(\"/etc/passwd\") <label> @ref",
        "= not a heading",
        "- not a list // not a comment",
        "\\u{41} ~ -- --- ... 'quotes' \"quotes\" [x] {y}",
        "tab\there, line\nbreak, return\r\nend",
    ];
    for template in Template::ALL {
        let mut doc = english(template, Paper::A4);
        doc.name = "*Alex* #panic() Example".into();
        doc.headline = Some(hostile[0].into());
        doc.sections = vec![doc.sections[1].clone()];
        doc.sections[0].title = "#set text(red)".into();
        doc.sections[0].blocks = vec![
            entry(hostile[1], hostile[2], hostile[3], hostile[4], &hostile),
            Block::Text { text: hostile[5].into() },
            Block::Keywords { label: hostile[1].into(), items: vec![hostile[4].into()] },
        ];
        let pdf = curricle_render::pdf(&doc).unwrap();
        let text = squeeze(&hayro_text(&sheets(pdf.bytes)));
        for wanted in doc.strings() {
            assert!(text.contains(&squeeze(wanted)), "{template:?}: `{wanted}` not literal in {text}");
        }
    }
}

#[test]
fn an_empty_resume_and_empty_parts_still_render() {
    for template in Template::ALL {
        let mut doc = english(template, Paper::A4);
        doc.sections = vec![];
        doc.contacts = vec![];
        doc.headline = None;
        let pdf = curricle_render::pdf(&doc).unwrap();
        assert_eq!(pdf.pages, 1);
        assert_eq!(squeeze(&hayro_text(&sheets(pdf.bytes))), "MorganSample");

        let mut doc = english(template, Paper::A4);
        doc.sections.truncate(1);
        doc.sections[0].blocks = vec![entry("", "", "", "", &[]), entry("Untitled", "", "", "", &[])];
        curricle_render::pdf(&doc).unwrap();
    }
}

fn dictionaries(pdf: &Pdf) -> Vec<Dict<'_>> {
    pdf.objects()
        .into_iter()
        .filter_map(|o| match o {
            Object::Dict(d) => Some(d),
            _ => None,
        })
        .collect()
}

#[test]
fn links_are_real_and_tags_are_real() {
    let doc = italian(Template::Classic, Paper::A4);
    let bytes = curricle_render::pdf(&doc).unwrap().bytes;
    let pdf = Pdf::new(bytes).unwrap();
    let mut targets = Vec::new();
    for page in pdf.pages().iter() {
        let Some(annotations) = page.raw().get::<Array<'_>>("Annots") else { continue };
        for annotation in annotations.iter::<Dict<'_>>() {
            let action = annotation.get::<Dict<'_>>("A").unwrap();
            targets.push(
                String::from_utf8(action.get::<PdfString<'_>>("URI").unwrap().as_bytes().into()).unwrap(),
            );
        }
    }
    targets.sort();
    targets.dedup();
    let mut wanted: Vec<String> = doc.contacts.iter().filter_map(|c| c.href.clone()).collect();
    wanted.sort();
    assert_eq!(targets, wanted);

    let roles: Vec<String> = dictionaries(&pdf)
        .iter()
        .filter_map(|d| d.get::<Name<'_>>("S").map(|n| n.as_str().to_owned()))
        .collect();
    for role in ["H1", "H2", "H3", "L", "LI", "LBody", "P", "Link"] {
        assert!(roles.iter().any(|r| r == role), "no {role} in {roles:?}");
    }
    assert!(!roles.iter().any(|r| r == "Table"));
}

#[test]
fn metadata_is_localised_and_declares_the_standards() {
    for (doc, title, language) in [
        (english(Template::Classic, Paper::A4), "Morgan Sample - Resume", "en"),
        (italian(Template::Executive, Paper::A4), "Castelnuovo - Curriculum vitae", "it"),
    ] {
        assert_eq!(doc.lang == Lang::It, language == "it");
        let bytes = curricle_render::pdf(&doc).unwrap().bytes;
        // PDF/A keeps the XMP packet uncompressed.
        let raw = String::from_utf8_lossy(&bytes);
        for wanted in [
            title,
            "Curricle",
            "2026-12-22T10:00:00",
            "<pdfaid:part>2",
            "<pdfaid:conformance>A",
            "<pdfuaid:part>1",
        ] {
            assert!(raw.contains(wanted), "{wanted}");
        }
        assert!(raw.contains(&format!("/Lang({language})")));
        assert!(!raw.contains("Typst"));
    }
}

#[test]
fn stays_far_below_parser_size_limits() {
    for doc in every_variant() {
        assert!(curricle_render::pdf(&doc).unwrap().bytes.len() < 500_000);
    }
}

#[cfg(feature = "preview")]
#[test]
fn draws_one_png_per_page() {
    let doc = italian(Template::Technical, Paper::A4);
    let pages = curricle_render::png(&doc, 0.5).unwrap();
    assert_eq!(pages.len(), curricle_render::pdf(&doc).unwrap().pages);
    assert!(pages.iter().all(|p| p.starts_with(b"\x89PNG")));
}
