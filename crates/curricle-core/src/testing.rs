//! A small synthetic career shared by the tests of this crate.

use std::collections::{BTreeMap, BTreeSet};

use curricle_text::Lang;
use curricle_text::wording::Level;

use crate::dates::{End, YearMonth};
use crate::document::Format;
use crate::model::*;

pub(crate) const NOW: &str = "2026-12-22T10:00:00Z";
pub(crate) const TODAY: YearMonth = YearMonth { year: 2026, month: Some(12) };

pub(crate) fn approved(hash: &str) -> Decision {
    Decision { status: Status::Approved, approval: Some(approval(hash)) }
}

pub(crate) fn approval(hash: &str) -> Approval {
    Approval { hash: hash.into(), channel: Channel::Terminal, reply: "ok".into(), at: NOW.into() }
}

pub(crate) fn application(post_text: &str) -> Application {
    let post = Post {
        name: "post.txt".into(),
        channel: Channel::File,
        original: String::new(),
        text: post_text.into(),
        lang: Lang::En,
        notes: vec![],
    };
    Application::new("a1", "contoso", NOW, Some(post), Lang::En)
}

fn evidence(quote: &str) -> Evidence {
    Evidence {
        source: "s1".into(),
        text: "t1".into(),
        quote: quote.into(),
        start: 0,
        end: quote.len(),
        context: quote.into(),
    }
}

fn entry(id: &str, title: &str, org: &str, start: &str, end: End) -> Entry {
    let mut e = Entry {
        id: id.into(),
        kind: EntryKind::Employment,
        title: title.into(),
        org: Some(org.into()),
        location: Some("Milan".into()),
        start: YearMonth::try_from(start.to_string()).ok(),
        end: Some(end),
        lang: Lang::En,
        evidence: vec![evidence(title)],
        translations: BTreeMap::new(),
        attention: BTreeSet::new(),
        decision: Decision::default(),
    };
    e.decision = approved(&e.hash());
    e
}

fn fact(id: &str, entry: Option<&str>, kind: FactKind, statement: &str, level: Level, tech: &[&str]) -> Fact {
    let mut f = Fact {
        id: id.into(),
        entry: entry.map(Into::into),
        kind,
        statement: statement.into(),
        lang: Lang::En,
        level,
        polarity: Polarity::Affirmed,
        tech: tech.iter().map(|t| (*t).to_string()).collect(),
        metrics: vec![],
        evidence: evidence(statement),
        attention: BTreeSet::new(),
        decision: Decision::default(),
        settled: BTreeSet::new(),
    };
    f.decision = approved(&f.hash());
    f
}

/// Two positions, five approved facts, one confirmed identity.
pub(crate) fn career() -> Career {
    let mut c = Career::new(Lang::En);
    c.sources.push(Source {
        id: "s1".into(),
        kind: SourceKind::Own,
        name: "cv.md".into(),
        format: Format::Markdown,
        channel: Channel::File,
        original: "o1".into(),
        text: "t1".into(),
        added: NOW.into(),
        lang: Lang::En,
        extracted: true,
        notes: vec![],
        question: None,
        corrects: None,
    });
    c.entries = vec![
        entry(
            "e1",
            "Senior Developer",
            "Fabbrica Demo S.r.l.",
            "2023-01",
            End::On(YearMonth { year: 2024, month: Some(12) }),
        ),
        entry(
            "e2",
            "Developer",
            "Studio Prova",
            "2022-01",
            End::On(YearMonth { year: 2022, month: Some(12) }),
        ),
    ];
    c.facts = vec![
        fact(
            "f1",
            Some("e1"),
            FactKind::Work,
            "Led a team of 5 people moving 40 services to Kubernetes",
            Level::Led,
            &["Kubernetes"],
        ),
        fact(
            "f2",
            Some("e2"),
            FactKind::Work,
            "Developed REST APIs in Python for the booking platform",
            Level::Executed,
            &["REST", "Python"],
        ),
        fact("f3", Some("e1"), FactKind::Outcome, "Cut cloud costs by 30%", Level::Executed, &[]),
        fact("f4", None, FactKind::Language, "English C1", Level::Executed, &[]),
        fact(
            "f5",
            Some("e2"),
            FactKind::Work,
            "Helped the sales team with SQL reports",
            Level::Contributed,
            &["SQL"],
        ),
    ];
    c.identity.name = Some("Giulia Esempio".into());
    c.identity.email = Some("giulia@example.com".into());
    c.identity.links = vec!["https://example.com/giulia".into()];
    c.identity.decision = approved(&c.identity.hash());
    c.counters = [("s", 1), ("e", 2), ("f", 5)].map(|(k, v)| (k.to_string(), v)).into();
    c.settings.sources_complete = true;
    c
}
