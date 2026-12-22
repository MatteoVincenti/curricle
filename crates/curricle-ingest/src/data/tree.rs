//! One ordered tree for JSON, YAML and TOML. Maps keep the order of the file.

use std::fmt;

use curricle_core::document::Format;
use serde::de::{Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use toml::de::{DeTable, DeValue};

use crate::Error;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Node {
    /// Null is the empty string.
    Scalar(String),
    List(Vec<Node>),
    Map(Vec<(String, Node)>),
}

impl Node {
    pub(crate) fn is_empty(&self) -> bool {
        match self {
            Node::Scalar(s) => s.is_empty(),
            Node::List(l) => l.is_empty(),
            Node::Map(m) => m.is_empty(),
        }
    }

    pub(crate) fn get(&self, key: &str) -> Option<&Node> {
        match self {
            Node::Map(entries) => entries.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub(crate) fn text(&self) -> Option<&str> {
        match self {
            Node::Scalar(s) if !s.is_empty() => Some(s),
            _ => None,
        }
    }
}

struct NodeVisitor;

macro_rules! scalar {
    ($($method:ident: $type:ty),*) => {$(
        fn $method<E>(self, value: $type) -> Result<Node, E> {
            Ok(Node::Scalar(value.to_string()))
        }
    )*};
}

impl<'de> Visitor<'de> for NodeVisitor {
    type Value = Node;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a value")
    }

    scalar!(visit_bool: bool, visit_i64: i64, visit_u64: u64, visit_i128: i128, visit_u128: u128, visit_f64: f64, visit_str: &str);

    fn visit_unit<E>(self) -> Result<Node, E> {
        Ok(Node::Scalar(String::new()))
    }

    fn visit_none<E>(self) -> Result<Node, E> {
        Ok(Node::Scalar(String::new()))
    }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Node, D::Error> {
        Node::deserialize(deserializer)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Node, A::Error> {
        let mut items = Vec::new();
        while let Some(item) = seq.next_element()? {
            items.push(item);
        }
        Ok(Node::List(items))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Node, A::Error> {
        let mut entries = Vec::new();
        while let Some((key, value)) = map.next_entry::<Node, Node>()? {
            let key = match key {
                Node::Scalar(s) => s,
                _ => "key".into(),
            };
            entries.push((key, value));
        }
        Ok(Node::Map(entries))
    }
}

impl<'de> Deserialize<'de> for Node {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(NodeVisitor)
    }
}

fn corrupt(error: impl fmt::Display) -> Error {
    Error::Corrupt(error.to_string().chars().take(200).collect())
}

pub(super) fn parse(format: Format, source: &str) -> Result<Node, Error> {
    match format {
        // serde_json and the other two parsers bound their own recursion.
        Format::Json => serde_json::from_str(source).map_err(corrupt),
        Format::Yaml => {
            // Keep `yes`, `no` and `0755` as written instead of turning them into other values.
            let mut options = serde_saphyr::Options::default();
            options.strict_booleans = true;
            options.leading_zero_numbers_as_strings = true;
            let mut documents: Vec<Node> =
                serde_saphyr::from_multiple_with_options(source, options).map_err(corrupt)?;
            Ok(if documents.len() == 1 { documents.remove(0) } else { Node::List(documents) })
        }
        _ => Ok(toml_table(DeTable::parse(source).map_err(corrupt)?.into_inner())),
    }
}

/// `toml` sorts its tables; the key positions restore the order of the file.
fn toml_table(table: DeTable<'_>) -> Node {
    let mut entries: Vec<_> = table.into_iter().collect();
    entries.sort_by_key(|(key, _)| key.span().start);
    Node::Map(
        entries.into_iter().map(|(k, v)| (k.into_inner().into_owned(), toml_value(v.into_inner()))).collect(),
    )
}

fn toml_value(value: DeValue<'_>) -> Node {
    match value {
        DeValue::String(s) => Node::Scalar(s.into_owned()),
        DeValue::Integer(i) => Node::Scalar(i.to_string()),
        DeValue::Float(f) => Node::Scalar(f.to_string()),
        DeValue::Boolean(b) => Node::Scalar(b.to_string()),
        DeValue::Datetime(d) => Node::Scalar(d.to_string()),
        DeValue::Array(a) => Node::List(a.into_iter().map(|v| toml_value(v.into_inner())).collect()),
        DeValue::Table(t) => toml_table(t),
    }
}
