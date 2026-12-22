//! Structured files as labelled lines, in the order they were written.

mod csv;
mod resume;
mod tree;

use curricle_core::document::{Extracted, Format};

use crate::{Error, Limits, extracted};
pub(crate) use tree::Node;

pub(crate) fn read(format: Format, name: &str, bytes: &[u8], limits: &Limits) -> Result<Extracted, Error> {
    let (source, guessed) = crate::text::decode(bytes)?;
    let mut out = Writer::new(limits.max_text);
    if format == Format::Csv {
        csv::write(name, &source, &mut out)?;
    } else {
        let root = tree::parse(format, &source)?;
        match resume::sections(&root) {
            Some(entries) => resume::write(entries, &mut out)?,
            None => out.node(&root, 0)?,
        }
    }
    let mut result = extracted(format, crate::tidy(&out.text));
    if guessed {
        result.notes.push(crate::note(
            curricle_core::document::NoteKind::GuessedEncoding,
            "not UTF-8 or UTF-16; read as Windows-1252",
        ));
    }
    Ok(result)
}

/// Text output with a ceiling, since a small input can repeat long keys many times.
pub(crate) struct Writer {
    text: String,
    max: usize,
}

impl Writer {
    fn new(max: usize) -> Self {
        Self { text: String::new(), max }
    }

    fn line(&mut self, indent: usize, line: &str) -> Result<(), Error> {
        for _ in 0..indent.min(12) {
            self.text.push(' ');
        }
        self.text.push_str(line);
        self.text.push('\n');
        if self.text.len() > self.max {
            return Err(Error::LimitExceeded("text"));
        }
        Ok(())
    }

    fn blank(&mut self) {
        self.text.push('\n');
    }

    /// `key: value` for scalars, a heading with indented content for the rest.
    fn node(&mut self, node: &Node, indent: usize) -> Result<(), Error> {
        match node {
            Node::Scalar(value) => self.line(indent, value)?,
            Node::List(items) => {
                for item in items {
                    match item {
                        Node::Scalar(value) => self.line(indent, &format!("- {value}"))?,
                        other => {
                            self.node(other, indent + 2)?;
                            self.blank();
                        }
                    }
                }
            }
            Node::Map(entries) => {
                for (key, value) in entries {
                    self.entry(key, value, indent)?;
                }
            }
        }
        Ok(())
    }

    fn entry(&mut self, key: &str, value: &Node, indent: usize) -> Result<(), Error> {
        match value {
            _ if value.is_empty() => Ok(()),
            Node::Scalar(value) => self.line(indent, &format!("{key}: {value}")),
            other => {
                self.line(indent, &format!("{key}:"))?;
                self.node(other, indent + 2)
            }
        }
    }
}
