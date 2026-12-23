//! Removal of a source, or of one approved fact, with everything that rests on it.

use std::collections::BTreeSet;

use serde::Serialize;

use crate::contacts;
use crate::ledger::{self, Texts};
use crate::model::{Application, Career, Decision, Effect, Status};

/// What disappears together with a source.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Removal {
    pub sources: Vec<String>,
    pub entries: Vec<String>,
    pub facts: Vec<String>,
    /// Versions of a resume that cite one of the facts, as `application/draft`.
    pub drafts: Vec<String>,
    pub questions: Vec<String>,
    /// The guide to the voice is written again, because its example can repeat a fact.
    pub voice: bool,
    /// Contacts that no other document has. Not serialised: agents see them masked.
    #[serde(skip)]
    pub contacts: Vec<String>,
}

/// Work out what goes away with a source, without changing anything.
pub fn plan(career: &Career, texts: &Texts, source: &str) -> Option<Removal> {
    career.source(source)?;
    let mut sources = BTreeSet::from([source.to_string()]);
    let mut entries = BTreeSet::new();
    let mut facts = BTreeSet::new();
    // Answers that correct a removed fact are about it, and fall with it.
    loop {
        let before = sources.len() + entries.len() + facts.len();
        entries.extend(
            career
                .entries
                .iter()
                .filter(|e| e.evidence.iter().all(|v| sources.contains(&v.source)))
                .map(|e| e.id.clone()),
        );
        let gone = |f: &&crate::model::Fact| {
            sources.contains(&f.evidence.source) || f.entry.as_ref().is_some_and(|e| entries.contains(e))
        };
        facts.extend(career.facts.iter().filter(gone).map(|f| f.id.clone()));
        let about = |id: &String| facts.contains(id) || entries.contains(id);
        sources.extend(
            career.sources.iter().filter(|s| s.corrects.as_ref().is_some_and(about)).map(|s| s.id.clone()),
        );
        if sources.len() + entries.len() + facts.len() == before {
            break;
        }
    }
    let drafts = career
        .applications
        .iter()
        .flat_map(|a| cited(a, &facts, &entries).into_iter().map(move |d| format!("{}/{d}", a.id)));
    // An open question about two versions of an entry quotes both.
    let quotes = |effect: &Effect| match effect {
        Effect::Version { options, .. } => {
            options.iter().flat_map(|o| &o.evidence).any(|e| sources.contains(&e.source))
        }
        _ => false,
    };
    let questions = career.questions.iter().filter(|q| {
        career.sources.iter().any(|s| sources.contains(&s.id) && s.question.as_ref() == Some(&q.id))
            || q.entry.as_ref().is_some_and(|e| entries.contains(e))
            || quotes(&q.effect)
    });
    let contacts = career
        .identity
        .found
        .iter()
        .filter(|f| sources.contains(&f.source) && elsewhere(career, texts, &sources, &f.value).is_none())
        .map(|f| f.value.clone())
        .collect();
    Some(Removal {
        drafts: drafts.collect(),
        questions: questions.map(|q| q.id.clone()).collect(),
        voice: career.voice.guide.is_some() && !facts.is_empty(),
        contacts,
        sources: sources.into_iter().collect(),
        entries: entries.into_iter().collect(),
        facts: facts.into_iter().collect(),
    })
}

/// Work out what goes away when the person takes back one approved fact.
pub fn take_back(career: &Career, fact: &str) -> Option<Removal> {
    career.fact(fact).filter(|f| f.approved())?;
    let facts = BTreeSet::from([fact.to_string()]);
    let drafts = career
        .applications
        .iter()
        .flat_map(|a| cited(a, &facts, &BTreeSet::new()).into_iter().map(move |d| format!("{}/{d}", a.id)));
    Some(Removal {
        drafts: drafts.collect(),
        voice: career.voice.guide.is_some(),
        facts: vec![fact.to_string()],
        ..Removal::default()
    })
}

/// Another document that has the same contact.
fn elsewhere(career: &Career, texts: &Texts, gone: &BTreeSet<String>, value: &str) -> Option<String> {
    let holds = |text: &str| contacts::find(text).iter().any(|hit| hit.value == value);
    career.sources.iter().find(|s| !gone.contains(&s.id) && holds(texts.get(&s.text))).map(|s| s.id.clone())
}

fn cited(app: &Application, facts: &BTreeSet<String>, entries: &BTreeSet<String>) -> Vec<String> {
    let uses = |d: &&crate::resume::Draft| {
        d.resume.cites(|f| facts.contains(f)) || d.resume.positions.iter().any(|p| entries.contains(&p.entry))
    };
    app.drafts.iter().filter(uses).map(|d| d.id.clone()).collect()
}

/// Remove it all. Afterwards nothing in the state quotes the source. A fact that is taken back while its source
/// stays is kept as refused, so that it does not return.
pub fn apply(career: &mut Career, texts: &Texts, removal: &Removal) {
    let gone = |list: &[String], id: &String| list.contains(id);
    career.sources.retain(|s| !gone(&removal.sources, &s.id));
    career.entries.retain(|e| !gone(&removal.entries, &e.id));
    for entry in &mut career.entries {
        entry.evidence.retain(|e| !gone(&removal.sources, &e.source));
    }
    let denied: Vec<String> = removal.facts.iter().flat_map(|no| ledger::denied_by(career, no)).collect();
    if removal.sources.is_empty() {
        for fact in career.facts.iter_mut().filter(|f| gone(&removal.facts, &f.id)) {
            fact.decision = Decision { status: Status::Rejected, approval: None };
        }
    } else {
        career.facts.retain(|f| !gone(&removal.facts, &f.id));
    }
    ledger::reopen_denied(career, denied);
    career.questions.retain(|q| !gone(&removal.questions, &q.id));
    let sources: BTreeSet<String> = removal.sources.iter().cloned().collect();
    let lost = |value: &String| removal.contacts.contains(value);
    let mut found = std::mem::take(&mut career.identity.found);
    found.retain(|f| !lost(&f.value));
    for contact in found.iter_mut().filter(|f| sources.contains(&f.source)) {
        contact.source = elsewhere(career, texts, &sources, &contact.value).unwrap_or_default();
    }
    let id = &mut career.identity;
    id.found = found;
    let chosen = id.hash();
    for field in [&mut id.name, &mut id.email, &mut id.phone, &mut id.location] {
        field.take_if(|value| lost(value));
    }
    id.links.retain(|l| !lost(l));
    if id.hash() != chosen {
        // The person confirms again what to print, now that a contact is gone.
        id.decision = Decision::default();
    }
    for app in &mut career.applications {
        let id = app.id.clone();
        app.drafts.retain(|d| !gone(&removal.drafts, &format!("{id}/{}", d.id)));
        // The reasons of a match quote facts.
        app.mapping = None;
    }
    career.voice.measured.clear();
    if removal.voice {
        career.voice.guide = None;
        career.voice.decision = Decision::default();
    }
    career.task = None;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing;

    #[test]
    fn nothing_that_rests_on_the_source_survives() {
        let mut career = testing::career();
        let first = career.sources[0].id.clone();
        let removal = plan(&career, &Texts::default(), &first).unwrap();
        assert!(!removal.facts.is_empty());
        apply(&mut career, &Texts::default(), &removal);
        let left = serde_json::to_string(&career).unwrap();
        assert!(!left.contains(&format!("\"source\":\"{first}\"")), "{left}");
        assert!(career.facts.iter().all(|f| f.entry.as_ref().is_none_or(|e| career.entry(e).is_some())));
    }

    #[test]
    fn a_contact_survives_only_if_another_document_has_it() {
        let mut career = testing::career();
        let mut other = career.sources[0].clone();
        (other.id, other.text) = ("s2".into(), "t2".into());
        career.sources.push(other);
        let texts = Texts(
            [("t1", "giulia@example.com +39 02 0000 0000"), ("t2", "write to giulia@example.com")]
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .into(),
        );
        for hit in contacts::find(texts.get("t1")) {
            let found = crate::model::Found { field: hit.field, value: hit.value, source: "s1".into() };
            career.identity.found.push(found);
        }
        let phone = career.identity.found[1].value.clone();
        career.identity.email = Some("giulia@example.com".into());
        career.identity.phone = Some(phone.clone());
        let removal = plan(&career, &texts, "s1").unwrap();
        assert_eq!(removal.contacts, [phone]);
        assert!(!serde_json::to_string(&removal).unwrap().contains("0000"), "agents read this");
        apply(&mut career, &texts, &removal);
        assert_eq!(career.identity.email.as_deref(), Some("giulia@example.com"));
        assert_eq!((career.identity.phone, career.identity.found[0].source.as_str()), (None, "s2"));
        assert_eq!(career.identity.decision, Decision::default());
    }

    #[test]
    fn an_unknown_source_changes_nothing() {
        assert_eq!(plan(&testing::career(), &Texts::default(), "s99"), None);
    }
}
