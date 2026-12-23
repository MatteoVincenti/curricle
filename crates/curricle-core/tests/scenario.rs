//! The whole flow without any I/O: recorded answers of an agent and of a person, replayed against the engine.
//!
//! Every folder of `fixtures/scenarios` holds `scenario.json` and `steps.json`: a new scenario needs no code.

#![allow(clippy::unwrap_used, clippy::panic, reason = "test code")]

mod common;

use common::replay::{Run, scenarios};
use common::{NOW, TODAY};
use curricle_core::flow::{self, Step};
use curricle_core::model::*;
use curricle_core::resume::{self, Stage};
use curricle_core::tasks::{self, Context, TaskKind};

#[test]
fn every_scenario_reaches_done_and_says_what_it_should() {
    let mut names: Vec<String> = std::fs::read_dir(scenarios())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_dir())
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    names.sort();
    for name in names {
        let mut run = Run::open(name.leak());
        run.replay(|_| false);
        assert!(matches!(run.step(), Step::Done { .. }), "{}: not done", run.name);
        let resume = run.resume();
        for text in &run.scenario.present {
            assert!(resume.contains(text), "{}: {text:?} is missing: {resume}", run.name);
        }
        for text in &run.scenario.absent {
            assert!(!resume.contains(text), "{}: {text:?} reached the resume: {resume}", run.name);
        }
    }
}

#[test]
fn a_person_reaches_the_final_files() {
    let mut run = Run::started();
    run.replay(|_| false);
    let app = run.career.application().unwrap();
    let draft = flow::current_draft(app).unwrap();
    let doc = resume::assemble(&run.career, app, draft, TODAY, Stage::Final).unwrap();
    let text = doc.markdown();
    assert!(
        text.contains("Sviluppatrice backend con 9 anni di lavoro") || text.contains("con 8 anni di lavoro"),
        "{text}"
    );
    for wrong in ["40 servizi", "budget", "Terraform", "15 anni", "AWS"] {
        assert!(!text.contains(wrong), "{wrong} reached the resume");
    }
    assert!(text.contains("42 servizi"));
}

#[test]
fn an_answer_to_an_old_state_is_refused() {
    let mut run = Run::started();
    let Step::Task(kind) = run.step() else { panic!() };
    run.open_task(&kind);
    run.career.sources.remove(0);
    let answer = serde_json::json!({"facts": []});
    assert_eq!(run.submit(&answer).unwrap_err()[0].code, "stale_task");
    run.career.task = None;
    assert_eq!(run.submit(&answer).unwrap_err()[0].code, "duplicate_submit");
}

#[test]
fn unknown_fields_and_broken_json_are_refused_with_their_place() {
    let mut run = Run::started();
    let Step::Task(kind) = run.step() else { panic!() };
    run.open_task(&kind);
    let issues = run
        .submit(&serde_json::json!({"facts": [{"entry": "A", "kind": "work", "confidence": 1}]}))
        .unwrap_err();
    assert_eq!((issues[0].code.as_str(), issues[0].path.as_str()), ("schema_invalid", "facts[0].confidence"));
    let task = run.career.task.as_ref().unwrap();
    assert_eq!((task.malformed, task.refused), (1, 0));
    assert!(run.career.facts.is_empty(), "nothing enters the state");
}

#[test]
fn marked_items_cannot_be_approved_in_bulk() {
    let mut run = Run::started();
    run.replay(|next| next == "confirm-facts");
    let Step::Task(kind) = run.step() else { panic!() };
    run.open_task(&kind);
    let issues = run.submit(&serde_json::json!({"reply": "tutto ok", "approve_rest": true})).unwrap_err();
    assert_eq!(
        issues.iter().map(|i| (i.code.as_str(), i.path.as_str())).collect::<Vec<_>>(),
        [("needs_own_decision", "f5")]
    );
    let issues = run.submit(&serde_json::json!({"reply": "", "approve_rest": true, "decisions": [{"id": "f5", "verdict": "approve", "note": "sì"}]})).unwrap_err();
    assert_eq!(issues[0].code, "reply_missing");
}

#[test]
fn a_marked_entry_is_shown_with_its_reason_and_wants_its_own_answer() {
    let mut run = Run::started();
    run.replay(|next| next == "confirm-facts");
    let id = run.career.entries[0].id.clone();
    run.career.entries[0].attention = [Attention::Unfinished].into();
    let Step::Task(kind) = run.step() else { panic!() };
    run.open_task(&kind);
    let TaskKind::ConfirmFacts { items } = &kind else { panic!("{kind:?}") };
    assert!(items.contains(&id));
    let shown = curricle_core::view::show_facts(&run.career, items);
    assert!(shown.contains("⚠ **") && shown.contains("la riga non dice chiaramente"), "{shown}");
    let answer = serde_json::json!({
        "reply": "tutto ok", "approve_rest": true, "decisions": [{"id": "f5", "verdict": "approve", "note": "sì"}],
    });
    let issues = run.submit(&answer).unwrap_err();
    assert_eq!((issues[0].code.as_str(), issues[0].path.as_str()), ("needs_own_decision", id.as_str()));
}

#[test]
fn strict_mode_stops_the_agent_at_every_approval() {
    let mut run = Run::started();
    run.career.settings.strict = true;
    run.replay(|next| next == "confirm-facts");
    assert!(matches!(run.step(), Step::Wait { reason: "approve_in_terminal", .. }));
}

#[test]
fn the_audit_passes_and_every_line_leads_to_a_source() {
    let mut run = Run::started();
    run.replay(|_| false);
    let app = run.career.application().unwrap();
    let draft = flow::current_draft(app).unwrap();
    let audit = curricle_core::report::audit(&run.career, &run.texts, app, draft, TODAY);
    assert!(audit.passed, "{:#?}", audit.gates);
    assert!(audit.remarks.iter().any(|r| r.contains("protected")));
    for line in curricle_core::report::evidence(&run.career, app, draft, TODAY) {
        assert!(!line.facts.is_empty(), "{} has no source", line.text);
        for fact in line.facts {
            assert!(run.texts.0.values().any(|t| t.contains(&fact.quote)), "{}", fact.quote);
        }
    }
    let page = curricle_core::report::match_page(&run.career, app, Some(draft));
    assert!(page.contains("Non sono la probabilità") && page.contains("| r7 |"), "{page}");
}

#[test]
fn the_json_resume_holds_what_is_printed() {
    let mut run = Run::started();
    run.replay(|_| false);
    let app = run.career.application().unwrap();
    let json = curricle_core::jsonresume::export(&run.career, app, flow::current_draft(app).unwrap(), TODAY)
        .unwrap();
    assert_eq!(json["work"][0]["startDate"], "2021-03");
    assert_eq!(json["work"][0].get("endDate"), None);
    assert_eq!(json["education"][0]["endDate"], "2017");
    assert_eq!(json["projects"][0]["name"], "Orario Aperto");
    assert_eq!(json["languages"][1]["fluency"], "C1");
    assert!(!json.to_string().contains("Terraform"));
}

#[test]
fn in_strict_mode_only_a_terminal_approves() {
    let mut run = Run::started();
    run.replay(|next| next == "confirm-facts");
    run.career.settings.strict = true;
    let Step::Task(kind) = flow::pending(&run.career, TODAY) else { panic!() };
    run.open_task(&kind);
    let answer = serde_json::json!({"reply": "ok", "approve_rest": true, "decisions": [{"id": "f5", "verdict": "approve", "note": "sì"}]});
    assert_eq!(run.submit(&answer).unwrap_err()[0].code, "approve_in_terminal");
    let cx = Context { now: NOW.into(), today: TODAY, channel: Channel::Terminal };
    tasks::submit(&mut run.career, &mut run.texts, &answer.to_string(), &cx).unwrap();
}
