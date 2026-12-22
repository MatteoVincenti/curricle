//! Headings, lists, table rows and link text; everything else is paragraphs.

use ego_tree::iter::Edge;
use scraper::ElementRef;

use crate::{Error, push_unique, tidy};

/// Elements whose content is not page text. Hidden elements are removed before this.
const SKIPPED: &[&str] =
    &["script", "style", "template", "noscript", "nav", "iframe", "svg", "button", "select", "head"];
const BLOCKS: &[&str] = &[
    "address",
    "article",
    "aside",
    "blockquote",
    "br",
    "dd",
    "div",
    "dl",
    "dt",
    "figure",
    "footer",
    "form",
    "header",
    "hr",
    "main",
    "ol",
    "p",
    "pre",
    "section",
    "table",
    "tbody",
    "thead",
    "tr",
    "ul",
];

/// Walks the tree without recursion, so depth is not a concern.
pub(super) fn render(
    root: ElementRef<'_>,
    links: &mut Vec<String>,
    max_text: usize,
) -> Result<String, Error> {
    let mut out = String::new();
    let mut skipping = None;
    for edge in root.traverse() {
        match edge {
            Edge::Open(node) if skipping.is_none() => {
                if let Some(text) = node.value().as_text() {
                    push_words(&mut out, text);
                } else if let Some(element) = node.value().as_element() {
                    let name = element.name();
                    if SKIPPED.contains(&name) {
                        skipping = Some(node.id());
                        continue;
                    }
                    if let Some(level) = heading(name) {
                        out.push_str("\n\n");
                        out.push_str(&"#".repeat(level));
                        out.push(' ');
                    } else if name == "li" {
                        out.push_str("\n- ");
                    } else if BLOCKS.contains(&name) {
                        out.push('\n');
                    } else if matches!(name, "td" | "th") && !out.ends_with(['\n', ' ']) {
                        out.push_str(" | ");
                    } else if name == "a"
                        && let Some(href) = element.attr("href")
                        && ["http://", "https://", "mailto:"].iter().any(|s| href.starts_with(s))
                    {
                        push_unique(links, href.to_owned());
                    }
                }
            }
            Edge::Close(node) if skipping == Some(node.id()) => skipping = None,
            Edge::Close(node) if skipping.is_none() => {
                if let Some(element) = node.value().as_element()
                    && (heading(element.name()).is_some() || BLOCKS.contains(&element.name()))
                {
                    out.push('\n');
                }
            }
            _ => {}
        }
        if out.len() > max_text.saturating_mul(2) {
            return Err(Error::LimitExceeded("text"));
        }
    }
    // A list item that opens with a block leaves its marker alone on a line.
    let lines: Vec<&str> = out.lines().map(str::trim).collect();
    let mut joined = String::with_capacity(out.len());
    let mut marker = false;
    for line in lines {
        if line == "-" {
            marker = true;
        } else if !(marker && line.is_empty()) {
            let line = if marker { format!("- {line}") } else { line.to_owned() };
            if marker {
                marker = false;
            }
            // Items of one list stay together even when each holds a paragraph.
            if joined.ends_with("\n\n") && line.starts_with("- ") {
                let previous = joined.trim_end().rsplit('\n').next().unwrap_or_default();
                if previous.starts_with("- ") {
                    joined.truncate(joined.trim_end().len() + 1);
                }
            }
            joined.push_str(&line);
            joined.push('\n');
        }
    }
    Ok(tidy(&joined))
}

fn heading(name: &str) -> Option<usize> {
    let level = name.strip_prefix('h')?.parse().ok()?;
    (1..=6).contains(&level).then_some(level)
}

/// Append text with runs of white space collapsed, as a browser shows it.
fn push_words(out: &mut String, text: &str) {
    let space = |out: &mut String| {
        if !out.is_empty() && !out.ends_with([' ', '\n']) {
            out.push(' ');
        }
    };
    if text.starts_with(char::is_whitespace) {
        space(out);
    }
    for (i, word) in text.split_whitespace().enumerate() {
        if i > 0 {
            space(out);
        }
        out.push_str(word);
    }
    if text.ends_with(char::is_whitespace) {
        space(out);
    }
}
