//! What a reader found in a file. Shared by the import of sources and by the check of a rendered resume.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// File formats that Curricle reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Pdf,
    Docx,
    Markdown,
    Text,
    Html,
    Json,
    Yaml,
    Toml,
    Csv,
}

/// The content of a document in reading order, before normalisation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Extracted {
    pub format: Format,
    /// Text that a person sees, in reading order. Hidden text is never part of it.
    pub text: String,
    /// Layout of paged formats; empty for the others.
    #[serde(default)]
    pub pages: Vec<Page>,
    /// Targets of links, in order, without duplicates.
    #[serde(default)]
    pub links: Vec<String>,
    /// Document properties such as `title`, `author`, `creator`, `lang`.
    #[serde(default)]
    pub metadata: BTreeMap<String, String>,
    #[serde(default)]
    pub notes: Vec<Note>,
}

/// Something about the document that the person or a check should know.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Note {
    pub kind: NoteKind,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum NoteKind {
    /// Text that is present in the file but invisible to a reader. The detail quotes it.
    HiddenText,
    /// A page with images and no text: probably a scan.
    ImageOnlyPage,
    /// Characters without a Unicode mapping.
    UnmappedGlyphs,
    /// Comments, tracked changes or notes that were left out.
    LeftOut,
    /// Tables, text boxes or columns whose reading order may differ between readers.
    ComplexLayout,
    /// Text in a page header or footer.
    HeaderFooter,
    /// Encoding that had to be guessed.
    GuessedEncoding,
}

/// One page of a paged document, in points, with the origin at the top left.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Page {
    pub width: f32,
    pub height: f32,
    pub lines: Vec<Line>,
    pub images: u32,
}

/// Glyphs that share a baseline and are close to each other.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub text: String,
    pub x: f32,
    /// Baseline, from the top of the page.
    pub y: f32,
    pub width: f32,
    /// Size of the largest glyph in points.
    pub size: f32,
    /// PostScript name of the first font, when known.
    #[serde(default)]
    pub font: Option<String>,
}
