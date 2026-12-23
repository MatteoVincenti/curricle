//! HTML to light Markdown: hidden elements are removed first, then the article is looked for.

mod markdown;

use curricle_core::document::{Extracted, Format, NoteKind};
use dom_smoothie::Readability;
use scraper::{Html, Selector};
use serde_json::Value;

use crate::{Error, Limits, extracted, note, tidy};

/// Parsing cost grows with the square of the nesting; no real page comes near this many tags.
const MAX_TAGS: usize = 100_000;
/// Deeper trees are not handed to the article finder, which recurses.
const MAX_ARTICLE_DEPTH: usize = 200;

pub(crate) fn looks_like_html(bytes: &[u8]) -> bool {
    let mut head = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes).trim_ascii_start();
    while let Some(rest) = head.strip_prefix(b"<!--") {
        let Some(end) = rest.windows(3).position(|w| w == b"-->") else { return false };
        head = rest[end + 3..].trim_ascii_start();
    }
    [&b"<!doctype html"[..], b"<html"]
        .iter()
        .any(|tag| head.get(..tag.len()).is_some_and(|h| h.eq_ignore_ascii_case(tag)))
}

pub(crate) fn read(bytes: &[u8], limits: &Limits) -> Result<Extracted, Error> {
    let (source, guessed) = crate::text::decode(bytes)?;
    if source.matches('<').count() > MAX_TAGS {
        return Err(Error::LimitExceeded("HTML elements"));
    }
    let mut document = Html::parse_document(&source);
    let mut out = extracted(Format::Html, String::new());
    if guessed {
        out.notes.push(note(NoteKind::GuessedEncoding, "not UTF-8 or UTF-16; read as Windows-1252"));
    }
    let postings = job_postings(&document, limits, &mut out)?;
    add_metadata(&mut out, &document);

    remove_hidden(&mut document, &mut out);

    let body = document.select(&selector("body")?).next().unwrap_or_else(|| document.root_element());
    let whole = markdown::render(body, &mut out.links, limits.max_text)?;
    let mut text = match article(&document, limits)? {
        // The finder is for pages with a lot around the text. A resume with a table is not such a page: there
        // it keeps the table and drops the list beside it.
        Some((found, links)) if found.len() >= 250 && found.len() * 10 >= core_length(&document) * 9 => {
            let left_out = whole.split_whitespace().count().saturating_sub(found.split_whitespace().count());
            if left_out > 0 {
                let detail = format!("{left_out} words around the main text, such as menus and page footers");
                out.notes.push(note(NoteKind::LeftOut, &detail));
            }
            out.links = links;
            match out.metadata.get("title") {
                Some(title) if !found.contains(title.as_str()) => format!("# {title}\n\n{found}"),
                _ => found,
            }
        }
        _ => whole,
    };
    if !postings.is_empty() {
        text = format!("{postings}\n{text}");
    }
    out.text = tidy(&text);
    Ok(out)
}

/// Take out what a browser would not show, and quote the sentences that were there.
fn remove_hidden(document: &mut Html, out: &mut Extracted) {
    for (id, text) in hidden_elements(document) {
        if let Some(mut node) = document.tree.get_mut(id) {
            node.detach();
        }
        if text.split_whitespace().nth(3).is_some() && out.notes.len() < 100 {
            out.notes.push(note(NoteKind::HiddenText, &text));
        }
    }
}

fn selector(css: &str) -> Result<Selector, Error> {
    Selector::parse(css).map_err(|_| Error::Corrupt("internal selector".into()))
}

fn add_metadata(out: &mut Extracted, document: &Html) {
    let first = |css: &str| selector(css).ok().and_then(|s| document.select(&s).next());
    let title = first("title").map(|t| t.text().collect::<String>());
    let lang = first("html").and_then(|h| h.value().attr("lang").map(str::to_owned));
    let author = first("meta[name=author]").and_then(|m| m.value().attr("content").map(str::to_owned));
    for (key, value) in [("title", title), ("lang", lang), ("author", author)] {
        let value = value.map(|v| v.split_whitespace().collect::<Vec<_>>().join(" ")).unwrap_or_default();
        if !value.is_empty() {
            out.metadata.insert(key.into(), value.chars().take(500).collect());
        }
    }
}

/// True when a style attribute takes the element out of sight.
fn hides(style: &str) -> bool {
    style.split(';').filter_map(|d| d.split_once(':')).any(|(property, value)| {
        let value = value.split('!').next().unwrap_or_default().trim().to_ascii_lowercase();
        match property.trim().to_ascii_lowercase().as_str() {
            "display" => value == "none",
            "opacity" => value.trim_end_matches('%').parse() == Ok(0.0_f32),
            "visibility" => value == "hidden",
            "font-size" => {
                value.trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '%').parse() == Ok(0.0_f32)
            }
            _ => false,
        }
    })
}

/// The outermost unseen elements, with the text they would have shown.
fn hidden_elements(document: &Html) -> Vec<(ego_tree::NodeId, String)> {
    let mut found = Vec::new();
    let mut pending = vec![document.tree.root()];
    while let Some(node) = pending.pop() {
        let element = node.value().as_element();
        let code = element.is_some_and(|e| matches!(e.name(), "script" | "style" | "template" | "noscript"));
        let unseen = element.is_some_and(|e| {
            e.attr("hidden").is_some()
                || e.attr("aria-hidden").is_some_and(|v| v.eq_ignore_ascii_case("true"))
                || e.attr("style").is_some_and(hides)
        });
        if code || unseen {
            let text = if code {
                String::new()
            } else {
                node.descendants()
                    .filter_map(|n| n.value().as_text().map(|t| &**t))
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            found.push((node.id(), text.split_whitespace().collect::<Vec<_>>().join(" ")));
        } else {
            let mut children: Vec<_> = node.children().collect();
            children.reverse();
            pending.extend(children);
        }
    }
    found
}

/// Length of the text that is not in a menu, a side box, a form or the end of the page.
fn core_length(document: &Html) -> usize {
    let mut length = 0;
    let mut pending = vec![document.tree.root()];
    while let Some(node) = pending.pop() {
        if let Some(text) = node.value().as_text() {
            length += text.split_whitespace().map(|word| word.len() + 1).sum::<usize>();
        }
        let around = node.value().as_element().is_some_and(|e| {
            matches!(e.name(), "head" | "nav" | "aside" | "footer" | "form" | "button" | "select")
        });
        if !around {
            pending.extend(node.children());
        }
    }
    length
}

/// The main content and its links, if the page looks like it has an article.
fn article(document: &Html, limits: &Limits) -> Result<Option<(String, Vec<String>)>, Error> {
    let deep = document.tree.nodes().any(|n| n.ancestors().nth(MAX_ARTICLE_DEPTH).is_some());
    if deep {
        return Ok(None);
    }
    let Ok(mut reader) = Readability::new(document.html(), None, None) else { return Ok(None) };
    let Ok(article) = reader.parse() else { return Ok(None) };
    let fragment = Html::parse_fragment(&article.content);
    // Rows without their table lose their cells, and the words of two cells become one.
    if article.content.contains("<td") && fragment.select(&selector("td")?).next().is_none() {
        return Ok(None);
    }
    let mut links = Vec::new();
    let text = markdown::render(fragment.root_element(), &mut links, limits.max_text)?;
    Ok(Some((tidy(&text), links)))
}

fn job_postings(document: &Html, limits: &Limits, found: &mut Extracted) -> Result<String, Error> {
    let mut out = String::new();
    for script in document.select(&selector("script[type=\"application/ld+json\"]")?) {
        let Ok(value) = serde_json::from_str::<Value>(&script.text().collect::<String>()) else { continue };
        let mut pending = vec![&value];
        while let Some(value) = pending.pop() {
            match value {
                Value::Array(items) => pending.extend(items.iter().rev()),
                Value::Object(map) => {
                    let kinds = map.get("@type");
                    let posting = kinds.and_then(Value::as_str) == Some("JobPosting")
                        || kinds
                            .and_then(Value::as_array)
                            .is_some_and(|k| k.iter().any(|k| k == "JobPosting"));
                    if posting {
                        write_posting(value, &mut out, limits, found)?;
                    } else {
                        pending.extend(map.values());
                    }
                }
                _ => {}
            }
        }
        if out.len() > limits.max_text {
            return Err(Error::LimitExceeded("text"));
        }
    }
    Ok(out)
}

/// The strings at a path, going through arrays on the way.
fn strings<'v>(value: &'v Value, path: &[&str], out: &mut Vec<&'v str>) {
    match (value, path.split_first()) {
        (Value::Array(items), _) => items.iter().for_each(|i| strings(i, path, out)),
        (Value::String(s), None) => out.push(s),
        (Value::Object(map), Some((key, rest))) => {
            if let Some(next) = map.get(*key) {
                strings(next, rest, out);
            }
        }
        _ => {}
    }
}

fn write_posting(
    posting: &Value,
    out: &mut String,
    limits: &Limits,
    found: &mut Extracted,
) -> Result<(), Error> {
    let joined = |paths: &[&[&str]]| {
        let mut found = Vec::new();
        for path in paths {
            strings(posting, path, &mut found);
        }
        found.join(", ")
    };
    let location: &[&[&str]] = &[
        &["jobLocation", "address", "addressLocality"],
        &["jobLocation", "address", "addressRegion"],
        &["jobLocation", "address", "addressCountry"],
    ];
    let title = joined(&[&["title"]]);
    if !title.is_empty() {
        *out += &format!("# {title}\n");
    }
    for (label, value) in [
        ("Company", joined(&[&["hiringOrganization", "name"], &["hiringOrganization"]])),
        ("Location", joined(location)),
        ("Employment type", joined(&[&["employmentType"]])),
        ("Date posted", joined(&[&["datePosted"]])),
    ] {
        if !value.is_empty() {
            *out += &format!("{label}: {value}\n");
        }
    }
    let description = joined(&[&["description"]]);
    if description.matches('<').count() > MAX_TAGS {
        return Err(Error::LimitExceeded("HTML elements"));
    }
    // The description is HTML of its own, with its own places to hide text.
    let mut fragment = Html::parse_fragment(&description);
    remove_hidden(&mut fragment, found);
    let mut links = Vec::new();
    *out += "\n";
    *out += &markdown::render(fragment.root_element(), &mut links, limits.max_text)?;
    *out += "\n";
    Ok(())
}
