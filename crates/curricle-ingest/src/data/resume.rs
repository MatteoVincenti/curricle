//! JSON Resume v1 written as the blocks a resume has. Unknown fields are kept as labelled lines.

use super::{Node, Writer};
use crate::Error;

/// Where each part of an entry heading comes from.
struct Shape {
    section: &'static str,
    title: &'static [&'static str],
    org: &'static [&'static str],
    start: &'static str,
    end: &'static str,
}

const fn shape(section: &'static str, title: &'static [&'static str], org: &'static [&'static str]) -> Shape {
    Shape { section, title, org, start: "startDate", end: "endDate" }
}

const fn dated(
    section: &'static str,
    title: &'static [&'static str],
    org: &'static str,
    date: &'static str,
) -> Shape {
    let org: &[&str] = match org.as_bytes() {
        b"awarder" => &["awarder"],
        b"issuer" => &["issuer"],
        _ => &["publisher"],
    };
    Shape { section, title, org, start: date, end: "" }
}

const SHAPES: &[Shape] = &[
    shape("work", &["position"], &["name", "company"]),
    shape("volunteer", &["position"], &["organization"]),
    shape("education", &["studyType", "area"], &["institution"]),
    shape("projects", &["name"], &["entity"]),
    dated("awards", &["title"], "awarder", "date"),
    dated("certificates", &["name"], "issuer", "date"),
    dated("publications", &["name"], "publisher", "releaseDate"),
];

pub(super) fn sections(root: &Node) -> Option<&[(String, Node)]> {
    let Node::Map(entries) = root else { return None };
    let basics = matches!(root.get("basics"), Some(Node::Map(_)));
    let work = matches!(root.get("work"), Some(Node::List(l))
        if l.iter().any(|w| w.get("position").is_some()));
    (basics || work).then_some(entries)
}

pub(super) fn write(sections: &[(String, Node)], out: &mut Writer) -> Result<(), Error> {
    for (name, value) in sections {
        out.blank();
        match (name.as_str(), value) {
            ("basics", Node::Map(fields)) => basics(fields, out)?,
            ("meta" | "$schema", _) => {}
            (_, Node::List(items)) if !items.is_empty() => {
                out.line(0, &format!("## {name}"))?;
                let shape = SHAPES.iter().find(|s| s.section == name);
                for item in items {
                    match (shape, item) {
                        (Some(shape), Node::Map(fields)) => entry(shape, item, fields, out)?,
                        (_, Node::Map(fields)) => compact(fields, out)?,
                        _ => out.node(item, 0)?,
                    }
                }
            }
            _ => out.entry(name, value, 0)?,
        }
    }
    Ok(())
}

fn basics(fields: &[(String, Node)], out: &mut Writer) -> Result<(), Error> {
    for (key, value) in fields {
        match (key.as_str(), value) {
            ("name" | "label" | "summary" | "email" | "phone" | "url", Node::Scalar(s)) if !s.is_empty() => {
                out.line(0, s)?;
            }
            ("location", Node::Map(place)) => {
                let parts: Vec<&str> = place.iter().filter_map(|(_, v)| v.text()).collect();
                out.line(0, &parts.join(", "))?;
            }
            ("profiles", Node::List(profiles)) => {
                for profile in profiles {
                    let parts: Vec<&str> = ["network", "username", "url"]
                        .iter()
                        .filter_map(|k| profile.get(k)?.text())
                        .collect();
                    out.line(0, &parts.join(" "))?;
                }
            }
            _ => out.entry(key, value, 0)?,
        }
    }
    Ok(())
}

/// `Title, Organisation, start – end`, then the text of the entry.
fn entry(shape: &Shape, item: &Node, fields: &[(String, Node)], out: &mut Writer) -> Result<(), Error> {
    let text = |key: &str| item.get(key).and_then(Node::text);
    let title = shape.title.iter().filter_map(|k| text(k)).collect::<Vec<_>>().join(" ");
    let org = shape.org.iter().find_map(|k| text(k)).unwrap_or_default();
    // An open range stays open: "present" would be a claim the file does not make.
    let dates = match (text(shape.start), text(shape.end)) {
        (Some(start), Some(end)) => format!("{start} – {end}"),
        (Some(start), None) if !shape.end.is_empty() => format!("{start} –"),
        (Some(date), None) | (None, Some(date)) => date.to_owned(),
        (None, None) => String::new(),
    };
    let heading: Vec<&str> =
        [title.as_str(), org, dates.as_str()].into_iter().filter(|s| !s.is_empty()).collect();
    out.blank();
    out.line(0, &heading.join(", "))?;
    let used_org = shape.org.iter().find(|k| text(k).is_some()).copied().unwrap_or_default();
    for (key, value) in fields {
        let key = key.as_str();
        if shape.title.contains(&key) || key == used_org || key == shape.start || key == shape.end {
            continue;
        }
        match (key, value) {
            ("summary" | "description" | "location", Node::Scalar(s)) if !s.is_empty() => out.line(0, s)?,
            ("highlights", list) => out.node(list, 0)?,
            _ => out.entry(key, value, 0)?,
        }
    }
    Ok(())
}

/// Skills, languages, interests and references: one line each.
fn compact(fields: &[(String, Node)], out: &mut Writer) -> Result<(), Error> {
    let parts: Vec<String> = fields
        .iter()
        .filter(|(_, v)| !v.is_empty())
        .map(|(key, value)| match value {
            Node::Scalar(s) => s.clone(),
            Node::List(l) => l.iter().filter_map(Node::text).collect::<Vec<_>>().join(", "),
            Node::Map(_) => key.clone(),
        })
        .collect();
    out.line(0, &format!("- {}", parts.join(": ")))
}
