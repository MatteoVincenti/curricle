//! Readers for untrusted input: documents, structured files and web pages.
//!
//! Every reader takes bytes and [`Limits`] and returns [`Extracted`]. Text that a person would not
//! see never reaches [`Extracted::text`]; it is quoted in a note instead.
//!
//! The limits and `catch_unwind` cannot stop a stack overflow or an out-of-memory abort inside a
//! parsing library. A caller that reads hostile files should do so in a process it can lose.

mod data;
mod docx;
mod html;
mod pdf;
mod text;
pub mod web;

use std::collections::BTreeMap;

use curricle_core::document::{Extracted, Format, Note, NoteKind};

pub use pdf::second_reader;

/// Bounds on what a single input may cost.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Limits {
    /// Size of the file or of a downloaded body.
    pub max_bytes: usize,
    /// Bytes inflated from a compressed container, all parts together.
    pub max_unpacked: usize,
    /// Entries in a zip container.
    pub max_entries: usize,
    /// Inflated to compressed size, checked only for parts that inflate above 1 MiB.
    pub max_ratio: u32,
    pub max_pages: usize,
    /// Bytes of extracted text.
    pub max_text: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_bytes: 20 << 20,
            max_unpacked: 64 << 20,
            max_entries: 2000,
            max_ratio: 200,
            max_pages: 60,
            max_text: 2 << 20,
        }
    }
}

/// Why an input was refused. [`Error::code`] is stable; the message is not.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the input is larger than {0} bytes")]
    TooLarge(usize),
    #[error("this format is not supported")]
    UnsupportedFormat,
    #[error("the document is encrypted")]
    Encrypted,
    #[error("the document is damaged: {0}")]
    Corrupt(String),
    #[error("the document exceeds the limit on {0}")]
    LimitExceeded(&'static str),
    #[error("the address is not allowed: {0}")]
    BlockedAddress(String),
    #[error("the server answered with status {0}")]
    HttpStatus(u16),
    #[error("the file is not text")]
    NotText,
    /// Never returned by [`read`]; for callers that give up on a document with only page images.
    #[error("the document is a scan with no text")]
    ScannedDocument,
    #[error("the URL is not valid: {0}")]
    InvalidUrl(&'static str),
    #[error("the request failed: {0}")]
    Network(String),
}

impl Error {
    pub fn code(&self) -> &'static str {
        match self {
            Error::TooLarge(_) => "too_large",
            Error::UnsupportedFormat => "unsupported_format",
            Error::Encrypted => "encrypted",
            Error::Corrupt(_) => "corrupt",
            Error::LimitExceeded(_) => "limit_exceeded",
            Error::BlockedAddress(_) => "blocked_address",
            Error::HttpStatus(_) => "http_status",
            Error::NotText => "not_text",
            Error::ScannedDocument => "scanned_document",
            Error::InvalidUrl(_) => "invalid_url",
            Error::Network(_) => "network",
        }
    }
}

/// A hostile file could otherwise return one note or link per character.
const MAX_NOTES: usize = 500;
const MAX_LINKS: usize = 1000;

const OLE_MAGIC: &[u8] = &[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
const BINARY_MAGIC: &[&[u8]] =
    &[b"\x89PNG", b"\xFF\xD8\xFF", b"GIF8", b"\x1F\x8B", OLE_MAGIC, b"\x7FELF", b"Rar!"];

/// Guess the format from the content first and the file name second.
pub fn detect(name: &str, bytes: &[u8]) -> Option<Format> {
    let extension = extension(name);
    if bytes.starts_with(b"%PDF-") || (extension == "pdf" && find(&bytes[..bytes.len().min(1024)], b"%PDF-"))
    {
        return Some(Format::Pdf);
    }
    if bytes.starts_with(b"PK\x03\x04") || bytes.starts_with(b"PK\x05\x06") {
        return (extension == "docx" || find(bytes, b"word/document.xml")).then_some(Format::Docx);
    }
    if BINARY_MAGIC.iter().any(|magic| bytes.starts_with(magic)) {
        return None;
    }
    let utf16 = bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]);
    if !utf16 && bytes.contains(&0) {
        return None;
    }
    if html::looks_like_html(bytes) {
        return Some(Format::Html);
    }
    match extension.as_str() {
        "md" | "markdown" => Some(Format::Markdown),
        "txt" | "text" => Some(Format::Text),
        "html" | "htm" | "xhtml" => Some(Format::Html),
        "json" => Some(Format::Json),
        "yaml" | "yml" => Some(Format::Yaml),
        "toml" => Some(Format::Toml),
        "csv" => Some(Format::Csv),
        // A binary format was announced but the content is not one.
        "pdf" | "docx" => None,
        _ if !utf16 && std::str::from_utf8(bytes).is_err() => None,
        _ if bytes.trim_ascii_start().starts_with(b"{") => Some(Format::Json),
        _ => Some(Format::Text),
    }
}

/// Read a document that is already in memory.
pub fn read(name: &str, bytes: &[u8], limits: &Limits) -> Result<Extracted, Error> {
    if bytes.len() > limits.max_bytes {
        return Err(Error::TooLarge(limits.max_bytes));
    }
    let Some(format) = detect(name, bytes) else { return Err(refusal(name, bytes)) };
    let mut extracted = match format {
        Format::Pdf => pdf::read(bytes, limits)?,
        Format::Docx => docx::read(bytes, limits)?,
        Format::Html => html::read(bytes, limits)?,
        Format::Markdown | Format::Text => text::read(format, bytes)?,
        Format::Json | Format::Yaml | Format::Toml | Format::Csv => data::read(format, name, bytes, limits)?,
    };
    if extracted.text.len() > limits.max_text {
        return Err(Error::LimitExceeded("text"));
    }
    let mut seen = std::collections::BTreeSet::new();
    extracted.notes.retain(|n| seen.insert((n.kind, n.detail.clone())));
    extracted.notes.truncate(MAX_NOTES);
    Ok(extracted)
}

/// The most helpful error for content that no reader takes.
fn refusal(name: &str, bytes: &[u8]) -> Error {
    // Password protected Office files are OLE containers with a stream of this name.
    let encrypted_package: Vec<u8> = "EncryptedPackage".encode_utf16().flat_map(u16::to_le_bytes).collect();
    if bytes.starts_with(OLE_MAGIC) && find(bytes, &encrypted_package) {
        Error::Encrypted
    } else if matches!(
        extension(name).as_str(),
        "txt" | "md" | "markdown" | "csv" | "json" | "yaml" | "yml" | "toml"
    ) {
        Error::NotText
    } else {
        Error::UnsupportedFormat
    }
}

fn extension(name: &str) -> String {
    name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default()
}

fn find(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

fn extracted(format: Format, text: String) -> Extracted {
    Extracted {
        format,
        text,
        pages: Vec::new(),
        links: Vec::new(),
        metadata: BTreeMap::new(),
        notes: Vec::new(),
    }
}

/// A note that quotes document text, cut so that a hostile file cannot flood the report.
fn note(kind: NoteKind, detail: &str) -> Note {
    let mut chars = detail.trim().chars();
    let mut cut: String = chars.by_ref().take(300).collect();
    if chars.next().is_some() {
        cut.push('…');
    }
    Note { kind, detail: cut }
}

fn push_unique(list: &mut Vec<String>, value: String) {
    if !value.is_empty() && list.len() < MAX_LINKS && !list.contains(&value) {
        list.push(value);
    }
}

/// Trim line ends and keep at most one blank line in a row.
fn tidy(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut blank = false;
    for line in text.lines().map(str::trim_end) {
        if line.is_empty() {
            blank = true;
            continue;
        }
        if !out.is_empty() {
            out.push('\n');
            if blank {
                out.push('\n');
            }
        }
        blank = false;
        out.push_str(line);
    }
    if !out.is_empty() {
        out.push('\n');
    }
    out
}

#[cfg(test)]
#[path = "../tests/fixtures/mod.rs"]
mod fixtures;

#[cfg(test)]
mod tests;
