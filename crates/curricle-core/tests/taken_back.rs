//! What the person refused or corrected does not come back. A reader who played the candidate found these.

#![allow(clippy::unwrap_used, clippy::panic, reason = "test code")]

mod common;

use common::{TODAY, World, approved};
use curricle_core::flow::{self, Step};
use curricle_core::forget;
use curricle_core::job::{
    self, Category, Mapping, MappingDraft, Match, Necessity, Profile, Requirement, State,
};
use curricle_core::ledger::{self, Issue};
use curricle_core::model::*;
use curricle_core::resume::{Line, Omitted, PositionDraft, ResumeDraft, SkillGroup, SkillItem, seen_hash};
use curricle_core::score;
use curricle_core::tasks::{ATTEMPTS, TaskKind};
use curricle_core::view;
use curricle_text::Lang;
use curricle_text::wording::Level;
use serde_json::json;

fn codes<T>(result: Result<T, Vec<Issue>>) -> Vec<String> {
    result.err().unwrap_or_default().into_iter().map(|i| i.code).collect()
}

fn skill(w: &World, term: &str, fact: &str) -> ResumeDraft {
    let items = vec![SkillItem { term: term.into(), fact: fact.into() }];
    ResumeDraft { skills: vec![SkillGroup { label: "Tools".into(), items }], ..w.empty_resume() }
}

const LETTER: &str = "Kitchen porter, Demo Bistro\n\
- My colleague Devon Pike set up our Fourth inventory software, and Tamsin counts stock on Fridays.\n";

/// `f1` is approved, `f2` was refused: both stand in the sentence about Devon.
fn kitchen() -> World {
    let mut w = World::of(LETTER);
    w.position("e1", "Kitchen porter", "Demo Bistro", None);
    w.fact_in("e1", "Counts stock on Fridays", "Tamsin counts stock on Fridays", Level::Executed);
    w.fact_in("e1", "Set up the Fourth inventory software", "set up our Fourth inventory", Level::Executed);
    w.career.facts[1].decision = Decision { status: Status::Rejected, approval: None };
    w
}

#[test]
fn a_passage_that_tells_of_a_colleague_lends_no_name() {
    let mut w = kitchen();
    assert!(w.career.facts[0].attention.contains(&Attention::Unusual));
    assert!(codes(w.check(&skill(&w, "Fourth", "f1"))).contains(&"skill_not_in_fact".to_string()));
    assert!(codes(w.check(&skill(&w, "stock", "f1"))).is_empty());
    // In a plain passage the words around the statement are of the person too.
    w = World::of("Kitchen porter, Demo Bistro\n- Counted stock on Fridays with Fourth.\n");
    w.position("e1", "Kitchen porter", "Demo Bistro", None);
    w.fact_in("e1", "Counted stock", "Counted stock on Fridays with Fourth", Level::Executed);
    assert_eq!(codes(w.check(&skill(&w, "Fourth", "f1"))), [""; 0], "{:?}", w.career.facts[0]);
}

#[test]
fn a_letter_about_the_person_is_asked_for_the_reason_that_holds() {
    let mut w = World::of("Dispatcher, Demo Haulage\n- He covered the dispatch desk alone in December\n");
    w.position("e1", "Dispatcher", "Demo Haulage", None);
    w.fact_in("e1", "Covered the dispatch desk alone", "He covered the dispatch desk", Level::Executed);
    let why = &w.career.facts[0].attention;
    assert!(why.contains(&Attention::MixedResponsibility) && !why.contains(&Attention::Hedge), "{why:?}");
}

#[test]
fn a_figure_of_a_colleague_supports_no_line() {
    let mut w = World::of(
        "Cook, Demo Bistro\n- My colleague cut waste by 35%, and I cleaned the ovens every night.\n",
    );
    w.position("e1", "Cook", "Demo Bistro", None);
    w.fact_in("e1", "Cleaned the ovens every night", "I cleaned the ovens every night", Level::Executed);
    let under = |text: &str| codes(w.check(&w.resume_with("e1", text, &["f1"])));
    assert!(under("Cleaned the ovens every night").is_empty());
    assert_eq!(under("Cleaned the ovens, with 35% less waste"), ["number_not_in_facts"]);
}

#[test]
fn a_refused_claim_does_not_return_behind_another_fact() {
    let mut w = kitchen();
    let under = |w: &World, text: &str, facts: &[&str]| codes(w.check(&w.resume_with("e1", text, facts)));
    let claim = "Set up the inventory software";
    assert_eq!(under(&w, claim, &["f1"]), ["refused_by_the_person"]);
    assert!(under(&w, "Counts stock on Fridays", &["f1"]).is_empty());
    // The person confirmed the same thing from another passage: that fact speaks for the line.
    w.career.facts[0].statement = "Set up the inventory software".into();
    w.career.facts[0].decision = approved(&w.career.facts[0].hash());
    assert!(under(&w, claim, &["f1"]).is_empty());
}

#[test]
fn a_refused_claim_does_not_return_inside_a_longer_line() {
    let w = kitchen();
    let check = |text: &str| w.check(&w.resume_with("e1", text, &["f1"]));
    for text in [
        "Counts stock on Fridays and set up the inventory software",
        "Counts stock on Fridays; set up the inventory software",
        "Set up the software for the inventory, counts stock on Fridays and closes the kitchen",
    ] {
        assert!(codes(check(text)).contains(&"refused_by_the_person".to_string()), "{text}");
    }
    // Close to it, and not the same: a question with the refused words in view.
    let resume = check("Counts stock on Fridays with the inventory software").unwrap();
    let draft = w.draft_of(resume);
    let open = curricle_core::resume::open_lines(&w.career, &w.app(), &draft.resume);
    assert_eq!(open.len(), 1);
    let page = view::show_draft(&w.career, &w.app(), &draft, "", None, TODAY);
    assert!(
        page.contains("close to something you said no to: «Set up the Fourth inventory software»"),
        "{page}"
    );
    let honest = check("Counts the stock every Friday").unwrap();
    assert_eq!(curricle_core::resume::open_lines(&w.career, &w.app(), &honest), Vec::<&Line>::new());
}

#[test]
fn an_honest_line_is_not_stopped_by_a_refusal_that_shares_a_word() {
    // What the document says, what was approved, what was refused, the line, and what happens to it.
    for (passage, yes, no, line, wanted) in [
        (
            "Counted stock and trained two porters",
            "Counted stock",
            "Set up the inventory software and trained two porters",
            "Trained two porters",
            "refused",
        ),
        (
            "Ran the stock room of the shop",
            "Ran the stock room",
            "Managed stock and orders for the shop",
            "Managed the stock room",
            "free",
        ),
        ("Ran the bar", "Ran the bar", "Managed stock", "Managed the bar", "free"),
        (
            "Cooked lunch for 80 pupils and cleaned the kitchen",
            "Cooked lunch for 80 pupils",
            "Managed the kitchen",
            "Cooked lunch for 80 pupils and cleaned the kitchen",
            "free",
        ),
        (
            "Served guests in the dining room and at the counter",
            "Served guests in the dining room",
            "Served 200 guests a day at the counter",
            "Served guests in the dining room and the garden, at the counter and outside",
            "asked",
        ),
        (
            "Served at the counter",
            "Served",
            "Worked as a kitchen porter at night",
            "Served as a kitchen porter",
            "free",
        ),
        (
            "Served at the counter",
            "Served",
            "Served 200 guests a day at the counter",
            "Served 200 guests a day at the counter",
            "refused",
        ),
        (
            "Worked at the counter serving customers",
            "Worked at the counter",
            "Served 200 customers a day",
            "Worked at the counter serving customers",
            "asked",
        ),
        (
            "Cooked lunch for 80 pupils and cleaned the ovens",
            "Cooked lunch for 80 pupils",
            "Managed the ovens",
            "Cooked lunch for 80 pupils and cleaned the ovens",
            "free",
        ),
        (
            "Handled orders and suppliers",
            "Handled orders",
            "Negotiated prices and contracts with suppliers of the region",
            "Handled orders and suppliers",
            "free",
        ),
        (
            "Ran the counter, the orders, the shop windows, the deliveries and the accounts",
            "Ran the counter",
            "Managed stock and orders for the shop",
            "Ran the counter, orders, shop windows, deliveries and accounts",
            "free",
        ),
        (
            "Used the inventory software that Devon set up",
            "Used the inventory software that Devon set up",
            "Set up the inventory software",
            "Set up the inventory software",
            "asked",
        ),
        (
            "Used the inventory software that Devon set up",
            "Used the inventory software that Devon set up",
            "Set up the inventory software",
            "Used the inventory software that Devon set up",
            "free",
        ),
        (
            "Typed the minutes while the manager ran the safety meetings",
            "Typed the minutes while the manager ran the safety meetings",
            "Ran the safety meetings",
            "Ran the safety meetings",
            "asked",
        ),
        (
            "Managed the counter with Devon",
            "Managed the counter with Devon",
            "Managed 9 counters",
            "Managed the counter",
            "free",
        ),
        (
            "Handled orders and budgets",
            "Handled orders",
            "Managed budgets",
            "Handled orders and budgets",
            "asked",
        ),
    ] {
        let mut w = World::of(&format!("Kitchen porter, Demo Bistro\n- {passage}\n- {no}\n"));
        w.position("e1", "Kitchen porter", "Demo Bistro", None);
        w.fact_in("e1", yes, passage, Level::Executed);
        let mut refused = w.draft(no, no, Level::Led);
        if w.try_fact(&refused).is_err() {
            refused.level = Level::Executed;
        }
        w.keep(&refused, Some("e1"));
        w.career.facts[1].decision = Decision { status: Status::Rejected, approval: None };
        let found = match w.check(&w.resume_with("e1", line, &["f1"])) {
            Err(issues) if issues.iter().any(|i| i.code == "refused_by_the_person") => "refused",
            Err(issues) => panic!("{line}: {issues:?}"),
            Ok(resume) => {
                let page = view::show_draft(&w.career, &w.app(), &w.draft_of(resume), "", None, TODAY);
                if page.contains("something you said no to") { "asked" } else { "free" }
            }
        };
        assert_eq!(found, wanted, "{line} | {no}");
    }
}

#[test]
fn a_line_close_to_a_refusal_needs_one_yes() {
    let mut w = kitchen();
    let resume = w
        .check(&w.resume_with("e1", "Counts stock on Fridays with the inventory software", &["f1"]))
        .unwrap();
    put(&mut w, resume);
    w.open(TaskKind::ConfirmDraft);
    assert_eq!(codes(w.submit(&json!({"reply": "ok", "approve_rest": true}))), ["needs_own_decision"]);
    let yes = json!({"reply": "ok", "approve_rest": true, "decisions": [{"id": "L1", "verdict": "approve", "note": "yes, I counted with it"}]});
    assert_eq!(w.submit(&yes).unwrap(), "text approved");
    let app = w.career.application().unwrap();
    assert!(curricle_core::resume::open_lines(&w.career, app, &app.drafts[0].resume).is_empty());
}

#[test]
fn a_refusal_and_the_denial_of_the_same_work_are_two_things() {
    let mut w = World::of("Clerk, Demo Shop\n- I did not write the monthly stock reports\n");
    w.position("e1", "Clerk", "Demo Shop", None);
    let mut no = w.draft("Did not write the monthly stock reports", "I did not write", Level::Executed);
    no.polarity = Polarity::Negated;
    w.keep(&no, Some("e1"));
    w.career.facts[0].decision = Decision { status: Status::Rejected, approval: None };
    let mut again = w.career.facts[0].clone();
    assert!(ledger::refused_before(&w.career, &again).is_some());
    again.polarity = Polarity::Affirmed;
    assert!(ledger::refused_before(&w.career, &again).is_none());
}

#[test]
fn a_claim_that_the_person_corrected_does_not_return() {
    let mut w =
        World::of("Porter, Demo Bistro\n- Set up the inventory software\n- Counted stock on Fridays\n");
    w.position("e1", "Porter", "Demo Bistro", None);
    w.fact_in("e1", "Counted stock on Fridays", "Counted stock on Fridays", Level::Executed);
    w.fact_in("e1", "Set up the inventory software", "Set up the inventory software", Level::Executed);
    w.career.facts[1].decision = Decision::default();
    w.open(TaskKind::ConfirmFacts { items: vec!["f2".into()] });
    let words = "no, Devon set it up, I only used it";
    w.submit(&json!({"reply": words, "decisions": [{"id": "f2", "verdict": "edit", "note": words}]}))
        .unwrap();
    assert_eq!(status(&w, "f2"), Status::Superseded);
    let under = |w: &World, text: &str, fact: &str| codes(w.check(&w.resume_with("e1", text, &[fact])));
    assert_eq!(under(&w, "Set up the inventory software", "f1"), ["refused_by_the_person"]);
    // The corrected fact shares most words with the old one, and not the one that was wrong.
    w.fact_in("e1", "Used the inventory software", "the inventory software", Level::Executed);
    assert!(under(&w, "Used the inventory software", "f3").is_empty());
    assert_eq!(under(&w, "Set up the inventory software", "f3"), ["refused_by_the_person"]);
}

#[test]
fn a_denial_taken_back_forbids_nothing() {
    let mut w = World::of(
        "Clerk, Demo Shop\n- Prepared the reports for the month\n- I did not write the monthly stock reports\n",
    );
    w.position("e1", "Clerk", "Demo Shop", None);
    w.fact_in("e1", "Prepared the reports for the month", "Prepared the reports", Level::Executed);
    let mut no = w.draft("Did not write the monthly stock reports", "I did not write", Level::Executed);
    no.polarity = Polarity::Negated;
    w.keep(&no, Some("e1"));
    let line = |w: &World| codes(w.check(&w.resume_with("e1", "Wrote the monthly stock reports", &["f1"])));
    assert!(line(&w).contains(&"refused_by_the_person".to_string()));
    let removal = forget::take_back(&w.career, "f2").unwrap();
    forget::apply(&mut w.career, &w.texts, &removal);
    assert!(!line(&w).contains(&"refused_by_the_person".to_string()));
}

#[test]
fn a_refused_certificate_does_not_return_in_a_line() {
    let mut w = World::of(
        "Cook, Demo Bistro\n- Cooked lunch, with the HACCP certificate on the wall\n- HACCP certificate, 2020\n",
    );
    w.position("e1", "Cook", "Demo Bistro", None);
    w.position("e2", "HACCP certificate", "Demo Bistro", None);
    w.fact_in("e1", "Cooked lunch", "Cooked lunch", Level::Executed);
    w.career.entries[1].kind = EntryKind::Certification;
    w.career.entries[1].decision = Decision { status: Status::Rejected, approval: None };
    let under = |text: &str| codes(w.check(&w.resume_with("e1", text, &["f1"])));
    assert!(under("Cooked lunch").is_empty());
    assert!(under("Cooked lunch, with the HACCP certificate").contains(&"refused_by_the_person".to_string()));
}

#[test]
fn a_refused_skill_does_not_return_from_the_words_around_another_fact() {
    let mut w = World::of("Clerk, Demo Shop\n- Kept the stock and the rota in Excel and Trello\n");
    w.position("e1", "Clerk", "Demo Shop", None);
    w.fact_in("e1", "Kept the stock and the rota", "Kept the stock and the rota", Level::Executed);
    w.fact_in("e1", "Trello", "Excel and Trello", Level::Executed);
    w.fact_in("e1", "Kept the rota in Excel", "the rota in Excel", Level::Executed);
    for i in [1, 2] {
        w.career.facts[i].decision = Decision { status: Status::Rejected, approval: None };
    }
    assert_eq!(codes(w.check(&skill(&w, "Trello", "f1"))), ["refused_by_the_person"]);
    // The title of an approved job names it too.
    w.position("e2", "Trello trainer", "Demo School", None);
    assert_eq!(codes(w.check(&skill(&w, "Trello", "f1"))), [""; 0]);
    w.career.entries.pop();
    // One use of Excel was refused. That another one is true, only a fact that names it can say.
    assert_eq!(codes(w.check(&skill(&w, "Excel", "f1"))), ["refused_by_the_person"]);
    w.career.facts[0].tech = vec!["Trello".into(), "Excel".into()];
    w.career.facts[0].decision = approved(&w.career.facts[0].hash());
    for term in ["Trello", "Excel"] {
        assert_eq!(codes(w.check(&skill(&w, term, "f1"))), [""; 0], "{term}");
    }
}

#[test]
fn a_denial_stops_the_line_that_says_the_opposite() {
    let mut w = World::english();
    let mut no = w.draft("Did not manage the department budget", "I did not manage", Level::Executed);
    no.polarity = Polarity::Negated;
    w.keep(&no, Some("e1"));
    let under = |text: &str| codes(w.check(&w.resume_with("e1", text, &["f2"])));
    assert!(under("Managed the department budget").contains(&"refused_by_the_person".to_string()));
    assert!(under("Cut cloud costs by 30%").is_empty());
}

/// Eight cooks in the resume, approved; six in a later answer.
fn two_teams() -> World {
    let mut w = World::of("Shift Manager, Demo Bistro\n- Lead a team of 8 cooks and porters\n");
    w.add_source("Lead a team of 6 cooks and porters", SourceKind::Answer);
    w.position("e1", "Shift Manager", "Demo Bistro", None);
    w.fact_in("e1", "Lead a team of 8 cooks and porters", "Lead a team of 8 cooks", Level::Led);
    let text = "Lead a team of 6 cooks and porters";
    w.open(TaskKind::Extract { sources: vec!["s2".into()] });
    w.submit(&json!({"entries": [], "facts": [{"entry": "e1", "kind": "work", "statement": text, "level": "led", "source": "s2", "quote": text}]}))
        .unwrap();
    w
}

fn status(w: &World, id: &str) -> Status {
    w.career.fact(id).unwrap().decision.status
}

#[test]
fn a_new_figure_reopens_the_old_one_once() {
    let mut w = two_teams();
    assert!(w.career.facts[1].attention.contains(&Attention::OtherFigure));
    w.open(TaskKind::ConfirmFacts { items: vec!["f2".into()] });
    let yes =
        |id: &str| json!({"reply": "yes", "decisions": [{"id": id, "verdict": "approve", "note": "yes"}]});
    w.submit(&yes("f2")).unwrap();
    assert_eq!((status(&w, "f1"), status(&w, "f2")), (Status::Proposed, Status::Approved));
    // Both can be true. The person says so once, and the question does not go back and forth.
    w.open(TaskKind::ConfirmFacts { items: vec!["f1".into()] });
    assert_eq!(codes(w.submit(&json!({"reply": "ok", "approve_rest": true}))), ["needs_own_decision"]);
    w.submit(&yes("f1")).unwrap();
    assert_eq!((status(&w, "f1"), status(&w, "f2")), (Status::Approved, Status::Approved));
}

#[test]
fn a_denial_reopens_what_it_denies_once() {
    let mut w = World::of(
        "Infermiera, Casa Demo\n- Uso dell'ecografo per accessi venosi\n- Prelievi e medicazioni\n",
    );
    w.add_source("Non ho mai fatto accessi venosi con l'ecografo.", SourceKind::Answer);
    w.position("e1", "Infermiera", "Casa Demo", None);
    w.fact_in("e1", "Uso dell'ecografo per accessi venosi", "Uso dell'ecografo", Level::Executed);
    w.fact_in("e1", "Prelievi e medicazioni", "Prelievi e medicazioni", Level::Executed);
    let mut no = w.draft("Mai fatto accessi venosi con l'ecografo", "Non ho mai fatto", Level::Executed);
    (no.polarity, no.source) = (Polarity::Negated, "s2".into());
    w.keep(&no, None);
    w.career.facts[2].decision = Decision::default();
    let yes =
        |id: &str| json!({"reply": "sì", "decisions": [{"id": id, "verdict": "approve", "note": "sì"}]});
    w.open(TaskKind::ConfirmFacts { items: vec!["f3".into()] });
    w.submit(&yes("f3")).unwrap();
    assert_eq!((status(&w, "f1"), status(&w, "f2")), (Status::Proposed, Status::Approved));
    let page = view::show_facts(&w.career, &["f1".into()]);
    assert!(page.contains("you also said the opposite") && page.contains("[f3] Mai fatto"), "{page}");
    w.open(TaskKind::ConfirmFacts { items: vec!["f1".into()] });
    w.submit(&yes("f1")).unwrap();
    w.open(TaskKind::ConfirmFacts { items: vec!["f3".into()] });
    w.submit(&yes("f3")).unwrap();
    assert_eq!(status(&w, "f1"), Status::Approved);
    // Another no, in other words, is another question.
    w.add_source("Mai usato l'ecografo per accessi venosi.", SourceKind::Answer);
    w.career.sources[2].lang = Lang::It;
    let mut no = w.draft("Mai usato l'ecografo per accessi venosi", "Mai usato", Level::Executed);
    (no.polarity, no.source) = (Polarity::Negated, "s3".into());
    w.keep(&no, None);
    w.career.facts[3].decision = Decision::default();
    w.open(TaskKind::ConfirmFacts { items: vec!["f4".into()] });
    w.submit(&yes("f4")).unwrap();
    assert_eq!(status(&w, "f1"), Status::Proposed);
}

#[test]
fn a_third_figure_and_a_second_no_are_new_questions() {
    let yes =
        |id: &str| json!({"reply": "yes", "decisions": [{"id": id, "verdict": "approve", "note": "yes"}]});
    let mut w = two_teams();
    // The first two are weighed on one page: both true.
    w.career.facts[0].decision = Decision::default();
    w.career.facts[0].attention.insert(Attention::OtherFigure);
    w.open(TaskKind::ConfirmFacts { items: vec!["f1".into(), "f2".into()] });
    w.submit(&json!({"reply": "both", "decisions": [
        {"id": "f1", "verdict": "approve", "note": "8 in summer"},
        {"id": "f2", "verdict": "approve", "note": "6 in winter"}]}))
        .unwrap();
    assert_eq!((status(&w, "f1"), status(&w, "f2")), (Status::Approved, Status::Approved));
    w.add_source("Lead a team of 5 cooks and porters", SourceKind::Answer);
    let text = "Lead a team of 5 cooks and porters";
    w.open(TaskKind::Extract { sources: vec!["s3".into()] });
    w.submit(&json!({"entries": [], "facts": [{"entry": "e1", "kind": "work", "statement": text, "level": "led", "source": "s3", "quote": text}]}))
        .unwrap();
    w.open(TaskKind::ConfirmFacts { items: vec!["f3".into()] });
    w.submit(&yes("f3")).unwrap();
    assert_eq!((status(&w, "f1"), status(&w, "f2")), (Status::Proposed, Status::Proposed));
    w.open(TaskKind::ConfirmFacts { items: vec!["f1".into(), "f2".into()] });
    w.submit(&json!({"reply": "5 now", "decisions": [
        {"id": "f1", "verdict": "approve", "note": "8 before"}, {"id": "f2", "verdict": "reject", "note": "no"}]}))
        .unwrap();
    let now = ["f1", "f2", "f3"].map(|id| status(&w, id));
    assert_eq!(now, [Status::Approved, Status::Rejected, Status::Approved]);
}

#[test]
fn another_job_does_not_say_what_was_refused_here() {
    let mut w = World::of(
        "Clerk, Demo Shop\n- Counted stock on Fridays\n- Operated the forklift\n\nForklift Operator, Demo Port\n",
    );
    w.position("e1", "Clerk", "Demo Shop", None);
    w.position("e2", "Forklift Operator", "Demo Port", None);
    w.fact_in("e1", "Counted stock on Fridays", "Counted stock on Fridays", Level::Executed);
    w.fact_in("e1", "Operated the forklift", "Operated the forklift", Level::Executed);
    w.career.facts[1].decision = Decision { status: Status::Rejected, approval: None };
    let line = "Counted stock on Fridays and operated the forklift";
    assert_eq!(codes(w.check(&w.resume_with("e1", line, &["f1"]))), ["refused_by_the_person"]);
}

#[test]
fn a_skill_of_one_letter_is_held_back_too() {
    for name in ["C", "R", "C++"] {
        let wrote = format!("Wrote the drivers in {name}");
        let mut w = World::of(&format!("Tester, Demo Works\n- {wrote}, tested the boards\n"));
        w.position("e1", "Tester", "Demo Works", None);
        w.fact_in("e1", "Tested the boards", &format!("{wrote}, tested the boards"), Level::Executed);
        w.fact_in("e1", &wrote, &wrote, Level::Executed);
        w.career.facts[1].decision = Decision { status: Status::Rejected, approval: None };
        assert!(
            codes(w.check(&skill(&w, name, "f1"))).contains(&"refused_by_the_person".to_string()),
            "{name}"
        );
        w.career.facts[1].decision = approved(&w.career.facts[1].hash());
        assert_eq!(codes(w.check(&skill(&w, name, "f2"))), [""; 0], "{name}");
    }
}

/// The text is on the page and waits for the person.
fn put(w: &mut World, resume: curricle_core::resume::Resume) {
    let mut app = w.app();
    let mut draft = w.draft_of(resume);
    draft.id = w.career.new_id("d");
    draft.decision = Decision::default();
    app.drafts.push(draft);
    app.variant = Some("balanced".into());
    w.career.active = Some(app.id.clone());
    w.career.applications.push(app);
}

#[test]
fn who_takes_a_fact_back_is_not_pressed_about_a_text_that_goes_away() {
    let mut w = World::english();
    let mut draft = w.resume_with("e1", "Cut cloud costs by 30%", &["f2"]);
    draft.positions[0]
        .lines
        .push(common::line("Shipped the new checkout in 2 weeks and cut cloud costs by 30%", &["f4", "f2"]));
    let resume = w.check(&draft).unwrap();
    assert_eq!(curricle_core::resume::open_lines(&w.career, &w.app(), &resume).len(), 1);
    put(&mut w, resume);
    w.open(TaskKind::ConfirmDraft);
    let words = "take the costs back";
    w.submit(&json!({"reply": words, "decisions": [{"id": "f2", "verdict": "reject", "note": words}]}))
        .unwrap();
    assert_eq!(status(&w, "f2"), Status::Rejected);
}

#[test]
fn a_fact_can_be_taken_back_whatever_is_asked() {
    let reply = json!({"reply": "fine, but take f3 back", "approve_rest": true,
        "decisions": [{"id": "f3", "verdict": "reject", "note": "take f3 back"}]});
    let mut w = World::english();
    w.post("We need a cook");
    let guide = json!({"tone": "Plain", "sentences": "Short", "example": "Cut costs"});
    w.career.voice.guide = Some(serde_json::from_value(guide).unwrap());
    w.career.applications[0].profile =
        Some(serde_json::from_value(json!({"title": "Cook", "requirements": []})).unwrap());
    let resume = w.check(&w.resume_with("e1", "Cut cloud costs by 30%", &["f2"])).unwrap();
    let draft = w.draft_of(resume);
    w.career.applications[0].variant = Some(draft.variant.clone());
    w.career.applications[0].drafts.push(draft);
    for (kind, done) in [
        (TaskKind::ConfirmVoice, "voice approved"),
        (TaskKind::ConfirmJob, "posting confirmed"),
        (TaskKind::ConfirmDraft, "text approved"),
        (TaskKind::ConfirmFinal, "files approved"),
    ] {
        let mut w = World { career: w.career.clone(), texts: w.texts.clone(), lang: w.lang };
        w.open(kind);
        assert_eq!(w.submit(&reply).unwrap(), format!("f3 taken back; {done}"));
        assert_eq!(status(&w, "f3"), Status::Rejected);
    }
}

#[test]
fn a_fact_can_be_taken_back_on_the_page_of_the_text() {
    let mut w = World::english();
    let resume = w.check(&w.resume_with("e1", "Cut cloud costs by 30%", &["f2"])).unwrap();
    put(&mut w, resume);
    let answer = |fact: &str| {
        json!({"reply": "fine, but take that back", "approve_rest": true,
            "decisions": [{"id": fact, "verdict": "reject", "note": "I was not alone"}]})
    };
    let state = |w: &World| {
        let app = w.career.application().unwrap();
        (app.drafts[0].decision.status, app.drafts[0].resume.cites(|id| !w.career.fact(id).unwrap().usable()))
    };
    let before = w.career.clone();
    // A fact that the text does not use: the page stays as it was, and is approved.
    w.open(TaskKind::ConfirmDraft);
    assert_eq!(w.submit(&answer("f3")).unwrap(), "f3 taken back; text approved");
    assert_eq!((status(&w, "f3"), state(&w)), (Status::Rejected, (Status::Approved, false)));
    // A fact under a line: the text is written again, without it.
    w.career = before;
    w.open(TaskKind::ConfirmDraft);
    w.submit(&answer("f2")).unwrap();
    assert_eq!((status(&w, "f2"), state(&w)), (Status::Rejected, (Status::Proposed, true)));
    let text = w.career.application().unwrap().drafts[0].resume.draft();
    assert!(codes(w.check(&text)).contains(&"fact_not_usable".to_string()));
}

#[test]
fn a_denied_tool_is_denied_in_other_words_and_only_where_it_was_said() {
    let mut w = World::of(
        "Clerk, Demo Shop\n- Moved the shop orders from paper to Docker and Nginx\n- I never used Docker\n",
    );
    w.position("e1", "Clerk", "Demo Shop", None);
    w.position("e2", "Porter", "Demo Bistro", None);
    let mut fact = w.draft("Moved the shop orders from paper to Docker", "to Docker", Level::Executed);
    fact.tech = vec!["Docker".into()];
    w.keep(&fact, Some("e1"));
    let mut no = w.draft("Never used Docker", "I never used Docker", Level::Executed);
    (no.polarity, no.tech) = (Polarity::Negated, vec!["Docker".into()]);
    w.keep(&no, None);
    let denials = |w: &World| ledger::denials(&w.career, &w.career.facts[0]);
    assert_eq!(denials(&w), ["f2"]);
    for (entry, denied) in [("e1", true), ("e2", false)] {
        w.career.facts[1].entry = Some(entry.into());
        w.career.facts[1].decision = approved(&w.career.facts[1].hash());
        assert_eq!(!denials(&w).is_empty(), denied, "{entry}");
    }
}

#[test]
fn the_person_can_take_back_what_they_approved() {
    let mut w = two_teams();
    w.open(TaskKind::ConfirmFacts { items: vec!["f2".into()] });
    let answer = |verdict: &str| {
        json!({"reply": "6 is right, 8 is wrong", "decisions": [
            {"id": "f2", "verdict": "approve", "note": "6 is right"},
            {"id": "f1", "verdict": verdict, "note": "8 is wrong"}]})
    };
    // A second yes to a fact that is not on the page changes nothing.
    let mut again = World { career: w.career.clone(), texts: w.texts.clone(), lang: w.lang };
    let said = again.submit(&answer("approve")).unwrap();
    assert!(said.starts_with("f1 is approved already; "), "{said}");
    // Nor can a no reach what waits for a page of its own.
    let waits = w.career.facts[0].decision.clone();
    w.career.facts[0].decision = Decision::default();
    w.open(TaskKind::ConfirmFacts { items: vec!["f2".into()] });
    assert_eq!(codes(w.submit(&answer("reject"))), ["unknown_item"]);
    w.career.facts[0].decision = waits;
    w.open(TaskKind::ConfirmFacts { items: vec!["f2".into()] });
    assert_eq!(status(&w, "f1"), Status::Approved);
    w.submit(&answer("reject")).unwrap();
    assert_eq!((status(&w, "f1"), status(&w, "f2")), (Status::Rejected, Status::Approved));
}

#[test]
fn a_fact_taken_back_later_goes_with_the_versions_that_use_it() {
    let mut w = World::english();
    let resume = w.check(&w.resume_with("e1", "Cut cloud costs by 30%", &["f2"])).unwrap();
    let mut app = w.app();
    app.drafts.push(w.draft_of(resume));
    w.career.applications = vec![app];
    assert!(forget::take_back(&w.career, "f99").is_none());
    let removal = forget::take_back(&w.career, "f2").unwrap();
    assert_eq!(removal.drafts, ["a1/d1"]);
    forget::apply(&mut w.career, &w.texts, &removal);
    assert_eq!(status(&w, "f2"), Status::Rejected);
    assert!(w.career.applications[0].drafts.is_empty());
    assert_eq!((w.career.sources.len(), w.career.facts.len()), (1, 5));
    assert!(forget::take_back(&w.career, "f2").is_none());
}

fn requirement(id: &str, text: &str) -> Requirement {
    Requirement {
        id: id.into(),
        text: text.into(),
        quote: text.into(),
        start: 0,
        end: text.len(),
        category: Category::Education,
        necessity: Necessity::Must,
        protected: false,
        waived: None,
    }
}

#[test]
fn a_degree_answers_the_requirement_that_asks_for_it() {
    let mut w = World::english();
    w.position("e3", "Nursing Degree", "Demo University", Some(("2016-10", "2022-03")));
    w.position("e4", "Azure Fundamentals", "Demo Institute", None);
    for (i, kind) in [(2, EntryKind::Education), (3, EntryKind::Certification)] {
        w.career.entries[i].kind = kind;
        w.career.entries[i].decision = approved(&w.career.entries[i].hash());
    }
    let profile = |text: &str| -> Profile {
        let mut p: Profile = serde_json::from_value(json!({"title": "Nurse", "requirements": []})).unwrap();
        p.requirements.push(requirement("r1", text));
        p
    };
    let answer = |state, id: &str| {
        let facts = vec![id.to_string()];
        MappingDraft { matches: vec![Match { requirement: "r1".into(), state, facts, reason: "r".into() }] }
    };
    let check = |text: &str, state, id: &str| {
        job::check_mapping(&w.career, "a1", &profile(text), Lang::En, &answer(state, id), TODAY)
    };
    let matches = check("Nursing degree", State::Confirmed, "e3").unwrap();
    assert_eq!(codes(check("Nursing degree", State::Confirmed, "e9")), ["fact_not_usable", "facts_missing"]);
    assert_eq!(codes(check("Nursing degree", State::Gap, "e3")), ["fact_not_usable", "gap_not_confirmed"]);
    // Six years of a course are not six years of work; two years of a job are.
    assert_eq!(codes(check("2 years of experience", State::Confirmed, "e3")), ["years_not_covered"]);
    assert!(check("2 years of experience", State::Confirmed, "e1").is_ok());
    // A name that the posting asks for must stand in the title of what is cited.
    assert_eq!(codes(check("Azure certification", State::Confirmed, "e3")), ["term_not_in_facts"]);
    assert!(check("Azure certification", State::Confirmed, "e4").is_ok());
    let mapping = Mapping { input: String::new(), matches };
    let of_a_fact = w.career.facts[0].evidence.clone();
    w.career.entries[2].evidence = vec![of_a_fact];
    let score = score::score(&w.career, &profile("Nursing degree"), &mapping);
    assert!(score.evidence_confidence.is_some());
    assert!(view::uncovered(&score, Lang::En).is_empty());
}

#[test]
fn a_study_and_a_certificate_are_shown_or_left_out_in_the_open() {
    let mut w = World::english();
    w.position("e3", "Level 3 Food Hygiene", "Demo Council", None);
    w.position("e4", "Pottery prize", "Demo Fair", None);
    for (i, kind) in [(2, EntryKind::Certification), (3, EntryKind::Award)] {
        w.career.entries[i].kind = kind;
        w.career.entries[i].decision = approved(&w.career.entries[i].hash());
    }
    let mut draft = w.resume_with("e1", "Cut cloud costs by 30%", &["f2"]);
    draft.omitted.retain(|o| o.entry == "e2");
    assert_eq!(codes(w.check(&draft)), ["entry_missing"]);
    draft.omitted.push(Omitted { entry: "e3".into(), reason: " ".into() });
    assert_eq!(codes(w.check(&draft)), ["reason_missing"]);
    draft.omitted[1].reason = "Expired".into();
    assert!(codes(w.check(&draft)).is_empty());
}

#[test]
fn a_skill_keeps_the_name_that_the_fact_gives_it() {
    let mut w = World::of("Nurse, Demo Clinic\n- Provided advanced wound care\n- Wrote reports in Excel\n");
    w.position("e1", "Nurse", "Demo Clinic", None);
    w.fact_in("e1", "Provided advanced wound care", "advanced wound care", Level::Executed);
    w.fact_in("e1", "Wrote reports in Excel", "reports in Excel", Level::Executed);
    assert!(codes(w.check(&skill(&w, "Advanced wound care", "f1"))).is_empty());
    let raised = codes(w.check(&skill(&w, "Advanced Excel", "f2")));
    assert!(raised.contains(&"degree_in_skill".to_string()), "{raised:?}");
}

#[test]
fn who_helped_can_say_whom() {
    let mut w = World::of("Operatrice, Casa Demo\n- Aiuto durante i pasti\n");
    w.lang = Lang::It;
    w.position("e1", "Operatrice", "Casa Demo", None);
    w.fact_in("e1", "Aiuto durante i pasti", "Aiuto durante i pasti", Level::Contributed);
    let under = |text: &str| codes(w.check(&w.resume_with("e1", text, &["f1"])));
    assert_eq!(under("Aiutato gli ospiti durante i pasti"), [""; 0]);
    assert!(under("Organizzato i pasti degli ospiti").contains(&"level_above_facts".to_string()));
}

#[test]
fn mistakes_of_shape_cost_no_attempt_until_they_never_end() {
    let mut w = World::english();
    w.open(TaskKind::ConfirmFacts { items: vec!["f1".into()] });
    let refused = |w: &World| w.career.task.as_ref().unwrap().refused;
    for _ in 0..6 {
        assert_eq!(codes(w.submit(&json!({"replay": "yes"}))), ["schema_invalid"]);
    }
    assert_eq!(refused(&w), 0);
    for _ in 0..ATTEMPTS {
        w.submit(&json!({"replay": "yes"})).unwrap_err();
    }
    assert_eq!(refused(&w), ATTEMPTS);
}

/// What a packet of the open step holds, by the name of the file.
fn packet(w: &World, name: &str) -> String {
    let kind = &w.career.task.as_ref().unwrap().kind;
    let packet = curricle_core::tasks::packet(&w.career, &w.texts, kind, TODAY);
    packet.files.into_iter().find(|(n, _)| n.contains(name)).map(|(_, text)| text).unwrap_or_default()
}

#[test]
fn a_figure_is_corrected_on_the_page_of_the_text_and_of_the_files() {
    let words = "it was 35%, not 30%";
    let reply = json!({"reply": words, "decisions": [{"id": "f2", "verdict": "edit", "note": words}]});
    for kind in [TaskKind::ConfirmDraft, TaskKind::ConfirmFinal] {
        let mut w = World::english();
        let resume = w.check(&w.resume_with("e1", "Cut cloud costs by 30%", &["f2"])).unwrap();
        put(&mut w, resume);
        w.open(kind.clone());
        assert_eq!(w.submit(&reply).unwrap(), "f2 to correct; the text will be written again");
        assert_eq!(status(&w, "f2"), Status::Superseded);
        // The words of the person are the next thing to read.
        let source = w.career.sources.last().unwrap();
        assert_eq!((source.corrects.as_deref(), source.extracted), (Some("f2"), false));
        assert_eq!(w.texts.get(&source.text).trim(), words);
        assert!(!w.career.application().unwrap().drafts[0].decision.approved(""));
        // A correction without its words corrects nothing.
        let mut w = World::english();
        let resume = w.check(&w.resume_with("e1", "Cut cloud costs by 30%", &["f2"])).unwrap();
        put(&mut w, resume);
        w.open(kind);
        let mute = json!({"reply": words, "decisions": [{"id": "f2", "verdict": "edit"}]});
        assert_eq!(codes(w.submit(&mute)), ["note_missing"]);
        assert_eq!(status(&w, "f2"), Status::Approved);
    }
}

#[test]
fn a_wrong_no_brings_back_what_it_denied() {
    let ready = || {
        let mut w = World::of(
            "Nurse, Demo Ward\n- Reduced recorded falls on the first floor\n- Ran the summer party\n- I did not reduce the recorded falls on the first floor\n",
        );
        w.position("e1", "Nurse", "Demo Ward", None);
        for text in ["Reduced recorded falls on the first floor", "Ran the summer party"] {
            let fact = w.draft(text, text, Level::Executed);
            w.keep(&fact, Some("e1"));
        }
        let mut no = w.draft(
            "Did not reduce the recorded falls on the first floor",
            "I did not reduce",
            Level::Executed,
        );
        no.polarity = Polarity::Negated;
        w.keep(&no, Some("e1"));
        for i in [0, 1] {
            w.career.facts[i].decision = Decision { status: Status::Rejected, approval: None };
        }
        w
    };
    // By command.
    let mut w = ready();
    let removal = forget::take_back(&w.career, "f3").unwrap();
    forget::apply(&mut w.career, &w.texts, &removal);
    let all = |w: &World| ["f1", "f2", "f3"].map(|id| status(w, id));
    assert_eq!(all(&w), [Status::Proposed, Status::Rejected, Status::Rejected]);
    // In conversation, by a no to the no or by its correction.
    for (verdict, then) in [("reject", Status::Rejected), ("edit", Status::Superseded)] {
        let mut w = ready();
        w.career.facts[1].decision = Decision::default();
        w.open(TaskKind::ConfirmFacts { items: vec!["f2".into()] });
        let words = "f3 is wrong, I did reduce the falls";
        w.submit(&json!({"reply": words, "decisions": [{"id": "f3", "verdict": verdict, "note": words},
            {"id": "f2", "verdict": "reject", "note": "no party"}]}))
            .unwrap();
        assert_eq!(all(&w), [Status::Proposed, Status::Rejected, then]);
    }
}

#[test]
fn what_the_person_asked_is_not_lost_when_the_text_is_written_again() {
    let mut w = World::english();
    let mut draft = w.resume_with("e1", "Cut cloud costs by 30%", &["f2"]);
    draft.positions[0].lines.push(common::line("Shipped the new checkout in 2 weeks", &["f4"]));
    let resume = w.check(&draft).unwrap();
    put(&mut w, resume);
    w.open(TaskKind::ConfirmDraft);
    w.submit(
        &json!({"reply": "the costs are wrong, and say that the checkout was in 9 countries", "decisions": [
        {"id": "f2", "verdict": "reject", "note": "the costs are wrong"},
        {"id": "L2", "verdict": "edit", "note": "say that it was in 9 countries"}]}),
    )
    .unwrap();
    w.open(TaskKind::Compose);
    let before = packet(&w, "BEFORE");
    assert!(before.contains("goes in `declined`"), "{before}");
    assert!(
        before.contains("L2 «Shipped the new checkout in 2 weeks»: say that it was in 9 countries"),
        "{before}"
    );
    let mut again = w.resume_with("e1", "Shipped the new checkout in 2 weeks", &["f4"]);
    let no = |reason: &str| {
        serde_json::from_value(json!([{"finding": "checkout in 9 countries", "reason": reason}])).unwrap()
    };
    again.declined = no(" ");
    assert_eq!(codes(w.submit(&serde_json::to_value(&again).unwrap())), ["reason_missing"]);
    again.declined = no("no document says\nin how many countries");
    w.submit(&serde_json::to_value(&again).unwrap()).unwrap();
    let app = w.career.application().unwrap().clone();
    let page = |w: &World| {
        let app = w.career.application().unwrap();
        view::show_draft(&w.career, app, app.drafts.last().unwrap(), "", None, TODAY)
    };
    let told = "- checkout in 9 countries — no document says in how many countries";
    assert!(page(&w).contains(told) && page(&w).contains("If a fact is wrong or missing"), "{}", page(&w));
    assert_eq!(app.drafts.len(), 2);
    // The next answer closes the matter.
    w.open(TaskKind::ConfirmDraft);
    w.submit(&json!({"reply": "ok", "approve_rest": true})).unwrap();
    assert!(!page(&w).contains(told));
}

#[test]
fn a_writer_cannot_decline_what_nobody_asked() {
    let mut w = World::english();
    w.post("We need a cook");
    let mut draft = w.resume_with("e1", "Cut cloud costs by 30%", &["f2"]);
    draft.declined = serde_json::from_value(json!([{"finding": "say 9 countries", "reason": "no"}])).unwrap();
    w.open(TaskKind::Compose);
    w.submit(&serde_json::to_value(&draft).unwrap()).unwrap();
    assert!(w.career.application().unwrap().drafts[0].declined.is_empty());
    // Nor when a text stands before this one.
    let mut w = on_the_page();
    w.open(TaskKind::Compose);
    w.submit(&serde_json::to_value(&draft).unwrap()).unwrap();
    assert!(w.career.applications[0].drafts[1].declined.is_empty());
}

#[test]
fn a_fact_said_whole_does_not_cover_another_in_the_same_line() {
    let used = "Used the inventory software that Devon set up";
    let mut w =
        World::of(&format!("Clerk, Demo Shop\n- Counted stock\n- {used}\n- Set up the inventory software\n"));
    w.position("e1", "Clerk", "Demo Shop", None);
    for text in ["Counted stock", used, "Set up the inventory software"] {
        w.fact_in("e1", text, text, Level::Executed);
    }
    w.career.facts[2].decision = Decision { status: Status::Rejected, approval: None };
    let line = "Counted stock and set up the inventory software";
    let resume = w.check(&w.resume_with("e1", line, &["f1", "f2"])).unwrap();
    let page = view::show_draft(&w.career, &w.app(), &w.draft_of(resume), "", None, TODAY);
    assert!(page.contains("something you said no to"), "{page}");
}

#[test]
fn a_request_that_a_revision_declines_is_on_the_page() {
    let mut w = World::english();
    let resume = w.check(&w.resume_with("e1", "Cut cloud costs by 30%", &["f2"])).unwrap();
    put(&mut w, resume);
    let declined = json!({"replace": [], "remove": [], "add": [],
        "declined": [{"finding": "say 9 countries", "reason": "no document says it"}]});
    let page = |w: &World| {
        let app = w.career.application().unwrap();
        view::show_draft(&w.career, app, &app.drafts[0], "", None, TODAY)
    };
    // What a rule asked stays between the rule and the writer.
    w.open(TaskKind::Revise);
    w.submit(&declined).unwrap();
    assert!(!page(&w).contains("say 9 countries"));
    w.career.applications[0].drafts[0].notes = vec!["L1: say 9 countries".into()];
    w.open(TaskKind::Revise);
    w.submit(&declined).unwrap();
    assert!(page(&w).contains("say 9 countries — no document says it"), "{}", page(&w));
    // A later round of the rules does not hide it.
    w.open(TaskKind::Revise);
    w.submit(&json!({"replace": [{"line": "L1", "text": "Cut the cloud costs by 30%", "facts": ["f2"]}],
        "remove": [], "add": []}))
        .unwrap();
    assert!(page(&w).contains("say 9 countries — no document says it"));
}

/// Answers what the program asks until it asks for `stop`, and keeps the names of the steps.
fn walk(w: &mut World, stop: &str, compose: &ResumeDraft) -> Vec<String> {
    let mut seen = Vec::new();
    for _ in 0..12 {
        let Step::Task(kind) = flow::pending(&w.career, TODAY) else { panic!("{seen:?}") };
        seen.push(kind.name().to_string());
        if kind.name() == stop {
            return seen;
        }
        w.open(kind.clone());
        let answer = match &kind {
            TaskKind::Extract { sources } => {
                let text = w.texts.get(&w.career.source(&sources[0]).unwrap().text).trim().to_string();
                let mut fact = w.draft(&text, &text, Level::Executed);
                (fact.source, fact.entry) = (sources[0].clone(), Some("e1".into()));
                json!({"facts": [fact]})
            }
            TaskKind::ConfirmFacts { items } => {
                let all = items.iter().map(|id| json!({"id": id, "verdict": "approve", "note": "yes, true"}));
                json!({"reply": "yes, true", "decisions": all.collect::<Vec<_>>()})
            }
            TaskKind::Compose => serde_json::to_value(compose).unwrap(),
            TaskKind::Review { .. } => {
                json!({"verdict": "pass", "independence": "same-context", "summary": "fine"})
            }
            other => panic!("{other:?} after {seen:?}"),
        };
        w.submit(&answer).unwrap_or_else(|issues| panic!("{kind:?}: {issues:?}"));
    }
    panic!("it goes round: {seen:?}")
}

/// A general resume on the page of the text, with nothing left to do before it.
fn on_the_page() -> World {
    let mut w = World::english();
    w.career.voice.mode = VoiceMode::Plain;
    let mut draft = w.resume_with("e1", "Cut cloud costs by 30%", &["f2"]);
    draft.positions[0].lines.push(common::line("Shipped the new checkout in 2 weeks", &["f4"]));
    let resume = w.check(&draft).unwrap();
    put(&mut w, resume);
    w.career.applications[0].interview_closed = true;
    w.career.applications[0].layout_decision = approved(&hash_of(&w.career.applications[0].layout));
    w
}

#[test]
fn what_no_document_says_becomes_a_fact_from_the_page_of_the_text() {
    for kind in [TaskKind::ConfirmDraft, TaskKind::ConfirmFinal] {
        let mut w = on_the_page();
        w.career.applications[0].drafts[0].declined =
            serde_json::from_value(json!([{"finding": "say 9 countries", "reason": "no fact says it"}]))
                .unwrap();
        w.open(kind);
        let words = "The checkout was used in 9 countries";
        let mute =
            json!({"reply": "ok", "approve_rest": true, "decisions": [{"id": "new", "verdict": "edit"}]});
        assert_eq!(codes(w.submit(&mute)), ["note_missing"]);
        let reply = json!({"reply": words, "approve_rest": true,
            "decisions": [{"id": "new", "verdict": "edit", "note": words}]});
        assert_eq!(w.submit(&reply).unwrap(), "new words to read; the text will be written again");
        let draft = w.resume_with("e1", "Cut cloud costs by 30%", &["f2"]);
        // Read, confirmed, and then the writer knows what they said and what they had asked before.
        let steps = walk(&mut w, "compose", &draft);
        assert_eq!(steps, ["extract", "confirm-facts", "compose"]);
        let told = w.career.facts.last().unwrap();
        assert_eq!((told.statement.as_str(), told.approved()), (words, true));
        w.open(TaskKind::Compose);
        let before = packet(&w, "BEFORE");
        assert!(before.contains(&format!("they also said: {words}")), "{before}");
        assert!(before.contains("say 9 countries (no fact says it)"), "{before}");
        // What the writer declines again is on the page again.
        let mut again = draft.clone();
        again.declined =
            serde_json::from_value(json!([{"finding": "9 countries", "reason": "too long"}])).unwrap();
        w.submit(&serde_json::to_value(&again).unwrap()).unwrap();
        assert_eq!(w.career.applications[0].drafts[1].declined.len(), 1);
    }
}

#[test]
fn a_no_that_was_wrong_is_asked_again_with_its_mark() {
    for status in [Status::Rejected, Status::Superseded] {
        let mut w = on_the_page();
        w.career.facts[0].decision = Decision { status, approval: None };
        w.open(TaskKind::ConfirmDraft);
        let words = "f1 was true after all";
        let answer =
            json!({"reply": words, "approve_rest": true, "decisions": [{"id": "f1", "verdict": "approve"}]});
        assert_eq!(w.submit(&answer).unwrap(), "f1 will be asked again; the text will be written again");
        assert_eq!(super_status(&w, "f1"), (Status::Proposed, true));
        let page = view::show_facts(&w.career, &["f1".into()]);
        assert!(page.contains("you had said no to this: is it true?"), "{page}");
        // It needs its own yes: a general one is not enough.
        w.open(TaskKind::ConfirmFacts { items: vec!["f1".into()] });
        let general = json!({"reply": "ok", "approve_rest": true});
        assert_eq!(codes(w.submit(&general)), ["needs_own_decision"]);
        // A second no changes nothing and is no mistake.
        let mut w = on_the_page();
        w.career.facts[0].decision = Decision { status, approval: None };
        w.open(TaskKind::ConfirmDraft);
        let answer =
            json!({"reply": "no", "approve_rest": true, "decisions": [{"id": "f1", "verdict": "reject"}]});
        assert_eq!(w.submit(&answer).unwrap(), "f1 was already refused; text approved");
        assert_eq!(super_status(&w, "f1").0, status);
    }
}

fn super_status(w: &World, id: &str) -> (Status, bool) {
    let fact = w.career.fact(id).unwrap();
    (fact.decision.status, fact.attention.contains(&Attention::Refused))
}

#[test]
fn a_fact_that_another_no_still_denies_says_so() {
    let mut w = World::of(
        "Nurse, Demo Ward\n- Reduced recorded falls\n- I did not reduce recorded falls\n- I never reduced recorded falls\n",
    );
    w.position("e1", "Nurse", "Demo Ward", None);
    w.fact_in("e1", "Reduced recorded falls", "Reduced recorded falls", Level::Executed);
    for quote in ["I did not reduce recorded falls", "I never reduced recorded falls"] {
        let mut no = w.draft(&quote.replacen("I ", "", 1), quote, Level::Executed);
        no.polarity = Polarity::Negated;
        w.keep(&no, Some("e1"));
    }
    w.career.facts[0].decision = Decision { status: Status::Rejected, approval: None };
    let removal = forget::take_back(&w.career, "f2").unwrap();
    forget::apply(&mut w.career, &w.texts, &removal);
    let marks = &w.career.facts[0].attention;
    assert!(marks.contains(&Attention::Refused) && marks.contains(&Attention::Denied), "{marks:?}");
    let removal = forget::take_back(&w.career, "f3").unwrap();
    w.career.facts[0].decision = Decision { status: Status::Rejected, approval: None };
    forget::apply(&mut w.career, &w.texts, &removal);
    assert!(!w.career.facts[0].attention.contains(&Attention::Denied));
}

#[test]
fn a_fact_and_its_denial_can_go_together_in_any_order() {
    for order in [["f1", "f2"], ["f2", "f1"]] {
        let mut w =
            World::of("Nurse, Demo Ward\n- Reduced recorded falls\n- I did not reduce recorded falls\n");
        w.position("e1", "Nurse", "Demo Ward", None);
        w.fact_in("e1", "Reduced recorded falls", "Reduced recorded falls", Level::Executed);
        let mut no =
            w.draft("Did not reduce recorded falls", "I did not reduce recorded falls", Level::Executed);
        no.polarity = Polarity::Negated;
        w.keep(&no, Some("e1"));
        w.post("We need a nurse");
        w.career.applications[0].profile =
            Some(serde_json::from_value(json!({"title": "Nurse", "requirements": []})).unwrap());
        w.open(TaskKind::ConfirmJob);
        let decisions: Vec<_> =
            order.iter().map(|id| json!({"id": id, "verdict": "reject", "note": "wrong"})).collect();
        w.submit(&json!({"reply": "both wrong, the posting is right", "approve_rest": true, "decisions": decisions})).unwrap();
        assert_eq!((status(&w, "f1"), status(&w, "f2")), (Status::Rejected, Status::Rejected), "{order:?}");
        // The same one twice is a mistake of the agent.
        let twice = json!([{"id": "f1", "verdict": "approve"}, {"id": "f1", "verdict": "reject"}]);
        w.open(TaskKind::ConfirmJob);
        assert_eq!(
            codes(w.submit(&json!({"reply": "x", "approve_rest": true, "decisions": twice}))),
            ["item_repeated"]
        );
    }
}

#[test]
fn forgetting_the_document_of_a_denial_asks_again_what_it_denied() {
    let mut w = World::of("Nurse, Demo Ward\n- Reduced recorded falls\n");
    let falls = w.draft("Reduced recorded falls", "Reduced recorded falls", Level::Executed);
    w.keep(&falls, None);
    w.add_source("I did not reduce recorded falls", SourceKind::Answer);
    let mut no = w.draft("Did not reduce recorded falls", "I did not reduce recorded falls", Level::Executed);
    (no.polarity, no.source) = (Polarity::Negated, "s2".into());
    w.keep(&no, None);
    w.career.facts[0].decision = Decision { status: Status::Rejected, approval: None };
    let removal = forget::plan(&w.career, &w.texts, "s2").unwrap();
    forget::apply(&mut w.career, &w.texts, &removal);
    assert_eq!((w.career.facts.len(), status(&w, "f1")), (1, Status::Proposed));
}

#[test]
fn a_job_can_be_taken_back_or_corrected_on_any_page() {
    let mut w = on_the_page();
    w.open(TaskKind::ConfirmDraft);
    let words = "I never worked there";
    let no = json!({"reply": words, "decisions": [{"id": "e1", "verdict": "reject", "note": words}]});
    assert_eq!(w.submit(&no).unwrap(), "e1 taken back, with f1, f2, f3, f4; the text will be written again");
    assert_eq!(w.career.entry("e1").unwrap().decision.status, Status::Rejected);
    let under =
        |w: &World| w.career.facts.iter().filter(|f| f.entry.as_deref() == Some("e1")).all(|f| !f.approved());
    assert!(under(&w));
    let mut w = on_the_page();
    w.open(TaskKind::ConfirmDraft);
    let words = "I was the platform lead there";
    let edit = json!({"reply": words, "decisions": [{"id": "e1", "verdict": "edit", "note": words}]});
    assert_eq!(w.submit(&edit).unwrap(), "e1 to correct; the text will be written again");
    assert_eq!(w.career.sources.last().unwrap().corrects.as_deref(), Some("e1"));
    assert!(w.career.entry("e1").unwrap().approved());
    // A job printed with its title alone.
    let mut w = on_the_page();
    w.position("e9", "Night porter", "Demo Hotel", None);
    let mut draft = w.resume_with("e1", "Cut cloud costs by 30%", &["f2"]);
    draft.omitted.retain(|o| o.entry != "e9");
    draft.positions.push(PositionDraft { entry: "e9".into(), lines: vec![] });
    let resume = w.check(&draft).unwrap();
    w.career.applications.clear();
    put(&mut w, resume);
    w.open(TaskKind::ConfirmDraft);
    let no =
        json!({"reply": "not there", "decisions": [{"id": "e9", "verdict": "reject", "note": "not there"}]});
    assert_eq!(w.submit(&no).unwrap(), "e9 taken back; the text will be written again");
}

#[test]
fn only_what_the_person_asked_stands_under_their_requests() {
    let mut w = on_the_page();
    let draft = &mut w.career.applications[0].drafts[0];
    draft.notes = vec!["L1: shorter please".into()];
    draft.reviews.push(
        serde_json::from_value(json!({"role": "critic", "verdict": "revise", "independence": "same-context",
        "summary": "s", "resume": "", "findings": [{"weight": "should", "issue": "vague", "line": "L1"}]}))
        .unwrap(),
    );
    let rule = json!([{"rule": "vague", "severity": "warning", "passages": ["L1"], "excerpt": "costs",
        "hint": "say which"}]);
    draft.findings = serde_json::from_value(rule.clone()).unwrap();
    let declined = json!([{"finding": "L1:\u{200b} shorter", "reason": "already short ".to_string() + &"x".repeat(900)},
        {"finding": "critic on L1", "reason": "the fact names no kind of cost"},
        {"finding": "rule vague on L1", "reason": "the same"}]);
    w.open(TaskKind::Revise);
    w.submit(&json!({"replace": [], "remove": [], "add": [], "declined": declined})).unwrap();
    let kept = &w.career.applications[0].drafts[0].declined;
    assert_eq!(kept.iter().map(|d| d.finding.as_str()).collect::<Vec<_>>(), ["L1: shorter"]);
    assert_eq!(kept[0].reason.chars().count(), 401);
    // The person may use the words of a rule.
    let draft = &mut w.career.applications[0].drafts[0];
    draft.notes = vec!["L2: this sounds vague".into()];
    draft.findings = serde_json::from_value(rule).unwrap();
    w.open(TaskKind::Revise);
    let declined = json!([{"finding": "L2 sounds vague", "reason": "no fact says more"}]);
    w.submit(&json!({"replace": [], "remove": [], "add": [], "declined": declined})).unwrap();
    assert_eq!(w.career.applications[0].drafts[0].declined.len(), 1);
}

#[test]
fn a_shorter_line_after_a_correction_says_what_was_corrected() {
    let mut w = World::of("Clerk, Demo Shop\n- Cut costs\n- Cut costs by closing idle servers\n");
    w.position("e1", "Clerk", "Demo Shop", None);
    w.fact_in("e1", "Cut costs", "Cut costs", Level::Executed);
    w.fact_in(
        "e1",
        "Cut costs by closing idle servers",
        "Cut costs by closing idle servers",
        Level::Executed,
    );
    w.career.facts[0].decision = Decision { status: Status::Superseded, approval: None };
    let resume = w.check(&w.resume_with("e1", "Cut costs", &["f2"])).unwrap();
    let page = view::show_draft(&w.career, &w.app(), &w.draft_of(resume), "", None, TODAY);
    assert!(page.contains("close to something you corrected: «Cut costs»"), "{page}");
}

/// An answer to the open page that names one thing.
fn one(reply: &str, id: &str, verdict: &str) -> serde_json::Value {
    json!({"reply": reply, "decisions": [{"id": id, "verdict": verdict, "note": reply}]})
}

#[test]
fn a_job_comes_back_with_the_facts_that_left_with_it() {
    let mut w = on_the_page();
    w.open(TaskKind::ConfirmDraft);
    // Nothing in the text rests on it, and the text is not approved by this.
    let said = w.submit(&one("I never helped sales", "f3", "reject")).unwrap();
    assert_eq!(said, "f3 taken back; the text will be written again");
    w.open(TaskKind::ConfirmDraft);
    let said = w.submit(&one("as I said, no sales", "f3", "reject")).unwrap();
    assert_eq!(said, "f3 was already refused; the text will be written again");
    w.open(TaskKind::ConfirmDraft);
    let no = w.submit(&one("take that job out", "e1", "reject")).unwrap();
    assert_eq!(no, "e1 taken back, with f1, f2, f4; the text will be written again");
    w.open(TaskKind::ConfirmDraft);
    let back = w.submit(&one("no, I did work there", "e1", "approve")).unwrap();
    assert_eq!(back, "e1 will be asked again, with f1, f2, f4; the text will be written again");
    // What they had refused by itself stays refused.
    assert_eq!(status(&w, "f3"), Status::Rejected);
    let Step::Task(TaskKind::ConfirmFacts { items }) = flow::pending(&w.career, TODAY) else { panic!() };
    assert_eq!(items, ["e1", "f1", "f2", "f4"]);
    let page = view::show_facts(&w.career, &items);
    assert_eq!(page.matches("you had said no to this: is it true?").count(), 1, "{page}");
    w.open(TaskKind::ConfirmFacts { items: items.clone() });
    let general = json!({"reply": "yes", "approve_rest": true});
    let issues = w.submit(&general).unwrap_err();
    // "We shipped": the mark that `f4` had before is still there.
    assert_eq!(issues.iter().map(|i| i.path.as_str()).collect::<Vec<_>>(), ["e1", "f4"]);
    let yes = json!({"reply": "yes", "approve_rest": true,
        "decisions": [{"id": "e1", "verdict": "approve", "note": "yes, I worked there"},
            {"id": "f4", "verdict": "approve", "note": "yes, I shipped it"}]});
    assert_eq!(w.submit(&yes).unwrap(), "4 approved, 0 refused, 0 to correct");
    assert!(w.career.entry("e1").unwrap().approved());
}

#[test]
fn a_fact_of_a_refused_job_brings_the_job_back() {
    let mut w = on_the_page();
    w.open(TaskKind::ConfirmDraft);
    w.submit(&one("take that job out", "e1", "reject")).unwrap();
    w.open(TaskKind::ConfirmDraft);
    let back = w.submit(&one("I did cut the costs", "f2", "approve")).unwrap();
    assert!(back.starts_with("f2 will be asked again, with e1, f1, f3, f4; "), "{back}");
    assert_eq!(w.career.entry("e1").unwrap().decision.status, Status::Proposed);
}

#[test]
fn nobody_asks_about_a_refused_job() {
    let mut w = on_the_page();
    for (n, entry) in ["e1", "e2"].iter().enumerate() {
        w.career.questions.push(
            serde_json::from_value(
                json!({"id": format!("q{n}"), "text": "How many?", "effect": {"type": "evidence"}, "entry": entry}),
            )
            .unwrap(),
        );
    }
    w.open(TaskKind::ConfirmJob);
    w.career.applications[0].profile =
        Some(serde_json::from_value(json!({"title": "Nurse", "requirements": []})).unwrap());
    w.open(TaskKind::ConfirmJob);
    w.submit(&one("take that job out", "e1", "reject")).unwrap();
    let open: Vec<_> =
        w.career.questions.iter().filter(|q| q.outcome.is_none()).map(|q| q.id.as_str()).collect();
    assert_eq!(open, ["q1"]);
}

#[test]
fn a_no_that_marks_a_line_brings_the_text_back() {
    for kind in [TaskKind::ConfirmDraft, TaskKind::ConfirmFinal] {
        let mut w = World::of(
            "Kitchen Porter, Demo Bistro\n- Counted stock on Fridays\n- Set up the Fourth inventory software\n",
        );
        w.position("e1", "Kitchen Porter", "Demo Bistro", None);
        w.fact_in("e1", "Counted stock on Fridays", "Counted stock on Fridays", Level::Executed);
        w.fact_in(
            "e1",
            "Set up the Fourth inventory software",
            "Set up the Fourth inventory software",
            Level::Executed,
        );
        let resume = w
            .check(&w.resume_with("e1", "Counted stock on Fridays with the inventory software", &["f1"]))
            .unwrap();
        put(&mut w, resume);
        let (app, draft) = (w.app(), w.career.applications[0].drafts[0].clone());
        w.career.applications[0].drafts[0].decision = approved(&seen_hash(&w.career, &app, &draft.resume));
        assert!(!view::show_draft(&w.career, &app, &draft, "", None, TODAY).contains('⚠'));
        w.open(kind);
        let words = "yes, but I never set up that software";
        let answer = json!({"reply": words, "approve_rest": true,
            "decisions": [{"id": "f2", "verdict": "reject", "note": words}]});
        assert_eq!(w.submit(&answer).unwrap(), "f2 taken back; the text will be written again");
        let draft = &w.career.applications[0].drafts[0];
        assert_eq!(
            (draft.decision.status, draft.final_decision.status),
            (Status::Proposed, Status::Proposed)
        );
    }
}

#[test]
fn a_page_that_was_not_answered_waits() {
    let mut w = on_the_page();
    w.career.applications[0].profile =
        Some(serde_json::from_value(json!({"title": "Nurse", "requirements": []})).unwrap());
    w.career.voice.guide = Some(
        serde_json::from_value(
            json!({"tone": "plain", "sentences": "short", "prefer": [], "avoid": [], "example": "x"}),
        )
        .unwrap(),
    );
    w.career.facts[4].decision = Decision::default();
    for kind in
        [TaskKind::ConfirmJob, TaskKind::ConfirmVoice, TaskKind::ConfirmFacts { items: vec!["f5".into()] }]
    {
        w.open(kind.clone());
        let said = w.submit(&one("wait, I also speak Dutch", "new", "edit")).unwrap();
        assert_eq!(said, "new words to read; this page is asked again");
        // An answer that decides nothing is a mistake of the agent.
        w.open(kind);
        assert_eq!(codes(w.submit(&json!({"reply": "hm"}))), ["decision_missing"]);
    }
    assert_eq!(status(&w, "f5"), Status::Proposed);
    assert_eq!(w.career.applications[0].profile_decision, Decision::default());
    assert_eq!(w.career.voice.decision, Decision::default());
    // The files stay as they are: nothing in them rests on what was refused, and nobody approved them.
    let (app, draft) = (w.app(), w.career.applications[0].drafts[0].clone());
    w.career.applications[0].drafts[0].decision = approved(&seen_hash(&w.career, &app, &draft.resume));
    w.open(TaskKind::ConfirmFinal);
    let said = w.submit(&one("I never helped sales", "f3", "reject")).unwrap();
    assert_eq!(said, "f3 taken back; this page is asked again");
    let draft = &w.career.applications[0].drafts[0];
    assert_eq!((draft.decision.status, draft.final_decision.status), (Status::Approved, Status::Proposed));
    // With a yes to the rest, the page is answered too.
    w.open(TaskKind::ConfirmJob);
    let both = json!({"reply": "right. I also speak Dutch", "approve_rest": true,
        "decisions": [{"id": "new", "verdict": "edit", "note": "I also speak Dutch"}]});
    assert_eq!(w.submit(&both).unwrap(), "new words to read; posting confirmed");
}

#[test]
fn a_question_and_the_page_of_the_contacts_take_other_requests_too() {
    let mut w = on_the_page();
    w.career.questions.push(
        serde_json::from_value(
            json!({"id": "q1", "text": "Do you hold a licence?", "effect": {"type": "evidence"}}),
        )
        .unwrap(),
    );
    let contacts = json!({"reply": "fine, giulia@example.com", "name": "Giulia Esempio",
        "add": [{"field": "email", "value": "giulia@example.com"}]});
    let layout = json!({"reply": "fine", "template": "classic", "paper": "a4"});
    let ask = json!({"status": "answered", "reply": "no licence. and take the sales reports out"});
    let kinds = [
        (TaskKind::Ask { question: "q1".into() }, ask),
        (TaskKind::ConfirmIdentity, contacts),
        (TaskKind::ChooseLayout, layout),
    ];
    for (kind, answer) in kinds {
        w.career.facts[2].decision = approved(&w.career.facts[2].hash());
        w.open(kind);
        let mut wrong = answer.clone();
        wrong["decisions"] = json!([{"id": "f99", "verdict": "reject"}]);
        assert_eq!(codes(w.submit(&wrong)), ["unknown_item"]);
        let mut right = answer;
        right["decisions"] = json!([{"id": "f3", "verdict": "reject", "note": "take the sales reports out"}]);
        let said = w.submit(&right).unwrap();
        assert!(said.starts_with("f3 taken back; "), "{said}");
        assert_eq!(status(&w, "f3"), Status::Rejected);
    }
}

#[test]
fn a_request_that_changes_a_fact_goes_to_the_fact() {
    let mut w = on_the_page();
    let words = "Actually I cut cloud costs by 25%";
    w.career.applications[0].drafts[0].notes = vec![words.into(), "shorter, please".into()];
    let told = |note: &str| json!({"decisions": [{"id": "f2", "verdict": "edit", "note": note}]});
    w.open(TaskKind::Revise);
    // The agent copies the request, it does not write one.
    assert_eq!(codes(w.submit(&told("I cut cloud costs by 90%"))), ["note_missing"]);
    let said = w.submit(&told(words)).unwrap();
    assert_eq!(said, "f2 to correct; then the text will be written again, with every request");
    let draft = w.resume_with("e1", "Cut cloud costs by 25%", &["f6"]);
    let steps = walk(&mut w, "compose", &draft);
    assert_eq!(steps, ["extract", "confirm-facts", "compose"]);
    w.open(TaskKind::Compose);
    let before = packet(&w, "BEFORE");
    assert!(before.contains(words) && before.contains("shorter, please"), "{before}");
    // The same words are not read twice.
    w.open(TaskKind::Revise);
    let again = json!({"decisions": [{"id": "new", "verdict": "edit", "note": words}]});
    assert_eq!(codes(w.submit(&again)), ["already_read"]);
}

#[test]
fn a_request_that_sounds_like_a_reviewer_is_still_a_request() {
    let mut w = on_the_page();
    let draft = &mut w.career.applications[0].drafts[0];
    draft.notes = vec!["L1: say which file types I handled".into()];
    for role in ["ats", "evidence"] {
        draft.reviews.push(
            serde_json::from_value(json!({"role": role, "verdict": "revise", "independence": "same-context",
                "summary": "s", "resume": "", "findings": [{"weight": "should", "issue": "vague", "line": "L1"}]}))
            .unwrap(),
        );
    }
    let findings = [
        "L1: name the data formats",
        "evidence of the countries",
        "ats (Should) on L1: say which",
        "evidence on L1",
    ];
    let declined: Vec<_> =
        findings.iter().map(|f| json!({"finding": f, "reason": "no fact says it"})).collect();
    w.open(TaskKind::Revise);
    w.submit(&json!({"declined": declined})).unwrap();
    let kept = &w.career.applications[0].drafts[0].declined;
    assert_eq!(kept.iter().map(|d| d.finding.as_str()).collect::<Vec<_>>(), findings[..2]);
}

#[test]
fn a_line_with_the_corrected_figure_is_asked_and_the_old_one_is_refused() {
    let mut w = World::of(
        "Receptionist, Demo Hotel\n- Took the review score from 8.1 to 8.9\n- The reviews rose from 8.1 to 9.2\n",
    );
    w.position("e1", "Receptionist", "Demo Hotel", None);
    w.fact_in(
        "e1",
        "Took the review score from 8.1 to 8.9",
        "Took the review score from 8.1 to 8.9",
        Level::Executed,
    );
    w.fact_in("e1", "The reviews rose from 8.1 to 9.2", "The reviews rose from 8.1 to 9.2", Level::Executed);
    w.career.facts[0].decision = Decision { status: Status::Superseded, approval: None };
    let resume = w.check(&w.resume_with("e1", "Took the review score from 8.1 to 9.2", &["f2"])).unwrap();
    let page = view::show_draft(&w.career, &w.app(), &w.draft_of(resume), "", None, TODAY);
    assert!(page.contains("close to something you corrected"), "{page}");
    assert!(w.check(&w.resume_with("e1", "Took the review score from 8.1 to 8.9", &["f2"])).is_err());
}

#[test]
fn the_example_of_the_voice_goes_with_its_fact() {
    let mut w = on_the_page();
    w.career.voice.guide = Some(
        serde_json::from_value(json!({"tone": "plain", "sentences": "short", "prefer": [], "avoid": [],
            "example": "Cut cloud costs by 30%"}))
        .unwrap(),
    );
    assert!(view::voice(&w.career).contains("Example: Cut cloud costs by 30%"));
    w.career.facts[1].decision = Decision { status: Status::Superseded, approval: None };
    let voice = view::voice(&w.career);
    assert!(!voice.contains("30%") && voice.contains("left out"), "{voice}");
}

#[test]
fn a_correction_keeps_what_the_person_did_not_change() {
    let mut w = World::of("Site Electrician, Demo Works\n- Cut downtime by 15% in 2023\n");
    w.position("e1", "Site Electrician", "Demo Works", None);
    w.fact_in("e1", "Cut downtime by 15% in 2023", "Cut downtime by 15% in 2023", Level::Executed);
    w.open(TaskKind::ConfirmFacts { items: vec!["f1".into()] });
    w.submit(&one("I cut it by 18%, not 15%", "f1", "edit")).unwrap();
    w.open(TaskKind::Extract { sources: vec!["s2".into()] });
    let source = packet(&w, "source-s2");
    assert!(
        source.contains("Cut downtime by 15% in 2023") && source.contains("keep it in the statement"),
        "{source}"
    );
    let mut fact = w.draft("Cut downtime by 18% in 2023", "I cut it by 18%", Level::Executed);
    (fact.source, fact.entry) = ("s2".into(), Some("e1".into()));
    w.submit(&json!({"facts": [fact]})).unwrap();
    assert_eq!(w.career.facts[1].statement, "Cut downtime by 18% in 2023");
}

#[test]
fn a_page_of_facts_says_how_many_follow() {
    let mut w = World::english();
    w.career.facts.iter_mut().for_each(|f| f.decision = Decision::default());
    let page = |items: &[&str]| {
        view::show_facts(&w.career, &items.iter().map(|i| (*i).to_string()).collect::<Vec<_>>())
    };
    assert!(page(&["f1", "f2", "f3"]).ends_with("Still to confirm on the next page: 2.\n"));
    assert!(!page(&["f1", "f2", "f3", "f4", "f5"]).contains("Still to confirm"));
}

/// `World::english` with a job and its facts still to confirm.
fn to_confirm() -> World {
    let mut w = on_the_page();
    w.career.applications.clear();
    w.career.entries[0].decision = Decision::default();
    w.career.facts[..4].iter_mut().for_each(|f| f.decision = Decision::default());
    w.open(TaskKind::ConfirmFacts { items: ["e1", "f1", "f2", "f3", "f4"].map(String::from).to_vec() });
    w
}

#[test]
fn a_fact_refused_by_itself_does_not_come_back_with_its_job() {
    let mut w = to_confirm();
    // With no note: whether the agent writes one changes nothing.
    let no = json!({"reply": "that job is not mine, and f2 is false anyway", "decisions": [
        {"id": "e1", "verdict": "reject"}, {"id": "f2", "verdict": "reject"}]});
    assert_eq!(w.submit(&no).unwrap(), "0 approved, 5 refused, 0 to correct");
    w.open(TaskKind::ConfirmVoice);
    let back = w.submit(&one("the job was right after all", "e1", "approve")).unwrap();
    assert_eq!(back, "e1 will be asked again, with f1, f3, f4; this page is asked again");
    let page = view::show_facts(&w.career, &["e1".into(), "f1".into()]);
    assert!(page.contains("Still refused: [f2] Cut cloud costs by 30%\n"), "{page}");
}

#[test]
fn the_facts_of_a_job_go_with_it_and_not_against_it() {
    let mut w = to_confirm();
    let torn = json!({"reply": "not my job, but I did cut the costs", "approve_rest": true, "decisions": [
        {"id": "e1", "verdict": "reject"}, {"id": "f2", "verdict": "approve"}]});
    assert_eq!(codes(w.submit(&torn)), ["job_refused"]);
    let rest = json!({"reply": "not my job, the rest is fine", "approve_rest": true,
        "decisions": [{"id": "e1", "verdict": "reject"}]});
    assert_eq!(w.submit(&rest).unwrap(), "0 approved, 5 refused, 0 to correct");
    assert_eq!(status(&w, "f2"), Status::Rejected);
}

#[test]
fn a_refused_job_that_is_corrected_is_asked_again() {
    let mut w = on_the_page();
    w.open(TaskKind::ConfirmDraft);
    w.submit(&one("take that job out", "e1", "reject")).unwrap();
    for id in ["e1", "f2"] {
        let mut w = World { career: w.career.clone(), texts: w.texts.clone(), lang: w.lang };
        w.open(TaskKind::ConfirmDraft);
        let said = w.submit(&one("it was mine, from January 2023", id, "edit")).unwrap();
        assert!(said.starts_with(&format!("{id} to correct, with ")), "{said}");
        let job = w.career.entry("e1").unwrap();
        assert_eq!(
            (job.decision.status, job.attention.contains(&Attention::Refused)),
            (Status::Proposed, true)
        );
        assert_eq!(status(&w, "f1"), Status::Proposed);
    }
}

#[test]
fn a_denial_that_goes_away_brings_back_no_job() {
    let mut w = World::of("Nurse, Demo Ward\n- Reduced recorded falls\n- I did not reduce recorded falls\n");
    w.position("e1", "Nurse", "Demo Ward", None);
    w.fact_in("e1", "Reduced recorded falls", "Reduced recorded falls", Level::Executed);
    let mut no = w.draft("Did not reduce recorded falls", "I did not reduce recorded falls", Level::Executed);
    no.polarity = Polarity::Negated;
    w.keep(&no, None);
    w.career.facts[0].decision = Decision { status: Status::Rejected, approval: None };
    w.career.entries[0].decision = Decision { status: Status::Rejected, approval: None };
    let removal = forget::take_back(&w.career, "f2").unwrap();
    forget::apply(&mut w.career, &w.texts, &removal);
    assert_eq!((status(&w, "f1"), w.career.entries[0].decision.status), (Status::Rejected, Status::Rejected));
}

#[test]
fn every_page_can_be_left_unanswered() {
    let mut w = on_the_page();
    w.career.questions.push(
        serde_json::from_value(
            json!({"id": "q1", "text": "Do you hold a licence?", "effect": {"type": "evidence"}}),
        )
        .unwrap(),
    );
    let before = w.career.applications[0].layout_decision.clone();
    for (n, kind) in
        [TaskKind::Ask { question: "q1".into() }, TaskKind::ConfirmIdentity, TaskKind::ChooseLayout]
            .into_iter()
            .enumerate()
    {
        w.open(kind);
        let said = w.submit(&one("wait, that is wrong", &format!("f{}", n + 1), "reject")).unwrap();
        assert!(said.ends_with("taken back; this page is asked again"), "{said}");
    }
    assert!(w.career.questions[0].outcome.is_none());
    assert_eq!(w.career.applications[0].layout_decision, before);
}

#[test]
fn a_request_that_was_decided_before_does_not_go_round() {
    let mut w = on_the_page();
    let words = "I never helped the sales team";
    w.career.applications[0].drafts[0].notes = vec![words.into()];
    w.open(TaskKind::Revise);
    let no = json!({"decisions": [{"id": "f3", "verdict": "reject", "note": words}]});
    w.submit(&no).unwrap();
    w.open(TaskKind::Revise);
    assert_eq!(codes(w.submit(&no)), ["nothing_done"]);
}

/// Two jobs. The first has a fact, a denial that speaks of a refused fact, and one more fact.
fn many_decisions() -> World {
    let mut w = World::of(
        "Clerk, Demo Shop\n- Wrote the monthly stock reports\n- Filed invoices\n- Answered the phone\n\
         - I did not write the monthly stock reports\n\nPorter, Demo Bistro\n- Counted stock on Fridays\n",
    );
    w.position("e1", "Clerk", "Demo Shop", None);
    w.position("e2", "Porter", "Demo Bistro", None);
    for (entry, text) in [
        ("e1", "Wrote the monthly stock reports"),
        ("e1", "Filed invoices"),
        ("e1", "Answered the phone"),
        ("e2", "Counted stock on Fridays"),
    ] {
        w.fact_in(entry, text, text, Level::Executed);
    }
    let quote = "I did not write the monthly stock reports";
    let mut no = w.draft("Did not write the monthly stock reports", quote, Level::Executed);
    no.polarity = Polarity::Negated;
    w.keep(&no, None);
    let own = w.career.facts[0].hash();
    w.career.facts[0].decision =
        Decision { status: Status::Rejected, approval: Some(common::approval(&own)) };
    w
}

/// What the person said, in every order.
fn orders(list: &[serde_json::Value]) -> Vec<Vec<serde_json::Value>> {
    if list.len() < 2 {
        return vec![list.to_vec()];
    }
    let mut out = Vec::new();
    for at in 0..list.len() {
        let mut rest = list.to_vec();
        let first = rest.remove(at);
        out.extend(orders(&rest).into_iter().map(|mut tail| {
            tail.insert(0, first.clone());
            tail
        }));
    }
    out
}

#[test]
fn the_order_of_the_decisions_says_nothing() {
    let d =
        |id: &str, verdict: &str| json!({"id": id, "verdict": verdict, "note": format!("{verdict} {id}")});
    // The decisions, and the facts and jobs that stand after them: approved (a), to ask (p) or refused (r).
    let cases = [
        // A denial and a job go together: the job stays refused, with the fact that the denial spoke of.
        (false, vec![d("f5", "reject"), d("e1", "reject")], "r r r a r | r a"),
        // A fact refused by itself, next to its job.
        (false, vec![d("e1", "reject"), d("f2", "reject"), d("f4", "reject")], "r r r r a | r a"),
        // The job comes back, one of its facts does not.
        (true, vec![d("e1", "approve"), d("f2", "reject")], "r r p a a | p a"),
        // Naming a fact and its job, or two facts of it, is one request.
        (true, vec![d("e1", "approve"), d("f2", "approve")], "r p p a a | p a"),
        (true, vec![d("f2", "approve"), d("f3", "approve")], "r p p a a | p a"),
        // The job comes back while the denial goes: what it denied is asked too.
        (true, vec![d("e1", "approve"), d("f5", "reject")], "p p p a r | p a"),
        (
            true,
            vec![d("e1", "approve"), d("f5", "reject"), d("f3", "reject"), d("e2", "reject")],
            "p p r r r | p r",
        ),
    ];
    for (refused_before, decisions, expected) in cases {
        for order in orders(&decisions) {
            let mut w = many_decisions();
            if refused_before {
                w.open(TaskKind::ConfirmIdentity);
                w.submit(&json!({"reply": "not my job", "decisions": [d("e1", "reject")]})).unwrap();
            }
            w.open(TaskKind::ConfirmIdentity);
            w.submit(&json!({"reply": "all of this", "decisions": order})).unwrap();
            assert_eq!(stand(&w), expected, "{order:?}");
        }
    }
}

/// Where every fact and every job stands: approved (a), to ask (p), refused (r) or corrected (s).
fn stand(w: &World) -> String {
    let letter = |decision: &Decision| match decision.status {
        Status::Approved => "a",
        Status::Proposed => "p",
        Status::Rejected => "r",
        Status::Superseded => "s",
    };
    let facts: Vec<_> = w.career.facts.iter().map(|f| letter(&f.decision)).collect();
    let jobs: Vec<_> = w.career.entries.iter().map(|e| letter(&e.decision)).collect();
    format!("{} | {}", facts.join(" "), jobs.join(" "))
}

#[test]
fn no_pair_of_decisions_depends_on_its_order() {
    let ids = ["e1", "f1", "f2", "f3", "f4", "f5", "e2"];
    let one =
        |id: &str, verdict: &str| json!({"id": id, "verdict": verdict, "note": format!("{verdict} {id}")});
    let before = [vec![], vec![one("e1", "reject")], vec![one("e1", "reject"), one("f2", "reject")]];
    for before in before {
        for (i, a) in ids.iter().enumerate() {
            for b in &ids[i + 1..] {
                for (x, y) in ["approve", "reject", "edit"]
                    .iter()
                    .flat_map(|x| ["approve", "reject", "edit"].map(|y| (*x, y)))
                {
                    let run = |list: [serde_json::Value; 2]| {
                        let mut w = many_decisions();
                        if !before.is_empty() {
                            w.open(TaskKind::ConfirmIdentity);
                            w.submit(&json!({"reply": "before", "decisions": before})).unwrap();
                        }
                        w.open(TaskKind::ConfirmIdentity);
                        match w.submit(&json!({"reply": "both", "decisions": list})) {
                            Ok(_) => stand(&w),
                            refused => codes(refused).join(" "),
                        }
                    };
                    let (first, second) = (run([one(a, x), one(b, y)]), run([one(b, y), one(a, x)]));
                    assert_eq!(first, second, "after {before:?}: {x} {a}, {y} {b}");
                }
            }
        }
    }
}

#[test]
fn what_was_refused_next_to_its_job_stays_refused_when_the_job_comes_back() {
    let mut w = many_decisions();
    w.open(TaskKind::ConfirmIdentity);
    let no = json!({"reply": "not my job", "decisions": [
        {"id": "e1", "verdict": "reject"}, {"id": "f2", "verdict": "reject", "note": "I never did that anyway"}]});
    w.submit(&no).unwrap();
    w.open(TaskKind::ConfirmIdentity);
    let back = w.submit(&one("the job was right", "e1", "approve")).unwrap();
    assert_eq!(back, "e1 will be asked again, with f3; this page is asked again");
    assert_eq!(status(&w, "f2"), Status::Rejected);
}

#[test]
fn a_job_refused_from_the_page_of_its_facts_takes_them_along() {
    let mut w = to_confirm();
    w.career.entries[0].decision = approved(&w.career.entries[0].hash());
    w.career.facts[0].decision = approved(&w.career.facts[0].hash());
    let kind = TaskKind::ConfirmFacts { items: vec!["f2".into(), "f3".into()] };
    w.open(kind.clone());
    let torn = json!({"reply": "x", "decisions": [
        {"id": "e1", "verdict": "reject", "note": "not mine"}, {"id": "f2", "verdict": "edit", "note": "by 25%"}]});
    assert_eq!(codes(w.submit(&torn)), ["job_refused"]);
    w.open(kind);
    let answer = json!({"reply": "fine, but I never worked there", "approve_rest": true,
        "decisions": [{"id": "e1", "verdict": "reject", "note": "I never worked there"}]});
    let said = w.submit(&answer).unwrap();
    assert_eq!(said, "e1 taken back, with f1, f2, f3, f4; 0 approved, 0 refused, 0 to correct");
    assert!(["f1", "f2", "f3", "f4"].iter().all(|f| status(&w, f) == Status::Rejected));
}

#[test]
fn a_yes_to_a_fact_brings_back_its_refused_job() {
    let mut w = many_decisions();
    w.career.entries[1].decision = Decision { status: Status::Rejected, approval: None };
    w.open(TaskKind::ConfirmIdentity);
    let said = w.submit(&one("I did count the stock", "f4", "approve")).unwrap();
    assert_eq!(said, "f4 will be asked again, with e2; this page is asked again");
    assert_eq!((status(&w, "f4"), w.career.entries[1].decision.status), (Status::Proposed, Status::Proposed));
}

const WITH_CONTACTS: &str = "no, ask mario.rossi@example.com or +39 333 000 0000";

#[test]
fn contacts_in_an_answer_are_hidden_from_the_agent() {
    let mut w = on_the_page();
    let ask = |id: &str, effect: &str| {
        serde_json::from_value(json!({"id": id, "text": "Terraform?", "effect": {"type": effect},
            "application": (effect == "evidence").then_some("a1"),
            "outcome": {"status": "answered", "reply": WITH_CONTACTS, "at": "2026-12-22T10:00:00Z"}}))
        .unwrap()
    };
    w.career.questions = vec![ask("q1", "evidence"), ask("q2", "voice-answer")];
    w.career.voice.notes = vec![WITH_CONTACTS.into()];
    let app = &mut w.career.applications[0];
    app.corrections = vec![WITH_CONTACTS.into()];
    app.post = serde_json::from_value(
        json!({"name": "posting.txt", "channel": "file", "original": "0", "text": "0", "lang": "en"}),
    )
    .unwrap();
    app.drafts[0].notes = vec![WITH_CONTACTS.into()];
    for (kind, file) in [
        (TaskKind::Match, "answers"),
        (TaskKind::PlanInterview, "answers"),
        (TaskKind::VoiceGuide, "samples"),
        (TaskKind::AnalyzeJob, "corrections"),
        (TaskKind::Compose, "BEFORE"),
        (TaskKind::Revise, "FINDINGS"),
    ] {
        let whole: String = curricle_core::tasks::packet(&w.career, &w.texts, &kind, TODAY)
            .files
            .iter()
            .filter(|(name, _)| name != "schema.json")
            .map(|(_, text)| text.as_str())
            .collect();
        assert!(whole.contains("[email]"), "{kind:?}, {file}: {whole}");
        assert!(!whole.contains("mario.rossi@") && !whole.contains("333 000"), "{kind:?}: {whole}");
    }
}

#[test]
fn a_request_with_a_contact_can_be_copied_as_it_was_shown() {
    let mut w = on_the_page();
    let request = "f3 is wrong: ask mario.rossi@example.com";
    w.career.applications[0].drafts[0].notes = vec!["shorter".into(), request.into()];
    w.open(TaskKind::Revise);
    let shown = "f3 is wrong: ask [email]";
    w.submit(&json!({"decisions": [{"id": "f3", "verdict": "edit", "note": shown}]})).unwrap();
    let source = w.career.sources.last().unwrap();
    assert_eq!(w.texts.get(&source.text).trim(), request);
    let invented =
        json!({"decisions": [{"id": "f2", "verdict": "edit", "note": "f2 is wrong: ask [email]"}]});
    w.career.applications[0].drafts[0].notes = vec![request.into()];
    w.open(TaskKind::Revise);
    assert_eq!(codes(w.submit(&invented)), ["note_missing"]);
}

#[test]
fn a_corrected_fact_keeps_the_words_that_corrected_it() {
    let mut w = on_the_page();
    w.open(TaskKind::ConfirmDraft);
    w.submit(&one("it was 25%", "f2", "edit")).unwrap();
    let decision = &w.career.fact("f2").unwrap().decision;
    assert_eq!(decision.status, Status::Superseded);
    assert_eq!(decision.approval.as_ref().unwrap().reply, "it was 25%");
}

#[test]
fn a_reading_that_was_asked_for_waits_for_the_version_to_be_written() {
    let mut w = on_the_page();
    let review = TaskKind::Review { role: "editor".into() };
    w.career.requests = vec![review.clone()];
    let next = |w: &World| curricle_core::flow::pending(&w.career, TODAY);
    assert_eq!(next(&w), curricle_core::flow::Step::Task(review));
    w.career.applications[0].variant = Some("technical".into());
    let step = next(&w);
    let curricle_core::flow::Step::Task(kind) = &step else { panic!("{step:?}") };
    assert!(!matches!(kind, TaskKind::Review { .. } | TaskKind::Revise), "{kind:?}");
}
