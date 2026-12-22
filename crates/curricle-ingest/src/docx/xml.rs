//! A small XML tree with local names only. No DTD, no external entities, bounded depth and size.

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

use crate::Error;

const MAX_DEPTH: usize = 128;
const MAX_NODES: usize = 1_000_000;

/// An element, or a piece of text when the name is empty.
#[derive(Debug, Default)]
pub(super) struct Node {
    pub name: String,
    attributes: Vec<(String, String)>,
    pub children: Vec<Node>,
    value: String,
}

impl Node {
    pub(super) fn attr(&self, name: &str) -> Option<&str> {
        self.attributes.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }

    pub(super) fn child(&self, name: &str) -> Option<&Node> {
        self.children.iter().find(|c| c.name == name)
    }

    /// The first element of that name, depth first, this one included.
    pub(super) fn find(&self, name: &str) -> Option<&Node> {
        if self.name == name {
            return Some(self);
        }
        self.children.iter().find_map(|c| c.find(name))
    }

    pub(super) fn text(&self) -> String {
        let mut out = self.value.clone();
        for child in &self.children {
            out.push_str(&child.text());
        }
        out
    }
}

fn corrupt(error: impl std::fmt::Display) -> Error {
    Error::Corrupt(format!("bad XML: {error}"))
}

pub(super) fn parse(data: &[u8]) -> Result<Node, Error> {
    let text = crate::text::decode(data)?.0;
    let mut reader = Reader::from_str(&text);
    let mut stack = vec![Node::default()];
    let mut nodes = 0;
    loop {
        nodes += 1;
        if nodes > MAX_NODES {
            return Err(Error::LimitExceeded("XML elements"));
        }
        match reader.read_event().map_err(corrupt)? {
            Event::Start(start) => {
                if stack.len() > MAX_DEPTH {
                    return Err(Error::LimitExceeded("XML depth"));
                }
                stack.push(element(&start)?);
            }
            Event::Empty(start) => append(&mut stack, element(&start)?),
            Event::End(_) => match stack.pop() {
                Some(node) if !stack.is_empty() => append(&mut stack, node),
                _ => return Err(corrupt("unbalanced tags")),
            },
            Event::Text(t) => append_text(&mut stack, &t),
            Event::CData(t) => append_text(&mut stack, &t),
            Event::GeneralRef(reference) => {
                let resolved = match reference.resolve_char_ref().map_err(corrupt)? {
                    Some(c) => c.to_string(),
                    None => {
                        let name: &str = &reference;
                        quick_xml::escape::resolve_predefined_entity(name)
                            .ok_or_else(|| corrupt("unknown entity"))?
                            .to_owned()
                    }
                };
                append_text(&mut stack, &resolved);
            }
            Event::DocType(_) => return Err(corrupt("document type declarations are not allowed")),
            Event::Eof => break,
            _ => {}
        }
    }
    match (stack.pop(), stack.is_empty()) {
        (Some(root), true) => Ok(root.children.into_iter().find(|c| !c.name.is_empty()).unwrap_or_default()),
        _ => Err(corrupt("unclosed tags")),
    }
}

fn append(stack: &mut [Node], node: Node) {
    if let Some(parent) = stack.last_mut() {
        parent.children.push(node);
    }
}

fn append_text(stack: &mut [Node], text: &str) {
    let Some(parent) = stack.last_mut() else { return };
    match parent.children.last_mut() {
        Some(last) if last.name.is_empty() => last.value.push_str(text),
        _ => parent.children.push(Node { value: text.to_owned(), ..Node::default() }),
    }
}

fn element(start: &BytesStart<'_>) -> Result<Node, Error> {
    let name = start.local_name().as_ref().to_owned();
    let mut attributes = Vec::new();
    for attribute in start.attributes() {
        let attribute = attribute.map_err(corrupt)?;
        if attribute.key.as_ref().starts_with("xmlns") {
            continue;
        }
        let key = attribute.key.local_name().as_ref().to_owned();
        let value = quick_xml::escape::unescape(&attribute.value).map_err(corrupt)?.into_owned();
        attributes.push((key, value));
    }
    Ok(Node { name, attributes, ..Node::default() })
}
