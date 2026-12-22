//! Small synthetic files built in code. All names and companies are invented.

#![allow(dead_code, clippy::unwrap_used, reason = "shared by unit and property tests")]

use std::io::{Cursor, Write};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

/// Numbered objects from 1, then a matching cross-reference table. Object 1 is the catalog.
pub(crate) fn pdf_from_objects(objects: &[Vec<u8>], trailer: &str) -> Vec<u8> {
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (i, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n", i + 1).bytes());
        out.extend(object);
        out.extend(b"\nendobj\n");
    }
    let table = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
    for offset in offsets {
        out.extend(format!("{offset:010} 00000 n \n").bytes());
    }
    let size = objects.len() + 1;
    out.extend(
        format!("trailer\n<< /Size {size} /Root 1 0 R {trailer} >>\nstartxref\n{table}\n%%EOF\n").bytes(),
    );
    out
}

fn stream(dictionary: &str, data: &[u8]) -> Vec<u8> {
    let mut out = format!("<< {dictionary} /Length {} >>\nstream\n", data.len()).into_bytes();
    out.extend(data);
    out.extend(b"\nendstream");
    out
}

/// One 600 by 800 point page per content stream, with Helvetica as `/F1`, a grey image as `/Im`,
/// a fully transparent graphics state as `/Clear` and one link.
pub(crate) fn pdf(contents: &[&str]) -> Vec<u8> {
    let resources =
        "<< /Font << /F1 3 0 R >> /XObject << /Im 4 0 R >> /ExtGState << /Clear << /ca 0 >> >> >>";
    let kids: String = (0..contents.len()).map(|i| format!("{} 0 R ", 7 + 2 * i)).collect();
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R /Lang (en) >>".to_vec(),
        format!("<< /Type /Pages /Count {} /Kids [{kids}] /MediaBox [0 0 600 800] >>", contents.len())
            .into_bytes(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec(),
        stream(
            "/Type /XObject /Subtype /Image /Width 2 /Height 2 /ColorSpace /DeviceGray /BitsPerComponent 8",
            b"abcd",
        ),
        b"<< /Title (Curriculum) /Author (Ada Example) /Creator (fixtures) >>".to_vec(),
        b"<< /Type /Annot /Subtype /Link /Rect [0 0 1 1] /A << /S /URI /URI (https://example.org/ada) >> >>"
            .to_vec(),
    ];
    for (i, content) in contents.iter().enumerate() {
        let id = 7 + 2 * i;
        let page = format!(
            "<< /Type /Page /Parent 2 0 R /Resources {resources} /Contents {} 0 R /Annots [6 0 R] >>",
            id + 1
        );
        objects.push(page.into_bytes());
        objects.push(stream("", content.as_bytes()));
    }
    pdf_from_objects(&objects, "/Info 5 0 R")
}

/// Show a line at a position measured from the bottom left.
pub(crate) fn show(x: u32, y: u32, size: u32, text: &str) -> String {
    format!("BT /F1 {size} Tf {x} {y} Td ({text}) Tj ET\n")
}

pub(crate) fn encrypted_pdf() -> Vec<u8> {
    let key = "41".repeat(32);
    let objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Count 0 /Kids [] >>".to_vec(),
        format!("<< /Filter /Standard /V 1 /R 2 /O <{key}> /U <{key}> /P -4 >>").into_bytes(),
    ];
    pdf_from_objects(&objects, "/Encrypt 3 0 R /ID [<0102> <0102>]")
}

/// A page tree that is one long chain.
pub(crate) fn deep_page_tree(depth: usize) -> Vec<u8> {
    let mut objects = vec![b"<< /Type /Catalog /Pages 2 0 R >>".to_vec()];
    for i in 0..depth {
        objects.push(format!("<< /Type /Pages /Count 1 /Kids [{} 0 R] >>", i + 3).into_bytes());
    }
    objects.push(b"<< /Type /Page /MediaBox [0 0 10 10] >>".to_vec());
    pdf_from_objects(&objects, "")
}

pub(crate) fn zip(parts: &[(&str, &[u8])]) -> Vec<u8> {
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in parts {
        writer.start_file(*name, options).unwrap();
        writer.write_all(data).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

pub(crate) const NAMESPACES: &str = concat!(
    "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" ",
    "xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" ",
    "xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\""
);

pub(crate) fn document_xml(body: &str) -> String {
    format!("<?xml version=\"1.0\"?><w:document {NAMESPACES}><w:body>{body}</w:body></w:document>")
}

pub(crate) fn docx(body: &str) -> Vec<u8> {
    zip(&[("word/document.xml", document_xml(body).as_bytes())])
}
