//! What must hold for any answer, any mapping and any text, tried on generated ones.

#![allow(clippy::unwrap_used, clippy::panic, reason = "test code")]

mod common;

use common::replay::{Run, scenarios};
use common::{TODAY, World};
use curricle_core::flow::{self, Step};
use curricle_core::job::{Category, Mapping, Match, Necessity, Profile, Requirement, State};
use curricle_core::ledger;
use curricle_core::model::{Career, hash_of};
use curricle_core::resume::{self, Stage};
use curricle_core::score::{self, Score};
use curricle_core::tasks;
use proptest::prelude::*;
use serde_json::{Value, json};

/// Visit every value of a JSON tree and change the one that `pick` falls on.
fn mutate(value: &mut Value, pick: &mut usize, how: u8) {
    if *pick == 0 {
        *value = match (how % 6, value.take()) {
            (0, _) => Value::Null,
            (1, Value::String(s)) => json!(format!("{s} 999% with Terraform")),
            (1, Value::Number(_)) => json!(u32::MAX),
            (1, Value::Bool(b)) => json!(!b),
            (2, Value::String(_)) => json!("f99"),
            (2, Value::Array(mut a)) => {
                a.extend(a.clone());
                Value::Array(a)
            }
            (3, Value::Array(mut a)) => {
                a.pop();
                Value::Array(a)
            }
            (3, Value::String(_)) => json!(""),
            (4, Value::Object(mut o)) => {
                o.insert("surprise".into(), json!(1));
                Value::Object(o)
            }
            (4, Value::String(_)) => json!("\u{0430}\u{200B}\u{202E} {{years:e9}} [f1]"),
            (5, Value::Object(mut o)) => {
                let first = o.keys().next().cloned();
                first.map(|k| o.remove(&k));
                Value::Object(o)
            }
            (_, other) => json!([other]),
        };
        *pick = usize::MAX;
        return;
    }
    *pick -= 1;
    match value {
        Value::Array(a) => a.iter_mut().for_each(|v| mutate(v, pick, how)),
        Value::Object(o) => o.values_mut().for_each(|v| mutate(v, pick, how)),
        _ => {}
    }
}

fn size(value: &Value) -> usize {
    1 + match value {
        Value::Array(a) => a.iter().map(size).sum(),
        Value::Object(o) => o.values().map(size).sum(),
        _ => 0,
    }
}

/// The state without what a refused answer is allowed to write.
fn but_the_counter(career: &Career) -> Value {
    let mut career = career.clone();
    if let Some(task) = &mut career.task {
        task.refused = 0;
        task.malformed = 0;
        task.issues = vec![];
    }
    serde_json::to_value(career).unwrap()
}

fn in_range(score: &Score) {
    for range in [score.alignment, score.mandatory].into_iter().flatten() {
        assert!(0.0 <= range.low && range.low <= range.high && range.high <= 100.0, "{range:?}");
    }
    for share in [score.evidence_coverage, score.evidence_confidence].into_iter().flatten() {
        assert!((0.0..=100.0).contains(&share), "{share}");
    }
}

fn sound(run: &mut Run) {
    assert!(ledger::integrity(&run.career, &run.texts).is_empty());
    let _ = run.step();
    let _ = flow::pending(&run.career, TODAY);
    if let Some(app) = run.career.application()
        && let (Some(profile), Some(mapping)) = (&app.profile, &app.mapping)
    {
        in_range(&score::score(&run.career, profile, mapping));
    }
}

/// Replay a scenario, and before each recorded answer try a damaged one.
fn walk(name: &'static str, damage: &[(usize, u8)]) {
    let mut run = Run::open(name);
    let steps: Vec<Value> =
        serde_json::from_str(&std::fs::read_to_string(scenarios().join(name).join("steps.json")).unwrap())
            .unwrap();
    let mut damage = damage.iter().cycle();
    for recorded in &steps {
        let step = run.step();
        if let Some(answer) = recorded.get("answer") {
            let Step::Task(kind) = step else { panic!("{name}: {step:?}") };
            run.open_task(&kind);
            let &(at, how) = damage.next().unwrap();
            let mut bad = answer.clone();
            let mut pick = at % size(&bad);
            mutate(&mut bad, &mut pick, how);
            let (career, texts) = (run.career.clone(), run.texts.clone());
            match run.submit(&bad) {
                Err(issues) => {
                    assert!(!issues.is_empty());
                    assert_eq!(but_the_counter(&run.career), but_the_counter(&career), "{name}: {bad}");
                    assert_eq!(run.texts.0, texts.0);
                }
                // Another valid answer: what follows from it must hold together too.
                Ok(_) => sound(&mut run),
            }
            run.career = career;
            run.texts = texts;
            if let Err(issues) = run.submit(answer) {
                panic!("{name}: {issues:#?}");
            }
            sound(&mut run);
        } else if let Some(argv) = recorded.get("run") {
            let argv: Vec<&str> = argv.as_array().unwrap().iter().map(|a| a.as_str().unwrap()).collect();
            run.command(&argv);
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 4, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn damaged_answers_never_panic_and_change_nothing_when_refused(
        damage in prop::collection::vec((0usize..400, 0u8..6), 8..40),
        which in 0usize..4,
    ) {
        walk(["backend-it", "changer-it", "consultant-en", "manager-en"][which], &damage);
    }
}

const STATES: [State; 6] =
    [State::Confirmed, State::Partial, State::Transferable, State::Clarify, State::Unknown, State::Gap];

fn scored(rows: &[(usize, usize, bool, bool)]) -> Score {
    let necessities = [Necessity::Must, Necessity::Nice, Necessity::Implied];
    let requirements = rows
        .iter()
        .enumerate()
        .map(|(i, (necessity, _, soft, protected))| Requirement {
            id: format!("r{i}"),
            text: String::new(),
            quote: String::new(),
            start: 0,
            end: 0,
            category: if *soft { Category::Soft } else { Category::Technical },
            necessity: necessities[*necessity],
            protected: *protected,
            waived: None,
        })
        .collect();
    let matches = rows
        .iter()
        .enumerate()
        .map(|(i, (_, state, ..))| Match {
            requirement: format!("r{i}"),
            state: STATES[*state],
            facts: vec![],
            reason: String::new(),
        })
        .collect();
    let profile = Profile {
        title: String::new(),
        org: None,
        location: None,
        arrangement: None,
        contract: None,
        seniority: None,
        compensation: None,
        instructions: vec![],
        doubts: vec![],
        requirements,
        uncovered: vec![],
    };
    let mapping = Mapping { input: String::new(), matches };
    score::score(&Career::new(curricle_text::Lang::En), &profile, &mapping)
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn scores_stay_in_range_and_an_unknown_never_lowers_the_best_case(
        rows in prop::collection::vec((0usize..3, 0usize..6, any::<bool>(), any::<bool>()), 0..12),
        at in any::<prop::sample::Index>(),
    ) {
        let before = scored(&rows);
        in_range(&before);
        if !rows.is_empty() {
            let mut open = rows.clone();
            open[at.index(rows.len())].1 = 4;
            let after = scored(&open);
            in_range(&after);
            if let (Some(before), Some(after)) = (before.alignment, after.alignment) {
                prop_assert!(after.high >= before.high && after.low <= before.low);
            }
        }
    }

    #[test]
    fn any_printed_character_that_changes_voids_the_approval(at in any::<prop::sample::Index>()) {
        let w = World::english();
        let mut draft = w.resume_with("e1", "Cut cloud costs by 30% on the booking platform", &["f2"]);
        draft.summary = Some(common::line("Developer who cut cloud costs", &["f2"]));
        let resume = w.check(&draft).unwrap();
        let app = w.app();
        let printed = |career: &Career, resume: &resume::Resume| {
            let draft = w.draft_of(resume.clone());
            resume::assemble(career, &app, &draft, TODAY, Stage::Preview).unwrap()
        };
        let doc = printed(&w.career, &resume);

        // A character of a line.
        let mut edited = resume.clone();
        let line = &mut edited.positions[0].lines[0];
        let position = at.index(line.text.chars().count());
        line.text = line.text.chars().enumerate().map(|(i, c)| if i == position { '#' } else { c }).collect();
        let hash = resume::line_hash(&w.career, app.lang, &resume.positions[0].lines[0]);
        prop_assert_ne!(hash, resume::line_hash(&w.career, app.lang, line));
        prop_assert_ne!(resume.hash(), edited.hash());
        // On the page too, with an edit that the checks still accept.
        let mut dotted = resume.clone();
        dotted.positions[0].lines[0].text.push('.');
        prop_assert_ne!(hash_of(&doc), hash_of(&printed(&w.career, &dotted)));

        // A character of the name of the employer, of the title or of the person.
        let mut career = w.career.clone();
        let entry = &mut career.entries[0];
        entry.title.insert(entry.title.len(), '.');
        prop_assert!(!entry.approved());
        let mut career = w.career.clone();
        let org = career.entries[0].org.as_mut().unwrap();
        let cut = org.char_indices().nth(at.index(org.chars().count())).unwrap().0;
        org.insert(cut, 'x');
        prop_assert!(!career.entries[0].approved());
        // Approved again with the new name, the page differs, so the approval of the old page does not reach it.
        career.entries[0].decision = common::approved(&career.entries[0].hash());
        prop_assert_ne!(hash_of(&doc), hash_of(&printed(&career, &resume)));
        let mut career = w.career.clone();
        career.identity.name = Some("Giulia Esempi".into());
        prop_assert!(!career.identity.approved());
    }

    #[test]
    fn any_text_can_be_checked_without_a_panic(statement in "\\PC{0,80}", quote in "\\PC{0,40}") {
        let w = World::english();
        let _ = w.try_fact(&w.draft(&statement, &quote, curricle_text::wording::Level::Executed));
        let _ = w.try_fact(&w.draft(&statement, "Cut cloud costs", curricle_text::wording::Level::Executed));
        let _ = w.check(&w.resume_with("e1", &statement, &["f2"]));
        let _ = tasks::input_hash(&w.career, &tasks::TaskKind::Compose);
    }
}
