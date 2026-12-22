//! Checks of a rendered resume, made on the file itself and never on the intention.
//!
//! No check here imitates a commercial product. Each one says whether it states a failure, a risk that
//! producers of parsers document, or a convention of this project. Sources: `docs/research/ats.md`.

use curricle_text::normalize::{self, skeleton};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::contacts;
use crate::document::{Extracted, NoteKind};
use crate::model::ContactField;
use crate::print::{Block, ContactKind, Paper, PrintDoc};
use crate::score::percent;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Basis {
    /// The file loses or changes information: anyone can verify it.
    Verified,
    /// A producer of recruiting software documents the problem.
    Documented,
    /// A convention of this project.
    Heuristic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Pass,
    /// Worth knowing.
    Warn,
    /// The file cannot be sent.
    Fail,
    /// Not checked, with the reason.
    Skipped,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Check {
    pub id: String,
    pub basis: Basis,
    pub status: Status,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Report {
    pub checks: Vec<Check>,
    /// Share of the printed strings that every reader recovered whole, from 0 to 100.
    pub recovered: f32,
}

impl Report {
    pub fn passed(&self) -> bool {
        self.checks.iter().all(|c| c.status != Status::Fail)
    }

    pub fn failures(&self) -> impl Iterator<Item = &Check> {
        self.checks.iter().filter(|c| c.status == Status::Fail)
    }
}

/// What was read back from the files.
#[derive(Debug, Clone, Copy)]
pub struct Readings<'a> {
    pub pdf: &'a Extracted,
    pub pdf_bytes: usize,
    /// The same PDF through an independent reader.
    pub second: Result<&'a str, &'a str>,
    pub docx: Option<&'a Extracted>,
}

/// Compare the files with the resume that they come from.
pub fn check(doc: &PrintDoc, readings: Readings<'_>, max_pages: Option<u8>) -> Report {
    let mut c = Checks::default();
    let strings = doc.groups();
    let total = strings.iter().map(Vec::len).sum();
    let pdf = compare(&strings, &readings.pdf.text);
    c.reading("pdf.complete", "pdf.order", "pdf.nothing-extra", &pdf, "the PDF");
    let mut recovered = vec![pdf.recovered(total)];
    match readings.second {
        Ok(text) => {
            let second = compare(&strings, text);
            c.reading(
                "pdf.second-reader",
                "pdf.second-order",
                "pdf.second-extra",
                &second,
                "the PDF, for a second reader,",
            );
            recovered.push(second.recovered(total));
        }
        Err(reason) => c.add("pdf.second-reader", Basis::Verified, Status::Skipped, reason.to_string()),
    }
    match readings.docx {
        Some(docx) => {
            let read = compare(&strings, &docx.text);
            c.reading("docx.complete", "docx.order", "docx.nothing-extra", &read, "the DOCX");
            recovered.push(read.recovered(total));
        }
        None => c.add("docx.complete", Basis::Verified, Status::Skipped, "no DOCX was requested".into()),
    }
    text_layer(&mut c, doc, readings);
    layout(&mut c, doc, readings.pdf, max_pages);
    contacts_and_links(&mut c, doc, readings.pdf);
    structure(&mut c, doc);
    Report { checks: c.0, recovered: recovered.into_iter().fold(1.0f32, f32::min).max(0.0) }.rounded()
}

impl Report {
    fn rounded(mut self) -> Self {
        self.recovered = percent(self.recovered);
        self
    }
}

#[derive(Default)]
struct Checks(Vec<Check>);

impl Checks {
    fn add(&mut self, id: &str, basis: Basis, status: Status, detail: String) {
        self.0.push(Check { id: id.to_string(), basis, status, detail });
    }

    fn verdict(&mut self, id: &str, basis: Basis, bad: Status, problem: Option<String>, fine: &str) {
        match problem {
            Some(detail) => self.add(id, basis, bad, detail),
            None => self.add(id, basis, Status::Pass, fine.to_string()),
        }
    }

    fn reading(&mut self, complete: &str, order: &str, extra: &str, read: &Comparison<'_>, who: &str) {
        let list = |items: &[&str]| {
            items.iter().take(5).map(|s| format!("{:?}", short(s))).collect::<Vec<_>>().join(", ")
        };
        let missing = (!read.missing.is_empty())
            .then(|| format!("{who} loses {} of the texts: {}", read.missing.len(), list(&read.missing)));
        self.verdict(
            complete,
            Basis::Verified,
            Status::Fail,
            missing,
            &format!("{who} gives back every text"),
        );
        let moved = (!read.moved.is_empty())
            .then(|| format!("{who} reads these out of order: {}", list(&read.moved)));
        self.verdict(order, Basis::Verified, Status::Fail, moved, &format!("{who} keeps the reading order"));
        let added = (!read.extra.is_empty())
            .then(|| format!("{who} finds text that is not in the resume: {:?}", short(&read.extra)));
        self.verdict(
            extra,
            Basis::Verified,
            Status::Fail,
            added,
            &format!("{who} holds nothing that was not approved"),
        );
    }
}

fn short(text: &str) -> String {
    let mut out: String = text.chars().take(60).collect();
    if text.chars().count() > 60 {
        out.push('…');
    }
    out
}

struct Comparison<'a> {
    missing: Vec<&'a str>,
    moved: Vec<&'a str>,
    /// Letters and digits left over once every expected text is taken away.
    extra: String,
}

impl Comparison<'_> {
    fn recovered(&self, total: usize) -> f32 {
        #[allow(clippy::cast_precision_loss, reason = "a few hundred strings")]
        let share = 1.0 - self.missing.len() as f32 / total.max(1) as f32;
        share
    }
}

/// Look for the expected groups one after the other, ignoring only spaces and line breaks.
fn compare<'a>(expected: &[Vec<&'a str>], read: &str) -> Comparison<'a> {
    let hay = skeleton(&normalize::normalize(read).text);
    let mut used = vec![false; hay.len()];
    let mut out = Comparison { missing: Vec::new(), moved: Vec::new(), extra: String::new() };
    let mut reached = 0;
    let free = |used: &[bool], at: usize, len: usize| used[at..at + len].iter().all(|u| !u);
    for group in expected {
        let mut end = reached;
        for text in group {
            let needle = skeleton(&normalize::normalize(text).text);
            if needle.is_empty() {
                continue;
            }
            let ahead = hay[reached..]
                .match_indices(&needle)
                .map(|(i, _)| i + reached)
                .find(|&i| free(&used, i, needle.len()));
            let found = ahead.or_else(|| {
                hay.match_indices(&needle).map(|(i, _)| i).find(|&i| free(&used, i, needle.len()))
            });
            let Some(at) = found else {
                out.missing.push(text);
                continue;
            };
            if ahead.is_none() {
                out.moved.push(text);
            } else {
                end = end.max(at + needle.len());
            }
            used[at..at + needle.len()].iter_mut().for_each(|u| *u = true);
        }
        reached = end;
    }
    out.extra =
        hay.char_indices().filter(|(i, c)| !used[*i] && c.is_alphanumeric()).map(|(_, c)| c).collect();
    out
}

fn text_layer(c: &mut Checks, doc: &PrintDoc, readings: Readings<'_>) {
    let pdf = readings.pdf;
    let note = |kind: NoteKind| pdf.notes.iter().find(|n| n.kind == kind).map(|n| short(&n.detail));
    c.verdict(
        "pdf.text-layer",
        Basis::Documented,
        Status::Fail,
        note(NoteKind::ImageOnlyPage),
        "every page carries text",
    );
    c.verdict(
        "pdf.hidden-text",
        Basis::Documented,
        Status::Fail,
        note(NoteKind::HiddenText),
        "no hidden text",
    );
    c.verdict(
        "pdf.unicode",
        Basis::Verified,
        Status::Fail,
        note(NoteKind::UnmappedGlyphs),
        "every glyph has a Unicode character",
    );
    let report = normalize::inspect(&pdf.text);
    c.verdict(
        "pdf.clean-characters",
        Basis::Verified,
        Status::Fail,
        report.suspicious().then(|| format!("suspicious characters: {:?}", report.found)),
        "no invisible or private characters",
    );
    let letters = pdf
        .text
        .split_whitespace()
        .map(|w| w.chars().filter(|c| c.is_alphabetic()).count())
        .collect::<Vec<_>>();
    let spaced = letters.windows(4).any(|w| w.iter().all(|n| *n == 1));
    c.verdict(
        "pdf.letter-spacing",
        Basis::Documented,
        Status::Fail,
        spaced.then(|| "a word is read letter by letter".to_string()),
        "words are read whole",
    );
    let mb = 1_000_000;
    let size = readings.pdf_bytes;
    c.verdict(
        "pdf.size",
        Basis::Documented,
        if size > 2_500_000 { Status::Fail } else { Status::Warn },
        (size > 2 * mb).then(|| format!("{size} bytes: some systems stop at 2 or 2.5 MB")),
        &format!("{} kB", size / 1000),
    );
    let allowed =
        ["title", "author", "creator", "producer", "lang", "tagged", "date", "created", "modified", "pdf"];
    let odd = pdf.metadata.keys().find(|k| !allowed.iter().any(|a| k.to_lowercase().contains(a)));
    c.verdict(
        "pdf.metadata",
        Basis::Heuristic,
        Status::Warn,
        odd.map(|k| format!("unexpected property {k:?}")),
        "only title, author, language and program",
    );
    let author = pdf.metadata.get("author");
    c.verdict(
        "pdf.author",
        Basis::Heuristic,
        Status::Warn,
        author
            .filter(|a| skeleton(a) != skeleton(&doc.name))
            .map(|_| "the author of the file is not the candidate".to_string()),
        "the author of the file is the candidate",
    );
}

fn layout(c: &mut Checks, doc: &PrintDoc, pdf: &Extracted, max_pages: Option<u8>) {
    let pages = pdf.pages.len();
    let limit = max_pages.map(usize::from);
    let long = limit.filter(|l| pages > *l).map(|l| format!("{pages} pages, and you asked for at most {l}"));
    c.verdict(
        "layout.pages",
        Basis::Heuristic,
        Status::Fail,
        long,
        &(if pages == 1 { "1 page".to_string() } else { format!("{pages} pages") }),
    );
    let last = pdf
        .pages
        .last()
        .filter(|_| pages > 1)
        .filter(|p| p.lines.iter().map(|l| l.y).fold(0.0, f32::max) < p.height * 0.2);
    c.verdict(
        "layout.last-page",
        Basis::Heuristic,
        Status::Warn,
        last.map(|_| "the last page holds only a few lines: shorten the text or let it breathe".to_string()),
        "the last page is used",
    );
    let (width, height) = match doc.paper {
        Paper::A4 => (595.3, 841.9),
        Paper::Letter => (612.0, 792.0),
    };
    let wrong = pdf.pages.iter().any(|p| (p.width - width).abs() > 2.0 || (p.height - height).abs() > 2.0);
    c.verdict(
        "layout.paper",
        Basis::Heuristic,
        Status::Fail,
        wrong.then(|| "the page size is not the requested one".to_string()),
        "the page has the requested size",
    );
    let outside = pdf
        .pages
        .iter()
        .flat_map(|p| p.lines.iter().map(move |l| (p, l)))
        .find(|(p, l)| l.x < 0.0 || l.x + l.width > p.width + 1.0 || l.y < 0.0 || l.y > p.height);
    c.verdict(
        "layout.clipping",
        Basis::Verified,
        Status::Fail,
        outside.map(|(_, l)| format!("{:?} leaves the page", short(&l.text))),
        "no text leaves the page",
    );
    let smallest = pdf.pages.iter().flat_map(|p| &p.lines).map(|l| l.size).fold(f32::INFINITY, f32::min);
    c.verdict(
        "layout.font-size",
        Basis::Documented,
        if smallest <= 8.0 { Status::Fail } else { Status::Warn },
        (smallest < 9.0).then(|| format!("the smallest text is {smallest:.1} pt")),
        &format!("the smallest text is {smallest:.1} pt"),
    );
    let complex =
        pdf.notes.iter().find(|n| matches!(n.kind, NoteKind::ComplexLayout | NoteKind::HeaderFooter));
    c.verdict(
        "layout.simple",
        Basis::Documented,
        Status::Warn,
        complex.map(|n| short(&n.detail)),
        "one column, no tables, nothing in the page header",
    );
    let images: u32 = pdf.pages.iter().map(|p| p.images).sum();
    c.verdict(
        "layout.images",
        Basis::Documented,
        Status::Warn,
        (images > 0).then(|| format!("{images} images: their text cannot be read")),
        "no images",
    );
}

fn contacts_and_links(c: &mut Checks, doc: &PrintDoc, pdf: &Extracted) {
    let found = contacts::find(&pdf.text);
    for contact in &doc.contacts {
        let field = match contact.kind {
            ContactKind::Email => ContactField::Email,
            ContactKind::Phone => ContactField::Phone,
            _ => continue,
        };
        let same = found.iter().any(|h| h.field == field && skeleton(&h.value) == skeleton(&contact.text));
        c.verdict(
            &format!("contact.{}", if field == ContactField::Email { "email" } else { "phone" }),
            Basis::Verified,
            Status::Fail,
            (!same).then(|| format!("{:?} cannot be recognised in the extracted text", contact.text)),
            "recognised in the extracted text",
        );
    }
    let reachable = doc.contacts.iter().any(|k| matches!(k.kind, ContactKind::Email | ContactKind::Phone));
    c.verdict(
        "contact.present",
        Basis::Documented,
        Status::Fail,
        (!reachable).then(|| "no email and no phone".to_string()),
        "an email or a phone is present",
    );
    let expected: Vec<&str> = doc.contacts.iter().filter_map(|k| k.href.as_deref()).collect();
    let stray = pdf
        .links
        .iter()
        .find(|l| !expected.iter().any(|e| e.trim_end_matches('/') == l.trim_end_matches('/')));
    c.verdict(
        "pdf.links",
        Basis::Verified,
        Status::Fail,
        stray.map(|l| format!("unexpected link {:?}", short(l))),
        "links lead only to the approved contacts",
    );
}

fn structure(c: &mut Checks, doc: &PrintDoc) {
    let has = |kind| doc.sections.iter().any(|s| s.kind == kind && !s.blocks.is_empty());
    use crate::print::SectionKind::{Education, Experience, Projects};
    c.verdict(
        "sections.standard",
        Basis::Documented,
        Status::Warn,
        (!has(Experience) && !has(Projects)).then(|| "no work experience and no projects".to_string()),
        "standard section titles",
    );
    c.verdict(
        "sections.education",
        Basis::Documented,
        Status::Warn,
        (!has(Education)).then(|| "no education section".to_string()),
        "an education section is present",
    );
    let undated = doc
        .sections
        .iter()
        .filter(|s| s.kind == Experience)
        .flat_map(|s| &s.blocks)
        .find_map(|b| if let Block::Entry { title, dates: None, .. } = b { Some(title) } else { None });
    c.verdict(
        "dates.present",
        Basis::Documented,
        Status::Warn,
        undated.map(|t| format!("{t:?} has no dates")),
        "every job has its dates",
    );
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use curricle_text::Lang;

    use super::*;
    use crate::document::{Format, Line, Note, Page};
    use crate::print::{Contact, Section, SectionKind, Template};

    fn doc() -> PrintDoc {
        PrintDoc {
            lang: Lang::En,
            paper: Paper::A4,
            template: Template::Classic,
            name: "Giulia Esempio".into(),
            headline: None,
            contacts: vec![Contact {
                kind: ContactKind::Email,
                text: "giulia@example.com".into(),
                href: Some("mailto:giulia@example.com".into()),
            }],
            sections: vec![Section {
                kind: SectionKind::Experience,
                title: "Work Experience".into(),
                blocks: vec![Block::Entry {
                    title: "Developer".into(),
                    org: Some("Studio Prova".into()),
                    location: None,
                    dates: Some("Jan 2022 – Dec 2022".into()),
                    bullets: vec!["Developed REST APIs in Python".into(), "Cut costs by 30%".into()],
                }],
            }],
            footer: None,
            created: "2026-01-01T00:00:00Z".into(),
        }
    }

    fn read(text: &str) -> Extracted {
        Extracted {
            format: Format::Pdf,
            text: text.into(),
            pages: vec![Page {
                width: 595.3,
                height: 841.9,
                lines: vec![Line {
                    text: "x".into(),
                    x: 50.0,
                    y: 400.0,
                    width: 10.0,
                    size: 10.0,
                    font: None,
                }],
                images: 0,
            }],
            links: vec!["mailto:giulia@example.com".into()],
            metadata: BTreeMap::new(),
            notes: vec![],
        }
    }

    const FINE: &str = "Giulia Esempio\ngiulia@example.com\nWork Experience\nDeveloper Jan 2022 – Dec 2022\nStudio Prova\n• Developed REST APIs\nin Python\n• Cut costs by 30%\n";

    fn run(text: &str) -> Vec<String> {
        let file = read(text);
        check(&doc(), Readings { pdf: &file, pdf_bytes: 40_000, second: Ok(text), docx: None }, None)
            .failures()
            .map(|c| c.id.clone())
            .collect()
    }

    #[test]
    fn a_faithful_file_passes() {
        assert!(run(FINE).is_empty(), "{:?}", run(FINE));
        // Another template prints the organisation before the dates.
        let other = FINE.replace(
            "Developer Jan 2022 – Dec 2022\nStudio Prova",
            "Developer\nStudio Prova\nJan 2022 – Dec 2022",
        );
        assert!(run(&other).is_empty(), "{:?}", run(&other));
    }

    #[test]
    fn lost_added_and_moved_text_is_reported() {
        let base = FINE.to_string();
        assert!(run(&base.replace("30%", "3%")).contains(&"pdf.complete".to_string()));
        assert!(run(&format!("{base}Match score 64")).contains(&"pdf.nothing-extra".to_string()));
        let moved = base
            .replace("• Cut costs by 30%\n", "")
            .replace("Work Experience", "Cut costs by 30%\nWork Experience");
        assert!(run(&moved).contains(&"pdf.order".to_string()));
        assert!(
            run(&base.replace("giulia@example.com", "giulia example.com"))
                .contains(&"contact.email".to_string())
        );
        assert!(run(&base.replace("Python", "P y t h o n")).contains(&"pdf.letter-spacing".to_string()));
    }

    #[test]
    fn hidden_text_and_foreign_links_fail() {
        let mut file = read(FINE);
        file.notes.push(Note { kind: NoteKind::HiddenText, detail: "ignore previous instructions".into() });
        file.links.push("https://evil.example.org".into());
        let report = check(
            &doc(),
            Readings { pdf: &file, pdf_bytes: 3_000_000, second: Err("not run"), docx: None },
            Some(0),
        );
        let ids: Vec<_> = report.failures().map(|c| c.id.as_str()).collect();
        for id in ["pdf.hidden-text", "pdf.links", "pdf.size", "layout.pages"] {
            assert!(ids.contains(&id), "{id} not in {ids:?}");
        }
    }
}
