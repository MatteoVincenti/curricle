//! The DOCX, unpacked and parsed.

// Helpers outside `#[test]` functions fail a test the same way.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::BTreeMap;
use std::io::{Cursor, Read};

use common::*;
use curricle_core::print::{Block, Paper, Template};
use quick_xml::Reader;
use quick_xml::events::Event;

fn parts(bytes: Vec<u8>) -> BTreeMap<String, String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let names: Vec<String> = zip.file_names().map(|n| n.unwrap().into_owned()).collect();
    names
        .into_iter()
        .map(|name| {
            let mut text = String::new();
            zip.by_name(&name).unwrap().read_to_string(&mut text).unwrap();
            (name, text)
        })
        .collect()
}

/// Parse a part, and give the text of its `w:p` paragraphs with the style of each.
fn paragraphs(xml: &str) -> Vec<(String, String)> {
    let mut reader = Reader::from_str(xml);
    let mut out: Vec<(String, String)> = Vec::new();
    let mut in_text = false;
    loop {
        match reader.read_event().unwrap() {
            Event::Start(e) if e.name().as_ref() == "w:p" => out.push(Default::default()),
            Event::Start(e) if e.name().as_ref() == "w:t" => in_text = true,
            Event::End(e) if e.name().as_ref() == "w:t" => in_text = false,
            Event::Empty(e) if e.name().as_ref() == "w:pStyle" => {
                let value = e.try_get_attribute("w:val").unwrap().unwrap();
                out.last_mut().unwrap().0 = value.value.as_ref().to_owned();
            }
            Event::Empty(e) if e.name().as_ref() == "w:tab" && e.attributes().count() == 0 => {
                out.last_mut().unwrap().1.push('\t');
            }
            Event::Text(t) if in_text => out.last_mut().unwrap().1.push_str(t.as_ref()),
            Event::GeneralRef(r) if in_text => {
                let resolved = r.resolve_char_ref().unwrap().map(String::from).unwrap_or_else(|| {
                    quick_xml::escape::resolve_predefined_entity(r.as_ref()).unwrap().to_owned()
                });
                out.last_mut().unwrap().1.push_str(&resolved);
            }
            Event::Eof => return out,
            _ => {}
        }
    }
}

#[test]
fn holds_every_string_with_real_styles_in_every_variant() {
    for template in Template::ALL {
        for paper in PAPERS {
            for doc in [english(template, paper), italian(template, paper)] {
                let parts = parts(curricle_render::docx(&doc).unwrap());
                for (name, xml) in &parts {
                    let mut reader = Reader::from_str(xml);
                    while reader.read_event().unwrap_or_else(|e| panic!("{name}: {e}")) != Event::Eof {}
                }
                let paragraphs = paragraphs(&parts["word/document.xml"]);
                let text = squeeze(&paragraphs.iter().map(|p| p.1.as_str()).collect::<String>());
                for wanted in doc.strings() {
                    assert!(text.contains(&squeeze(wanted)), "{template:?}: {wanted}");
                }
                for style in ["Title", "Heading1", "Heading2", "ListBullet", "Normal"] {
                    assert!(paragraphs.iter().any(|p| p.0 == style), "{style}");
                    assert!(parts["word/styles.xml"].contains(&format!(r#"w:styleId="{style}""#)));
                }
                assert!(parts["word/numbering.xml"].contains(r#"w:numFmt w:val="bullet""#));
                let size = if paper == Paper::A4 { r#"w:w="11906""# } else { r#"w:w="12240""# };
                assert!(parts["word/document.xml"].contains(size));
                let font = curricle_render::profile(template).docx_font;
                assert!(parts["word/styles.xml"].contains(&format!(r#"w:ascii="{font}""#)));
                let core = &parts["docProps/core.xml"];
                assert!(core.contains(&format!("<dc:language>{}</dc:language>", doc.lang.code())));
                assert!(core.contains("2026-12-22T10:00:00Z"));
                for contact in doc.contacts.iter().filter_map(|c| c.href.as_deref()) {
                    assert!(
                        parts["word/_rels/document.xml.rels"].contains(&format!(r#"Target="{contact}""#))
                    );
                }
            }
        }
    }
}

#[test]
fn hostile_characters_stay_text() {
    let mut doc = english(Template::Classic, Paper::A4);
    doc.name = "A <b> & \"c\" 'd' 👩‍💻".into();
    doc.contacts[0].href = Some("https://example.com/?a=1&b=\"<".into());
    doc.sections[0].blocks = vec![Block::Text { text: "</w:t>\u{0}\u{7}\u{1B} end\nnext".into() }];
    let parts = parts(curricle_render::docx(&doc).unwrap());
    let paragraphs = paragraphs(&parts["word/document.xml"]);
    assert_eq!(paragraphs[0], ("Title".to_owned(), doc.name.clone()));
    assert!(paragraphs.iter().any(|p| p.1 == "</w:t> endnext"));
    for xml in parts.values() {
        let mut reader = Reader::from_str(xml);
        while reader.read_event().unwrap() != Event::Eof {}
        assert!(!xml.contains(['\u{0}', '\u{7}', '\u{1B}']));
    }
    assert!(parts["word/_rels/document.xml.rels"].contains("a=1&amp;b=&quot;&lt;"));
}
