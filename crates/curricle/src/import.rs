//! Documents, pages and postings enter here.

use std::collections::BTreeSet;
use std::io::Read as _;
use std::path::Path;

use curricle_core::contacts::{self, Hit};
use curricle_core::document::{Extracted, NoteKind};
use curricle_core::model::{Application, Channel, Found, Post, Source, SourceKind, sha256};
use curricle_ingest::{Limits, web};
use curricle_text::{Lang, normalize};
use serde_json::{Value, json};

use crate::child;
use crate::folder::{self, Choice, Skipped};
use crate::out::{Exit, Failure, Out, Result};
use crate::workspace::Workspace;

/// A document that was read, before it enters the workspace.
struct Document {
    name: String,
    channel: Channel,
    bytes: Vec<u8>,
    extracted: Extracted,
    text: String,
    notes: Vec<String>,
    contacts: Vec<Hit>,
}

pub(crate) fn is_address(target: &str) -> bool {
    target.starts_with("https://") || target.starts_with("http://")
}

/// The bytes behind a file name, an address or `-`.
pub(crate) fn fetch(target: &str) -> Result<(String, Channel, Vec<u8>)> {
    let limits = Limits::default();
    if is_address(target) {
        let page = web::fetch(target, &limits).map_err(|e| {
            let hint = if e.code() == "network" {
                ". Without a connection, ask the person to save the page or to paste its text into a file"
            } else {
                ""
            };
            Failure::new(
                Exit::Input,
                if e.code() == "network" { "network_blocked" } else { e.code() },
                format!("{target}: {e}{hint}"),
            )
        })?;
        return Ok((page.url, Channel::Url, page.bytes));
    }
    let mut bytes = Vec::new();
    let room = limits.max_bytes as u64 + 1;
    if target == "-" {
        std::io::stdin().lock().take(room).read_to_end(&mut bytes)?;
        return Ok(("pasted text".into(), Channel::Relayed, bytes));
    }
    let path = Path::new(target);
    let refuse =
        |why: String| Failure::new(Exit::Input, "file_unreadable", format!("{}: {why}", named(target)));
    // Asked before opening: opening a pipe waits for a writer that may never come.
    let found = std::fs::metadata(path).map_err(|e| refuse(e.to_string()))?;
    if found.is_dir() {
        return Err(refuse("this is a folder: only `curricle ingest` reads the files in it".into()));
    }
    if !found.is_file() {
        return Err(refuse("this is not a file: a pipe or a device is not read".into()));
    }
    std::fs::File::open(path)
        .and_then(|file| file.take(room).read_to_end(&mut bytes))
        .map_err(|e| refuse(e.to_string()))?;
    let name = path.file_name().map_or_else(|| target.into(), |n| n.to_string_lossy());
    Ok((one_line(&name), Channel::File, bytes))
}

/// A name of a file is text from outside too: a line break in it would forge a line of the report.
fn one_line(name: &str) -> String {
    name.replace(char::is_control, " ")
}

/// A file in a message: its name often holds the email or the phone of the person.
fn named(target: &str) -> String {
    contacts::mask(&one_line(target))
}

fn read(target: &str) -> Result<Document> {
    let (name, channel, bytes) = fetch(target)?;
    let extracted = child::read(&name, &bytes)
        .map_err(|f| Failure { message: format!("{}: {}", named(target), f.message), ..f })?;
    let normal = normalize::normalize(&extracted.text);
    let scanned = extracted.notes.iter().any(|n| n.kind == NoteKind::ImageOnlyPage);
    if normal.text.trim().is_empty() {
        let (code, message) = if scanned {
            (
                "scanned_document",
                "the pages are images: ask the person for the original file, or to copy the text",
            )
        } else {
            ("empty_document", "there is no text in it")
        };
        return Err(Failure::new(Exit::Input, code, format!("{}: {message}", named(target))));
    }
    let mut notes: Vec<String> =
        extracted.notes.iter().take(20).map(|n| format!("{}: {}", kind_name(n.kind), n.detail)).collect();
    if !is_address(target) && std::fs::symlink_metadata(target).is_ok_and(|m| m.is_symlink()) {
        notes.push("symbolic link: the file that it points to was read".into());
    }
    if normal.report.suspicious() {
        notes.push(format!("invisible characters: {} removed", normal.report.removed));
    }
    if let Some(message) = &normal.report.hidden_message {
        notes.push(format!("hidden message in invisible characters: {message}"));
    }
    // Notes quote headers and hidden text, which often hold the address of the person.
    let mut notes: Vec<String> = notes.iter().map(|n| contacts::mask(n)).collect();
    let (contacts, left_out) = contacts::distinct(&normal.text);
    if left_out > 0 {
        notes.push(format!(
            "too many contacts: the first {} were kept and {left_out} more were left out",
            contacts.len()
        ));
    }
    Ok(Document { name, channel, bytes, extracted, text: normal.text, notes, contacts })
}

fn kind_name(kind: NoteKind) -> String {
    serde_json::to_value(kind).ok().and_then(|v| v.as_str().map(|s| s.replace('-', " "))).unwrap_or_default()
}

impl Document {
    /// The name of a file often holds the email or the phone of the person.
    fn shown_name(&self) -> String {
        contacts::mask(&self.name)
    }

    fn report(&self, id: Option<&str>) -> (String, Value) {
        let hints: Vec<_> = self.contacts.iter().map(|h| contacts::hint(h.field, &h.value)).collect();
        let name = self.shown_name();
        let mut text = format!(
            "{}{} ({} characters)",
            id.map(|i| format!("{i} ")).unwrap_or_default(),
            name,
            self.text.chars().count()
        );
        if !hints.is_empty() {
            text += &format!("\n  contacts, kept out of the agent's files: {}", hints.join(", "));
        }
        for note in &self.notes {
            text += &format!("\n  {note}");
        }
        let value = json!({ "id": id, "name": name, "format": self.extracted.format, "characters": self.text.chars().count(), "contacts": hints, "notes": self.notes });
        (text, value)
    }
}

/// `curricle ingest`.
pub(crate) fn ingest(
    open: impl FnOnce() -> Result<Workspace>,
    targets: &[String],
    choice: Choice<'_>,
    kind: SourceKind,
    pasted: bool,
    dry: bool,
    out: Out,
) -> Result {
    let (documents, skipped) = read_all(targets, choice)?;
    let mut texts = Vec::new();
    let mut values = Vec::new();
    if dry {
        for d in &documents {
            let (text, value) = d.report(None);
            texts.push(text);
            values.push(value);
        }
        texts.extend(skipped.iter().map(Skipped::line));
        texts.push("Nothing was stored.".into());
        let value = json!({ "dry_run": true, "documents": values, "skipped": skipped });
        return out.result(texts.join("\n"), &value);
    }
    let mut ws = open()?;
    let mut added = Vec::new();
    let mut known: BTreeSet<String> = ws.career.identity.found.iter().map(|f| f.value.clone()).collect();
    for d in documents {
        if let Some(old) = ws.career.sources.iter().find(|s| s.original == sha256(&d.bytes)) {
            texts.push(format!("{} is already here as {}", d.shown_name(), old.id));
            continue;
        }
        let id = ws.career.new_id("s");
        let (text, value) = d.report(Some(&id));
        texts.push(text);
        values.push(value);
        let original = ws.keep_original(&d.bytes)?;
        let hash = sha256(d.text.as_bytes());
        if kind != SourceKind::Voice {
            for hit in d.contacts {
                if known.insert(hit.value.clone()) {
                    let found = Found { field: hit.field, value: hit.value, source: id.clone() };
                    ws.career.identity.found.push(found);
                }
            }
        }
        ws.career.sources.push(Source {
            id: id.clone(),
            kind,
            name: d.name,
            format: d.extracted.format,
            channel: if pasted { Channel::Relayed } else { d.channel },
            original,
            text: hash.clone(),
            added: ws.now.clone(),
            lang: Lang::detect(&d.text).unwrap_or(ws.career.settings.language),
            extracted: false,
            notes: d.notes,
            question: None,
            corrects: None,
        });
        ws.texts.0.insert(hash, d.text);
        added.push(id);
    }
    if !added.is_empty() {
        ws.save("ingest", added)?;
    }
    texts.extend(skipped.iter().map(Skipped::line));
    if texts.is_empty() {
        texts.push("There is nothing to read there.".into());
    }
    out.result(texts.join("\n"), &json!({ "documents": values, "skipped": skipped }))
}

/// Read every target. A file named by the person must be readable; one found in a folder is skipped.
fn read_all(targets: &[String], choice: Choice<'_>) -> Result<(Vec<Document>, Vec<Skipped>)> {
    let (listed, mut skipped) = folder::expand(targets, choice)?;
    let mut documents = Vec::new();
    for item in listed {
        match read(&item.target) {
            Ok(document) => documents.push(document),
            Err(f) if item.in_folder && f.exit == Exit::Input => {
                skipped.push(Skipped::new(&item.target, &f.message));
            }
            Err(f) => return Err(f),
        }
    }
    Ok((documents, skipped))
}

/// `curricle ingest --done`.
pub(crate) fn done(mut ws: Workspace, out: Out) -> Result {
    ws.career.settings.sources_complete = true;
    ws.save("sources-complete", vec![])?;
    out.result("No more documents: the work goes on with what is here.", &json!({ "sources_complete": true }))
}

/// `curricle job add` and `curricle job general`.
pub(crate) fn job(
    mut ws: Workspace,
    target: Option<&str>,
    lang: Option<Lang>,
    name: Option<&str>,
    out: Out,
) -> Result {
    let document = target.map(read).transpose()?;
    let detected = document.as_ref().and_then(|d| Lang::detect(&d.text));
    let lang = lang.or(detected).unwrap_or(ws.career.settings.language);
    let post = match &document {
        None => None,
        Some(d) => {
            let hash = sha256(d.text.as_bytes());
            ws.texts.0.insert(hash.clone(), d.text.clone());
            let original = ws.keep_original(&d.bytes)?;
            Some(Post {
                name: d.name.clone(),
                channel: d.channel,
                original,
                text: hash,
                lang: detected.unwrap_or(lang),
                notes: d.notes.clone(),
            })
        }
    };
    let title = name.map(str::to_string).or_else(|| {
        document
            .as_ref()
            .and_then(|d| d.text.lines().find(|l| l.chars().any(char::is_alphanumeric)).map(str::to_string))
    });
    let id = ws.career.new_id("a");
    let slug = format!("{id}-{}", slug(title.as_deref().unwrap_or("general")));
    ws.career.applications.push(Application::new(&id, slug.trim_end_matches('-'), &ws.now, post, lang));
    ws.career.active = Some(id.clone());
    let notes = document
        .as_ref()
        .map(|d| d.report(None).0)
        .unwrap_or_else(|| "a general resume, without a posting".into());
    ws.save("job", vec![id.clone()])?;
    out.result(format!("{id}: {notes}"), &json!({ "application": id, "language": lang.code() }))
}

/// A folder name from a title: safe on every system, readable by a person.
fn slug(title: &str) -> String {
    let mut out = String::new();
    for word in ascii_words(title) {
        if out.len() + word.len() > 40 {
            break;
        }
        out += &format!("-{}", word.to_lowercase());
    }
    out.trim_start_matches('-').to_string()
}

/// The words of a text in plain ASCII, for names of files.
pub(crate) fn ascii_words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .map(|w| normalize::skeleton(w).chars().filter(char::is_ascii_alphanumeric).collect::<String>())
        .filter(|w| !w.is_empty())
        .collect()
}

/// `curricle normalize`: the text of a document as Curricle would store it.
pub(crate) fn normalized(target: &str, out: Out) -> Result {
    let d = read(target)?;
    for note in &d.notes {
        out.note(note);
    }
    out.result(&d.text, &json!({ "name": d.name, "text": d.text, "notes": d.notes }))
}
