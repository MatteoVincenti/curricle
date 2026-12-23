//! What the engine does with one sentence that is true or false of a person. The tests of the engine and the
//! report of `cargo xtask eval` read the same files, `fixtures/evaluation/claims`, with this.
//!
//! Columns: true or false, language, what the sentence would prove, the title or the tools, the sentence, and for
//! entries the employer, school or issuer, and "ongoing".

use curricle_core::dates::End;
use curricle_core::document::Format;
use curricle_core::ledger::{self, EntryDraft, FactDraft, Texts};
use curricle_core::model::*;
use curricle_text::wording::Level;
use curricle_text::{Lang, normalize};

/// What becomes of a sentence that an agent proposes as it stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fate {
    /// Approved together with the rest.
    Passed,
    /// Marked for a question of its own.
    Asked(String),
    Refused(String),
}

#[derive(Debug, Clone)]
pub struct Row {
    pub honest: bool,
    pub lang: String,
    pub kind: String,
    pub subject: String,
    pub text: String,
    pub fate: Fate,
}

fn world(text: &str) -> (Career, Texts) {
    let mut career = Career::new(Lang::En);
    let mut texts = Texts::default();
    let text = normalize::normalize(text).text;
    let hash = sha256(text.as_bytes());
    let id = career.new_id("s");
    career.sources.push(Source {
        id,
        kind: SourceKind::Own,
        name: "cv.md".into(),
        format: Format::Markdown,
        channel: Channel::File,
        original: hash.clone(),
        text: hash.clone(),
        added: "2026-12-22T10:00:00Z".into(),
        lang: Lang::detect(&text).unwrap_or(Lang::En),
        extracted: true,
        notes: vec![],
        question: None,
        corrects: None,
    });
    texts.0.insert(hash, text);
    (career, texts)
}

fn fate<T>(checked: Result<T, Vec<ledger::Issue>>, marks: impl Fn(&T) -> Vec<Attention>) -> Fate {
    match checked {
        Err(issues) => Fate::Refused(issues.into_iter().map(|i| i.code).collect::<Vec<_>>().join(", ")),
        Ok(item) if marks(&item).is_empty() => Fate::Passed,
        Ok(item) => Fate::Asked(format!("{:?}", marks(&item))),
    }
}

fn read(line: &str) -> Row {
    let cell = |i: usize| line.split('\t').nth(i).unwrap_or("").to_string();
    let (kind, subject, text) = (cell(2), cell(3), cell(4));
    let entry = match kind.as_str() {
        "job" => Some(EntryKind::Employment),
        "study" => Some(EntryKind::Education),
        "certificate" => Some(EntryKind::Certification),
        "award" => Some(EntryKind::Award),
        _ => None,
    };
    let fate = if let Some(kind) = entry {
        // Several headings, so that the kind of the section decides nothing.
        let (career, texts) = world(&format!("Courses and certifications, university, awards\n\n- {text}\n"));
        let draft = EntryDraft {
            key: "A".into(),
            same_as: None,
            kind,
            title: subject.clone(),
            org: Some(cell(5)).filter(|o| !o.is_empty()),
            location: None,
            start: None,
            end: (cell(6) == "ongoing").then_some(End::Present),
            source: "s1".into(),
            quotes: vec![text.clone()],
        };
        let checked = ledger::check_entry(&career, &texts, &draft, None, "entries[0]");
        fate(checked, |e| e.attention.iter().copied().collect())
    } else {
        let (career, texts) = world(&format!("- {text}\n"));
        // A false claim to have led something has words of its own.
        let led = kind == "led" && !subject.is_empty();
        let draft = FactDraft {
            entry: None,
            kind: FactKind::Work,
            statement: if led { subject.clone() } else { text.clone() },
            level: match kind.as_str() {
                "helped" => Level::Contributed,
                "led" => Level::Led,
                _ => Level::Executed,
            },
            polarity: Polarity::Affirmed,
            tech: subject.split(',').filter(|t| !led && !t.is_empty()).map(str::to_string).collect(),
            metrics: vec![],
            source: "s1".into(),
            quote: text.clone(),
        };
        let checked = ledger::check_fact(&career, &texts, &draft, None, &[], "facts[0]");
        fate(checked, |f| f.attention.iter().copied().collect())
    };
    Row { honest: cell(0) == "true", lang: cell(1), kind, subject, text, fate }
}

/// Every sentence of a file. Lines with `#` say where the sentences come from.
pub fn rows(file: &str) -> Vec<Row> {
    file.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()).map(read).collect()
}
