//! A small Word writer: named styles, one bullet list, hyperlinks, core properties.
//!
//! Parts are stored in name order with the zip epoch as their time, so the bytes depend only on the document.

use std::io::{Cursor, Write};

use curricle_core::print::{Block, Paper, PrintDoc, Template};
use quick_xml::escape::escape;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, System, ZipWriter};

use crate::{Error, profile, safe_href};

const DECLARATION: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PACKAGE_RELS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const TYPES: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml";

/// What differs between the templates in Word. Sizes are half points, lengths are twips.
struct Look {
    font: &'static str,
    accent: &'static str,
    body: u32,
    name: u32,
    heading: u32,
    centred: bool,
    ruled: bool,
    /// Extra space between the letters of section headings, in twentieths of a point.
    tracking: u32,
    margin_x: u32,
    margin_y: u32,
}

impl Look {
    fn of(template: Template) -> Self {
        let info = profile(template);
        let twips = |mm: u8| (u32::from(mm) * 14_400 + 127) / 254;
        let base = Look {
            font: info.docx_font,
            accent: "17365D",
            body: 21,
            name: 44,
            heading: 25,
            centred: false,
            ruled: false,
            tracking: 0,
            margin_x: twips(info.margins_mm.0),
            margin_y: twips(info.margins_mm.1),
        };
        match template {
            Template::Classic => base,
            Template::Technical => {
                Look { accent: "0B4A57", body: 19, name: 40, heading: 22, ruled: true, ..base }
            }
            Template::Executive => Look {
                accent: "4A1C2B",
                body: 20,
                name: 48,
                heading: 24,
                centred: true,
                ruled: true,
                tracking: 10,
                ..base
            },
        }
    }
}

/// Text that XML 1.0 can hold, escaped. Other control characters are dropped.
fn xml(text: &str) -> String {
    let legal: String = text
        .chars()
        .filter(|&c| matches!(c, '\t' | '\n') || !(c.is_control() || matches!(c, '\u{FFFE}' | '\u{FFFF}')))
        .collect();
    escape(legal.as_str()).into_owned()
}

/// One run of text; line breaks and tabs become their Word elements.
fn run(text: &str, properties: &str) -> String {
    let mut content = String::new();
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            content += "<w:br/>";
        }
        for (j, piece) in line.split('\t').enumerate() {
            if j > 0 {
                content += "<w:tab/>";
            }
            content += &format!(r#"<w:t xml:space="preserve">{}</w:t>"#, xml(piece));
        }
    }
    format!("<w:r><w:rPr>{properties}</w:rPr>{content}</w:r>")
}

fn paragraph(style: &str, properties: &str, runs: &str) -> String {
    format!(r#"<w:p><w:pPr><w:pStyle w:val="{style}"/>{properties}</w:pPr>{runs}</w:p>"#)
}

struct Body<'a> {
    doc: &'a PrintDoc,
    look: Look,
    xml: String,
    links: Vec<&'a str>,
}

impl<'a> Body<'a> {
    fn text_width(&self) -> u32 {
        page_size(self.doc.paper).0 - 2 * self.look.margin_x
    }

    fn header(&mut self) {
        let align = if self.look.centred { r#"<w:jc w:val="center"/>"# } else { "" };
        self.xml += &paragraph("Title", align, &run(&self.doc.name, ""));
        if let Some(headline) = &self.doc.headline {
            self.xml += &paragraph("Normal", align, &run(headline, r#"<w:sz w:val="24"/>"#));
        }
        if self.doc.contacts.is_empty() {
            return;
        }
        let separator = if self.doc.template == Template::Technical { " | " } else { " · " };
        let mut runs = String::new();
        for (i, contact) in self.doc.contacts.iter().enumerate() {
            if i > 0 {
                runs += &run(separator, "");
            }
            match safe_href(contact) {
                Some(href) => {
                    self.links.push(href);
                    // rId1 and rId2 are the styles and the numbering.
                    runs += &format!(
                        r#"<w:hyperlink r:id="rId{}">{}</w:hyperlink>"#,
                        self.links.len() + 2,
                        run(&contact.text, r#"<w:rStyle w:val="Hyperlink"/>"#)
                    );
                }
                None => runs += &run(&contact.text, ""),
            }
        }
        self.xml += &paragraph("Normal", align, &runs);
    }

    /// A position: its heading with the dates at a right tab, its place, its bullets.
    fn entry(
        &mut self,
        title: &str,
        org: Option<&str>,
        location: Option<&str>,
        dates: Option<&str>,
        bullets: &[String],
    ) {
        let one_line = self.doc.template == Template::Technical;
        let muted = r#"<w:b w:val="0"/><w:color w:val="3D3D3D"/>"#;
        let mut head = run(title, "");
        if one_line {
            if let Some(org) = org {
                let comma = if title.is_empty() { "" } else { ", " };
                head += &run(&format!("{comma}{org}"), r#"<w:b w:val="0"/>"#);
            }
            if let Some(location) = location {
                head += &run(&format!(" · {location}"), muted);
            }
        }
        if let Some(dates) = dates {
            head += &run("\t", "");
            head += &run(dates, muted);
        }
        let tabs = format!(r#"<w:tabs><w:tab w:val="right" w:pos="{}"/></w:tabs>"#, self.text_width());
        if !title.is_empty() || dates.is_some() || (one_line && (org.is_some() || location.is_some())) {
            self.xml += &paragraph("Heading2", &tabs, &head);
        }
        let place = [org, location].into_iter().flatten().collect::<Vec<_>>().join(", ");
        if !one_line && !place.is_empty() {
            let italic = if self.look.centred { "<w:i/>" } else { "" };
            let keep = if bullets.is_empty() { "" } else { "<w:keepNext/>" };
            self.xml +=
                &paragraph("Normal", keep, &run(&place, &format!(r#"{italic}<w:color w:val="3D3D3D"/>"#)));
        }
        for bullet in bullets {
            self.xml += &paragraph("ListBullet", "", &run(bullet, ""));
        }
    }

    fn sections(&mut self) {
        for section in &self.doc.sections {
            self.xml += &paragraph("Heading1", "", &run(&section.title, ""));
            for block in &section.blocks {
                match block {
                    Block::Text { text } => self.xml += &paragraph("Normal", "", &run(text, "")),
                    Block::Entry { title, org, location, dates, bullets } => {
                        self.entry(title, org.as_deref(), location.as_deref(), dates.as_deref(), bullets);
                    }
                    Block::Keywords { label, items } => {
                        let mut runs = String::new();
                        if !label.is_empty() {
                            runs += &run(&format!("{label}: "), "<w:b/>");
                        }
                        runs += &run(&items.join(", "), "");
                        self.xml += &paragraph("Normal", "", &runs);
                    }
                }
            }
        }
        if let Some(footer) = &self.doc.footer {
            let small = r#"<w:color w:val="3D3D3D"/><w:sz w:val="18"/>"#;
            self.xml += &paragraph("Normal", r#"<w:spacing w:before="240"/>"#, &run(footer, small));
        }
    }

    fn document(&self) -> String {
        let (width, height) = page_size(self.doc.paper);
        let Look { margin_x, margin_y, .. } = self.look;
        format!(
            r#"{DECLARATION}<w:document xmlns:w="{W}" xmlns:r="{R}"><w:body>{}<w:sectPr><w:pgSz w:w="{width}" w:h="{height}"/><w:pgMar w:top="{margin_y}" w:right="{margin_x}" w:bottom="{margin_y}" w:left="{margin_x}" w:header="0" w:footer="0" w:gutter="0"/></w:sectPr></w:body></w:document>"#,
            self.xml
        )
    }

    fn relationships(&self) -> String {
        let mut out = format!(
            r#"{DECLARATION}<Relationships xmlns="{PACKAGE_RELS}"><Relationship Id="rId1" Type="{R}/styles" Target="styles.xml"/><Relationship Id="rId2" Type="{R}/numbering" Target="numbering.xml"/>"#
        );
        for (i, href) in self.links.iter().enumerate() {
            out += &format!(
                r#"<Relationship Id="rId{}" Type="{R}/hyperlink" Target="{}" TargetMode="External"/>"#,
                i + 3,
                xml(href)
            );
        }
        out + "</Relationships>"
    }
}

/// Width and height in twips.
fn page_size(paper: Paper) -> (u32, u32) {
    match paper {
        Paper::A4 => (11_906, 16_838),
        Paper::Letter => (12_240, 15_840),
    }
}

fn style(id: &str, name: &str, paragraph: &str, run: &str) -> String {
    let based = if id == "Normal" { "" } else { r#"<w:basedOn w:val="Normal"/><w:next w:val="Normal"/>"# };
    let default = if id == "Normal" { r#" w:default="1""# } else { "" };
    format!(
        r#"<w:style w:type="paragraph"{default} w:styleId="{id}"><w:name w:val="{name}"/>{based}<w:qFormat/><w:pPr>{paragraph}</w:pPr><w:rPr>{run}</w:rPr></w:style>"#
    )
}

fn styles(look: &Look, lang: &str) -> String {
    let Look { font, accent, body, name, heading, tracking, .. } = *look;
    let rule = if look.ruled {
        format!(r#"<w:pBdr><w:bottom w:val="single" w:sz="4" w:space="2" w:color="{accent}"/></w:pBdr>"#)
    } else {
        String::new()
    };
    let colour = format!(r#"<w:color w:val="{accent}"/>"#);
    [
        format!(
            r#"{DECLARATION}<w:styles xmlns:w="{W}"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="{font}" w:hAnsi="{font}" w:eastAsia="{font}" w:cs="{font}"/><w:color w:val="111111"/><w:sz w:val="{body}"/><w:szCs w:val="{body}"/><w:lang w:val="{lang}"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="80" w:line="252" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults>"#
        ),
        style("Normal", "Normal", "<w:widowControl/>", ""),
        style("Title", "Title", "<w:keepNext/>", &format!(r#"{colour}<w:sz w:val="{name}"/><w:szCs w:val="{name}"/>"#)),
        style(
            "Heading1",
            "heading 1",
            &format!(r#"<w:keepNext/><w:keepLines/>{rule}<w:spacing w:before="240" w:after="120"/><w:outlineLvl w:val="0"/>"#),
            &format!(r#"<w:b/>{colour}<w:spacing w:val="{tracking}"/><w:sz w:val="{heading}"/><w:szCs w:val="{heading}"/>"#),
        ),
        style(
            "Heading2",
            "heading 2",
            r#"<w:keepNext/><w:keepLines/><w:spacing w:before="160" w:after="40"/><w:outlineLvl w:val="1"/>"#,
            "<w:b/>",
        ),
        style(
            "ListBullet",
            "List Bullet",
            r#"<w:numPr><w:numId w:val="1"/></w:numPr><w:spacing w:after="40"/>"#,
            "",
        ),
        format!(
            r#"<w:style w:type="character" w:styleId="Hyperlink"><w:name w:val="Hyperlink"/><w:rPr>{colour}<w:u w:val="single"/></w:rPr></w:style></w:styles>"#
        ),
    ]
    .concat()
}

fn numbering() -> String {
    format!(
        r#"{DECLARATION}<w:numbering xmlns:w="{W}"><w:abstractNum w:abstractNumId="0"><w:multiLevelType w:val="singleLevel"/><w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="bullet"/><w:lvlText w:val="•"/><w:lvlJc w:val="left"/><w:pPr><w:ind w:left="284" w:hanging="227"/></w:pPr></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num></w:numbering>"#
    )
}

fn core_properties(doc: &PrintDoc) -> Result<String, Error> {
    let created = crate::created(doc)?.strftime("%Y-%m-%dT%H:%M:%SZ").to_string();
    Ok(format!(
        r#"{DECLARATION}<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"><dc:title>{}</dc:title><dc:creator>{}</dc:creator><dc:language>{}</dc:language><dcterms:created xsi:type="dcterms:W3CDTF">{created}</dcterms:created></cp:coreProperties>"#,
        xml(&crate::title(doc)),
        xml(&doc.name),
        doc.lang.code()
    ))
}

fn content_types() -> String {
    format!(
        r#"{DECLARATION}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/><Override PartName="/word/document.xml" ContentType="{TYPES}.document.main+xml"/><Override PartName="/word/numbering.xml" ContentType="{TYPES}.numbering+xml"/><Override PartName="/word/styles.xml" ContentType="{TYPES}.styles+xml"/></Types>"#
    )
}

fn package_relationships() -> String {
    format!(
        r#"{DECLARATION}<Relationships xmlns="{PACKAGE_RELS}"><Relationship Id="rId1" Type="{R}/officeDocument" Target="word/document.xml"/><Relationship Id="rId2" Type="{PACKAGE_RELS}/metadata/core-properties" Target="docProps/core.xml"/></Relationships>"#
    )
}

fn zipped(mut parts: Vec<(&str, String)>) -> Result<Vec<u8>, Error> {
    let failed = |e: &dyn std::fmt::Display| Error::Docx(e.to_string());
    // The time stays at its default, 1980-01-01; the host system is fixed so that all platforms agree.
    let options =
        SimpleFileOptions::default().compression_method(CompressionMethod::Deflated).system(System::Unix);
    parts.sort_by_key(|(name, _)| *name);
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in parts {
        zip.start_file(name, options).map_err(|e| failed(&e))?;
        zip.write_all(content.as_bytes()).map_err(|e| failed(&e))?;
    }
    Ok(zip.finish().map_err(|e| failed(&e))?.into_inner())
}

pub(crate) fn write(doc: &PrintDoc) -> Result<Vec<u8>, Error> {
    let core = core_properties(doc)?;
    let mut body = Body { doc, look: Look::of(doc.template), xml: String::new(), links: Vec::new() };
    body.header();
    body.sections();
    zipped(vec![
        ("[Content_Types].xml", content_types()),
        ("_rels/.rels", package_relationships()),
        ("docProps/core.xml", core),
        ("word/_rels/document.xml.rels", body.relationships()),
        ("word/document.xml", body.document()),
        ("word/numbering.xml", numbering()),
        ("word/styles.xml", styles(&body.look, doc.lang.code())),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_markup_and_drops_what_xml_cannot_hold() {
        assert_eq!(xml("<a> & \"b\" 'c' 👩"), "&lt;a&gt; &amp; &quot;b&quot; &apos;c&apos; 👩");
        assert_eq!(xml("a\u{0}\u{1}\u{B}\u{1F}\r\u{FFFE}b\tc\n"), "ab\tc\n");
        assert!(run("x\ny\tz", "").contains("x</w:t><w:br/>"));
    }

    #[test]
    fn margins_are_converted_to_twips() {
        assert_eq!(Look::of(Template::Classic).margin_x, 1020);
    }
}
