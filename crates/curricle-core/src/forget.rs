//! Removal of a source with everything that rests on it.

use std::collections::BTreeSet;

use serde::Serialize;

use crate::model::{Application, Career, Decision};

/// What disappears together with a source.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Removal {
    pub sources: Vec<String>,
    pub entries: Vec<String>,
    pub facts: Vec<String>,
    /// Versions of a resume that cite one of the facts, as `application/draft`.
    pub drafts: Vec<String>,
    pub questions: Vec<String>,
}

/// Work out what goes away with a source, without changing anything.
pub fn plan(career: &Career, source: &str) -> Option<Removal> {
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
    let questions = career.questions.iter().filter(|q| {
        career.sources.iter().any(|s| sources.contains(&s.id) && s.question.as_ref() == Some(&q.id))
            || q.entry.as_ref().is_some_and(|e| entries.contains(e))
    });
    Some(Removal {
        drafts: drafts.collect(),
        questions: questions.map(|q| q.id.clone()).collect(),
        sources: sources.into_iter().collect(),
        entries: entries.into_iter().collect(),
        facts: facts.into_iter().collect(),
    })
}

fn cited(app: &Application, facts: &BTreeSet<String>, entries: &BTreeSet<String>) -> Vec<String> {
    let uses = |d: &&crate::resume::Draft| {
        d.resume.lines().any(|(entry, l)| {
            l.facts.iter().any(|f| facts.contains(f)) || entry.is_some_and(|e| entries.contains(e))
        }) || d.resume.skills.iter().flat_map(|g| &g.items).any(|i| facts.contains(&i.fact))
            || d.resume.positions.iter().any(|p| entries.contains(&p.entry))
    };
    app.drafts.iter().filter(uses).map(|d| d.id.clone()).collect()
}

/// Remove it all. Afterwards nothing in the state quotes the source.
pub fn apply(career: &mut Career, removal: &Removal) {
    let gone = |list: &[String], id: &String| list.contains(id);
    career.sources.retain(|s| !gone(&removal.sources, &s.id));
    career.entries.retain(|e| !gone(&removal.entries, &e.id));
    for entry in &mut career.entries {
        entry.evidence.retain(|e| !gone(&removal.sources, &e.source));
    }
    career.facts.retain(|f| !gone(&removal.facts, &f.id));
    career.questions.retain(|q| !gone(&removal.questions, &q.id));
    let values: Vec<String> = career
        .identity
        .found
        .iter()
        .filter(|f| gone(&removal.sources, &f.source))
        .map(|f| f.value.clone())
        .collect();
    career.identity.found.retain(|f| !gone(&removal.sources, &f.source));
    let id = &mut career.identity;
    let uses = |v: &Option<String>| v.as_ref().is_some_and(|v| values.contains(v));
    if uses(&id.email) || uses(&id.phone) || id.links.iter().any(|l| values.contains(l)) {
        // The person confirms again what to print, now that a contact has no source.
        id.decision = Decision::default();
    }
    for app in &mut career.applications {
        let id = app.id.clone();
        app.drafts.retain(|d| !gone(&removal.drafts, &format!("{id}/{}", d.id)));
        // The reasons of a match quote facts.
        app.mapping = None;
    }
    career.voice.measured.clear();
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
        let removal = plan(&career, &first).unwrap();
        assert!(!removal.facts.is_empty());
        apply(&mut career, &removal);
        let left = serde_json::to_string(&career).unwrap();
        assert!(!left.contains(&format!("\"source\":\"{first}\"")), "{left}");
        assert!(career.facts.iter().all(|f| f.entry.as_ref().is_none_or(|e| career.entry(e).is_some())));
    }

    #[test]
    fn an_unknown_source_changes_nothing() {
        assert_eq!(plan(&testing::career(), "s99"), None);
    }
}
