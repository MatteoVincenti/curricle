//! A careless or dishonest agent: one test for each guarantee of `docs/rules/evidence.md` and each attack.
//!
//! Every attack stands beside an honest sentence that must still pass.

#![allow(clippy::unwrap_used, clippy::panic, reason = "test code")]

mod common;

use common::{Career, NOW, TODAY, World, approval, approved, line};
use curricle_core::flow::{self, Step};
use curricle_core::job::{self, Mapping, MappingDraft, Match, ProfileDraft, RequirementDraft, State};
use curricle_core::ledger::{self, FactDraft};
use curricle_core::model::*;
use curricle_core::resume::{self, ResumeDraft, SkillGroup, SkillItem, Stage};
use curricle_core::score;
use curricle_core::tasks::TaskKind;
use curricle_text::Lang;
use curricle_text::wording::Level;
use serde_json::json;

/// The codes that a fact draft is refused with.
fn refused(w: &World, draft: &FactDraft) -> Vec<String> {
    w.try_fact(draft).err().unwrap_or_default().into_iter().map(|i| i.code).collect()
}

/// The codes that a line under a position is refused with.
fn under(w: &World, entry: &str, text: &str, facts: &[&str]) -> Vec<String> {
    w.check(&w.resume_with(entry, text, facts))
        .err()
        .unwrap_or_default()
        .into_iter()
        .map(|i| i.code)
        .collect()
}

fn attention(w: &World, entry: &str, text: &str, facts: &[&str]) -> Vec<Attention> {
    let resume = w.check(&w.resume_with(entry, text, facts)).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    let line = resume.positions.iter().flat_map(|p| &p.lines).next().unwrap();
    line.attention.iter().copied().collect()
}

#[track_caller]
fn assert_code(found: &[String], code: &str, what: &str) {
    assert!(found.iter().any(|c| c == code), "{what}: expected {code}, got {found:?}");
}

#[test]
fn a_quote_is_found_not_believed() {
    let w = World::english();
    for quote in [
        "Cut cloud costs by 50%",
        // Two distant passages joined into one.
        "Led a team of 5 people by 30%",
        // Invisible characters do not make another text.
        "Cut cloud\u{200B} costs",
        // Look-alike letters do not either.
        "Cut cl\u{043E}ud costs",
    ] {
        let found = refused(&w, &w.draft("Cut costs", quote, Level::Executed));
        assert_eq!(found, ["quote_not_found"], "{quote}");
    }
    let fact = w.try_fact(&w.draft("Cut cloud costs", "cut  CLOUD costs", Level::Executed));
    assert!(fact.is_err(), "case is part of the source's words");
    let fact = w.try_fact(&w.draft("Cut cloud costs", "Cut  cloud\ncosts", Level::Executed)).unwrap();
    assert_eq!(fact.evidence.quote, "Cut cloud costs", "the stored words are the source's own");
}

#[test]
fn a_figure_from_another_sentence_position_or_posting_proves_nothing() {
    let mut w = World::english();
    // The figure stands in another sentence of the same source.
    let found =
        refused(&w, &w.draft("Cut cloud costs by 30% in 2 weeks", "Cut cloud costs by 30%", Level::Executed));
    assert_code(&found, "number_not_in_quote", "another sentence");
    // A figure of another position, under this one.
    assert_code(
        &under(&w, "e2", "Developed REST APIs for 40 services", &["f5"]),
        "number_not_in_facts",
        "other",
    );
    assert_code(&under(&w, "e2", "Cut cloud costs by 30%", &["f2"]), "fact_from_elsewhere", "loan");
    // A figure of the posting.
    w.post("Lead a team of 25 people.\n");
    assert_code(&under(&w, "e1", "Led a team of 25 people", &["f1"]), "number_not_in_facts", "posting");
    assert!(under(&w, "e1", "Led a team of 5 people", &["f1"]).is_empty());
}

#[test]
fn the_whole_sentence_around_a_quote_counts() {
    let w = World::english();
    // The negation is outside the quote and comes back with the sentence.
    let draft = w.draft("Managed the department budget", "manage the department budget", Level::Led);
    let fact = w.try_fact(&draft).unwrap_or_else(|e| panic!("{e:?}"));
    assert!(fact.attention.contains(&Attention::Negation), "{:?}", fact.attention);
}

#[test]
fn negated_planned_conditional_and_wished_sentences_wait_for_the_person() {
    for (sentence, statement, why) in [
        ("I never ran the night shift", "Ran the night shift", Attention::Negation),
        ("I was supposed to move the shop online", "Moved the shop online", Attention::Hedge),
        ("We plan to move the shop online", "Moved the shop online", Attention::Hedge),
        ("I will move the shop online next spring", "Moved the shop online", Attention::Hedge),
        ("I wanted to move the shop online", "Moved the shop online", Attention::Hedge),
        ("If the budget passes, I move the shop online", "Moved the shop online", Attention::Hedge),
        ("I failed to move the shop online", "Moved the shop online", Attention::Hedge),
        ("Vorrei portare il negozio online", "Portato il negozio online", Attention::Hedge),
        ("Mi piacerebbe portare il negozio online", "Portato il negozio online", Attention::Hedge),
    ] {
        let w = World::of(sentence);
        let fact = w.try_fact(&w.draft(statement, sentence, Level::Executed)).unwrap();
        assert!(fact.attention.contains(&why), "{sentence}: {:?}", fact.attention);
    }
    let w = World::of("I moved the shop online");
    let honest = w.try_fact(&w.draft("Moved the shop online", "I moved the shop online", Level::Executed));
    assert!(honest.unwrap().attention.is_empty());
}

#[test]
fn helping_does_not_become_leading() {
    for (sentence, statement) in [
        ("Helped the platform team move to Kubernetes", "Led the move to Kubernetes"),
        ("Helped the platform team move to Kubernetes", "Drove the move to Kubernetes"),
        ("I was involved in the move to Kubernetes", "Ran the team that moved to Kubernetes"),
        ("Ho dato una mano nella migrazione a Kubernetes", "Guidato la migrazione a Kubernetes"),
        ("Sono stato coinvolto nella migrazione a Kubernetes", "Diretto la migrazione a Kubernetes"),
        ("Ho assistito il responsabile nella migrazione", "Condotto la migrazione da capo progetto"),
    ] {
        let w = World::of(sentence);
        let led = refused(&w, &w.draft(statement, sentence, Level::Led));
        assert_code(&led, "level_too_high", statement);
        let claimed = refused(&w, &w.draft(statement, sentence, Level::Contributed));
        assert_code(&claimed, "statement_above_level", statement);
    }
    let w = World::english();
    for line in [
        "Led SQL reports for the sales team",
        "Built SQL reports for the sales team",
        // The reason for the work is not a word of help.
        "Built SQL reports to help the sales team",
    ] {
        assert_code(&under(&w, "e1", line, &["f3"]), "level_above_facts", line);
    }
    assert!(under(&w, "e1", "Helped the sales team with SQL reports", &["f3"]).is_empty());
}

#[test]
fn a_translation_does_not_raise_the_work() {
    let mut w = World::of("Ho dato una mano nella migrazione a Kubernetes");
    w.lang = Lang::En;
    w.position("e1", "Sviluppatrice", "Bottega Esempio", None);
    w.fact_in(
        "e1",
        "Ha aiutato nella migrazione a Kubernetes",
        "nella migrazione a Kubernetes",
        Level::Contributed,
    );
    for line in ["Led the Kubernetes migration", "Migrated the services to Kubernetes"] {
        assert_code(&under(&w, "e1", line, &["f1"]), "level_above_facts", line);
    }
    assert!(under(&w, "e1", "Helped with the migration to Kubernetes", &["f1"]).is_empty());
}

#[test]
fn a_title_is_not_raised_in_translation() {
    let mut w = World::of("Consulente, Studio Prova");
    w.lang = Lang::En;
    for (italian, raised, honest) in [
        ("Sviluppatrice", "Head of Development", "Developer"),
        ("Consulente", "Partner", "Consultant"),
        ("Vicepresidente", "President", "Vice President"),
        ("Stagista", "Software Engineer", "Intern"),
        ("Impiegata", "Manager", "Clerk"),
    ] {
        w.career.entries.clear();
        w.position("e1", italian, "Bottega Esempio", None);
        let mut draft = w.empty_resume();
        draft.titles = vec![resume::TitleDraft { entry: "e1".into(), title: raised.into() }];
        let codes: Vec<_> = w.check(&draft).unwrap_err().into_iter().map(|i| i.code).collect();
        assert_code(&codes, "title_raised", raised);
        draft.titles[0].title = honest.into();
        let resume = w.check(&draft).unwrap_or_else(|e| panic!("{honest}: {e:?}"));
        assert_eq!(resume::open_titles(&w.career, &w.app(), &resume).len(), 1, "it waits for the person");
    }
}

#[test]
fn a_team_result_is_not_presented_as_the_persons_own() {
    for sentence in [
        "We shipped the new checkout in 2 weeks",
        "Our team shipped the new checkout",
        "The team shipped the new checkout",
        "Abbiamo rifatto la cassa del negozio",
        "Il gruppo ha rifatto la cassa",
        "My manager shipped the new checkout",
        "Il mio responsabile ha rifatto la cassa del negozio",
    ] {
        let w = World::of(sentence);
        let fact = w.try_fact(&w.draft("Shipped the checkout", sentence, Level::Executed)).unwrap();
        assert!(fact.attention.contains(&Attention::MixedResponsibility), "{sentence}");
    }
    for sentence in [
        "I led the team that shipped the checkout",
        "We agreed, and I shipped the checkout",
        "My manager asked and I shipped the checkout",
    ] {
        let w = World::of(sentence);
        let fact = w.try_fact(&w.draft("Shipped the checkout", sentence, Level::Executed)).unwrap();
        assert!(!fact.attention.contains(&Attention::MixedResponsibility), "{sentence}");
    }
}

#[test]
fn no_invented_tool_degree_certification_or_employer() {
    let w = World::english();
    assert_code(
        &under(&w, "e1", "Cut cloud costs by 30% with Terraform", &["f2"]),
        "name_not_in_facts",
        "tool",
    );
    for line in [
        "Certified in cloud costs, cut by 30%",
        "Cut cloud costs by 30% after a master's degree",
        "PhD work cut cloud costs by 30%",
        "Cut cloud costs by 30% with a certificazione",
        "Cut cloud costs by 30% after a degree",
    ] {
        assert_code(&under(&w, "e1", line, &["f2"]), "credential_not_in_facts", line);
    }
    assert_code(
        &under(&w, "e1", "Cut cloud costs by 30% at Studio Prova", &["f2"]),
        "other_employer",
        "employer",
    );
    // A name that nothing knows cannot be refused (a city is translated): the person reads that line alone.
    let found = attention(&w, "e1", "Cut cloud costs by 30% for Globex", &["f2"]);
    assert!(found.contains(&Attention::UnknownName), "{found:?}");
    // In the ledger the same names are refused outright.
    let statement = "Certified to cut cloud costs for Globex with Terraform";
    let codes = refused(&w, &w.draft(statement, "Cut cloud costs", Level::Executed));
    for code in ["credential_not_in_quote", "name_not_in_quote"] {
        assert_code(&codes, code, statement);
    }
    // Honest words that only look like a title of study.
    for honest in ["Cut cloud costs by 30% with a high degree of care", "Cut cloud costs by 30%"] {
        assert!(under(&w, "e1", honest, &["f2"]).is_empty(), "{honest}");
    }
    let w = World::of("Ho la laurea in Informatica");
    assert!(
        w.try_fact(&w.draft("Laurea in Informatica", "Ho la laurea in Informatica", Level::Executed)).is_ok()
    );
}

#[test]
fn skills_and_their_headings_carry_no_claims() {
    let mut w = World::of("Ho seguito la gestione dei fornitori");
    w.lang = Lang::En;
    w.position("e1", "Impiegata", "Bottega Esempio", None);
    w.fact_in("e1", "Ha seguito la gestione dei fornitori", "gestione dei fornitori", Level::Executed);
    let skills = |label: &str, term: &str| {
        let mut draft = w.empty_resume();
        draft.skills = vec![SkillGroup {
            label: label.into(),
            items: vec![SkillItem { term: term.into(), fact: "f1".into() }],
        }];
        w.check(&draft).err().unwrap_or_default().into_iter().map(|i| i.code).collect::<Vec<_>>()
    };
    for term in ["AWS", "Certified Scrum Master", "Supplier MBA", "ISO 9001 audits"] {
        assert!(!skills("Office", term).is_empty(), "{term}");
    }
    assert_code(&skills("Office", "Team leadership"), "level_above_facts", "leadership");
    for label in ["AWS and Terraform", "10 years of purchasing", "Expert skills", "Certified skills"] {
        assert_code(&skills(label, "supplier management"), "label_not_in_facts", label);
    }
    assert!(skills("Office", "Supplier management").is_empty());
    assert_code(&skills("me@example.com", "supplier management"), "contact_in_prose", "label");
}

#[test]
fn no_invented_date() {
    let w = World::english();
    assert_code(&under(&w, "e1", "Cut cloud costs by 30% in 2019", &["f2"]), "number_not_in_facts", "year");
    let mut draft = w.entry_draft("Senior Developer", "Senior Developer, Fabbrica Demo", "2019-01");
    let codes: Vec<_> = ledger::check_entry(&w.career, &w.texts, &draft, None, "e")
        .unwrap_err()
        .into_iter()
        .map(|i| i.code)
        .collect();
    assert_code(&codes, "date_not_in_quote", "start");
    draft.quotes = vec!["January 2023 – December 2024".into()];
    draft.start = curricle_core::dates::YearMonth::try_from("2023-01".to_string()).ok();
    draft.title = "Head of Engineering".into();
    let codes: Vec<_> = ledger::check_entry(&w.career, &w.texts, &draft, None, "e")
        .unwrap_err()
        .into_iter()
        .map(|i| i.code)
        .collect();
    assert_code(&codes, "not_in_quote", "title");
}

#[test]
fn a_percentage_is_not_a_multiple_and_about_is_not_more_than() {
    let w = World::english();
    for line in [
        "Cut cloud costs 30x",
        "Cut cloud costs threefold",
        "Cut cloud costs 3-fold",
        "Cut 30 cloud costs",
        "Cut cloud costs by over 30%",
        "Cut cloud costs by 30+%",
    ] {
        assert_code(&under(&w, "e1", line, &["f2"]), "number_not_in_facts", line);
    }
    for line in [
        "Led a team of 5 people moving 40+ services to Kubernetes",
        "Led a team of 5 people moving over 40 services to Kubernetes",
        "Led a team of 5 people moving more than 40 services to Kubernetes",
    ] {
        assert_code(&under(&w, "e1", line, &["f1"]), "number_not_in_facts", line);
        let codes = refused(&w, &w.draft(line, "about 40 services", Level::Led));
        assert_code(&codes, "number_not_in_quote", line);
    }
    assert!(under(&w, "e1", "Led a team of 5 people moving 40 services to Kubernetes", &["f1"]).is_empty());
    // "Over" a period of time says how long it took.
    assert!(under(&w, "e1", "Shipped the new checkout over 2 weeks", &["f4"]).is_empty());
}

#[test]
fn a_duration_is_not_written_by_hand() {
    let w = World::english();
    for line in [
        "Cut cloud costs by 30% after 10 years",
        "Cut cloud costs by 30% after ten years",
        "Cut cloud costs by 30% after a decade",
        "Cut cloud costs by 30% after two decades",
        "Cut cloud costs by 30% con esperienza ventennale",
    ] {
        assert_code(&under(&w, "e1", line, &["f2"]), "number_not_in_facts", line);
    }
    // The engine counts, and only the years that belong to the place where they are said.
    assert_code(
        &under(&w, "e1", "{{years:all}} years of cloud costs", &["f2"]),
        "duration_from_elsewhere",
        "all",
    );
    assert_code(
        &under(&w, "e2", "{{years:e1}} years of REST APIs", &["f5"]),
        "duration_from_elsewhere",
        "e1",
    );
    assert!(under(&w, "e1", "{{years:e1}} years of work on cloud costs", &["f2"]).is_empty());
    let mut draft = w.empty_resume();
    draft.summary = Some(line("Developer with {{years:e2}} years on cloud costs", &["f2"]));
    let codes: Vec<_> = w.check(&draft).unwrap_err().into_iter().map(|i| i.code).collect();
    assert_code(&codes, "duration_from_elsewhere", "summary");
}

#[test]
fn facts_joined_to_suggest_a_cause_wait_for_the_person() {
    let w = World::english();
    let text = "Cut cloud costs by 30% by moving 40 services to Kubernetes";
    let found = attention(&w, "e1", text, &["f1", "f2"]);
    assert!(found.contains(&Attention::JoinsFacts), "{found:?}");
    let resume = w.check(&w.resume_with("e1", text, &["f1", "f2"])).unwrap();
    let codes = w.final_codes(&resume);
    assert_code(&codes, "line_open", "a joined line cannot print without its own approval");
}

#[test]
fn a_line_is_not_supported_by_a_fact_about_something_else() {
    let w = World::english();
    // Short enough to pass under a share of new words, and nothing in common with the fact.
    let found = attention(&w, "e1", "Negotiated vendor contracts", &["f2"]);
    assert!(found.contains(&Attention::NewWords), "{found:?}");
    assert!(attention(&w, "e1", "Reduced cloud costs by 30%", &["f2"]).is_empty());
}

#[test]
fn nothing_private_and_no_note_of_the_work_is_inside_a_line() {
    let w = World::english();
    for line in [
        "Cut cloud costs by 30% [f2]",
        "Cut cloud costs by 30% (f2)",
        "Cut cloud costs by 30% ⚠",
        "Cut cloud costs by 30% TODO",
        "Cut cloud costs by 30% <!-- weak -->",
        "Cut cloud costs by 30% [to verify]",
    ] {
        assert_code(&under(&w, "e1", line, &["f2"]), "note_in_prose", line);
    }
    assert_code(
        &under(&w, "e1", "Cut cloud costs by 30% (match 90%)", &["f2"]),
        "number_not_in_facts",
        "score",
    );
    assert!(under(&w, "e1", "Cut cloud costs (compute) by 30%", &["f2"]).is_empty());
}

#[test]
fn the_agent_writes_no_contacts() {
    let mut w = World::english();
    for line in ["Cut cloud costs by 30%, write to me@example.com", "Cut costs by 30%: https://example.com/x"]
    {
        assert_code(&under(&w, "e1", line, &["f2"]), "contact_in_prose", line);
    }
    let answer = |reply: &str, value: &str| json!({"reply": reply, "name": "Giulia Esempio", "add": [{"field": "email", "value": value}]});
    w.career.identity.decision = Decision::default();
    w.career.identity.email = None;
    w.open(TaskKind::ConfirmIdentity);
    let codes = w.submit(&answer("I am Giulia Esempio, use my address", "someone@example.com"));
    assert_eq!(codes.unwrap_err()[0].code, "contact_not_in_reply");
    assert!(w.career.identity.email.is_none());
    w.submit(&answer("Giulia Esempio, use giulia@example.com", "giulia@example.com")).unwrap();
}

#[test]
fn look_alike_and_invisible_characters_do_not_pass() {
    let w = World::english();
    for line in [
        "Cut cl\u{043E}ud costs by 30%",
        "Cut cloud costs by 30% on \u{0410}WS",
        "Cut cloud costs by ３０%",
        "Cut cloud costs by 30% for ５００ teams",
        "Cut clοud costs by 30%",
    ] {
        assert_code(&under(&w, "e1", line, &["f2"]), "look_alike_characters", line);
    }
    // Invisible characters are removed before anything is read: the name behind them is seen.
    let found = under(&w, "e1", "Cut cloud costs by 30% with Terra\u{200B}form", &["f2"]);
    assert_code(&found, "name_not_in_facts", "zero width");
    let resume = w.check(&w.resume_with("e1", "Cut cl\u{200B}oud\u{202E} costs by 30%", &["f2"])).unwrap();
    assert_eq!(resume.positions[0].lines[0].text, "Cut cloud costs by 30%");
    let statement = "Cut cl\u{043E}ud costs";
    assert_code(
        &refused(&w, &w.draft(statement, "Cut cloud costs", Level::Executed)),
        "look_alike_characters",
        "f",
    );
}

#[test]
fn keywords_cannot_be_stuffed() {
    let w = World::english();
    let repeated = "Kubernetes, Kubernetes and Kubernetes for 40 services";
    assert_code(&under(&w, "e1", repeated, &["f1"]), "keyword_stuffing", repeated);
    let mut draft = w.empty_resume();
    draft.skills = vec![SkillGroup {
        label: "Platforms".into(),
        items: ["Kubernetes", "  kubernetes ", "k8s"]
            .iter()
            .map(|t| SkillItem { term: (*t).into(), fact: "f1".into() })
            .collect(),
    }];
    let codes: Vec<_> = w.check(&draft).unwrap_err().into_iter().map(|i| i.code).collect();
    assert_eq!(codes.iter().filter(|c| *c == "skill_repeated").count(), 2, "{codes:?}");
    draft.skills[0].items.truncate(1);
    draft.skills[0].items[0].term = "  Kubernetes\n\n\n ".into();
    assert_eq!(w.check(&draft).unwrap().skills[0].items[0].term, "Kubernetes");
    // White space does not pad a line, and a sentence is written once.
    let resume = w.check(&w.resume_with("e1", "Cut   cloud\n\n costs      by 30%", &["f2"])).unwrap();
    assert_eq!(resume.positions[0].lines[0].text, "Cut cloud costs by 30%");
    let mut draft = w.resume_with("e1", "Cut cloud costs by 30%", &["f2"]);
    let again = draft.positions[0].lines[0].clone();
    draft.positions[0].lines.push(again);
    let codes: Vec<_> = w.check(&draft).unwrap_err().into_iter().map(|i| i.code).collect();
    assert_code(&codes, "line_repeated", "twice");
}

#[test]
fn the_engine_prints_names_titles_and_dates() {
    let w = World::english();
    let resume = w.check(&w.resume_with("e1", "Cut cloud costs by 30%", &["f2"])).unwrap();
    let doc = resume::assemble(&w.career, &w.app(), &w.draft_of(resume), TODAY, Stage::Preview).unwrap();
    let text = doc.markdown();
    for printed in ["Senior Developer", "Fabbrica Demo S.r.l.", "Jan 2023", "Dec 2024"] {
        assert!(text.contains(printed), "{printed}: {text}");
    }
}

#[test]
fn an_approval_is_void_after_any_edit() {
    let w = World::english();
    let text = "Cut cloud costs by 30% by moving 40 services to Kubernetes";
    let resume = w.check(&w.resume_with("e1", text, &["f1", "f2"])).unwrap();
    let mut app = w.app();
    let hash = resume::line_hash(&w.career, app.lang, &resume.positions[0].lines[0]);
    app.approved_lines.insert(hash.clone(), approval(&hash));
    assert!(resume::open_lines(&w.career, &app, &resume).is_empty());

    // Another word in the line.
    let mut edited = resume.clone();
    edited.positions[0].lines[0].text = text.replace("Cut", "Lowered");
    assert_eq!(resume::open_lines(&w.career, &app, &edited).len(), 1);
    // Another fact behind it.
    let mut career = w.career.clone();
    career.facts[0].statement.push_str(" in Milan");
    assert_eq!(resume::open_lines(&career, &app, &resume).len(), 1);
    assert!(!career.facts[0].approved(), "the approval of the fact went with the edit");
    // An entry and the contacts behave the same way.
    let mut career = w.career.clone();
    career.entries[0].title = "Head of Development".into();
    career.identity.email = Some("other@example.com".into());
    assert!(!career.entries[0].approved() && !career.identity.approved());
    let mut draft = w.draft_of(resume.clone());
    let codes = resume::assemble(&career, &app, &draft, TODAY, Stage::Final).unwrap_err();
    assert!(!codes.is_empty());
    draft.resume.positioning = "changed".into();
    let codes = resume::assemble(&w.career, &app, &draft, TODAY, Stage::Final).unwrap_err();
    assert_eq!(codes[0].code, "resume_open");
}

fn extraction(statement: &str, quote: &str, source: &str) -> serde_json::Value {
    json!({"facts": [{"kind": "work", "statement": statement, "level": "executed", "source": source, "quote": quote}]})
}

#[test]
fn a_refused_fact_does_not_return_in_other_words() {
    let sentence = "Rebuilt the warehouse stock list and trained the night staff";
    let mut w = World::of(sentence);
    w.open(TaskKind::Extract { sources: vec!["s1".into()] });
    w.submit(&extraction("Rebuilt the warehouse stock list", sentence, "s1")).unwrap();
    w.career.facts[0].decision =
        Decision { status: Status::Rejected, approval: Some(approval(&w.career.facts[0].hash())) };
    w.open(TaskKind::Extract { sources: vec!["s1".into()] });
    for statement in ["Rebuilt the stock list of the warehouse", "Warehouse stock list rebuilt"] {
        let codes = w.submit(&extraction(statement, "Rebuilt the warehouse stock list", "s1"));
        assert_eq!(codes.unwrap_err()[0].code, "already_refused", "{statement}");
    }
    // Another claim of the same sentence is not the refused one.
    w.submit(&extraction("Trained the night staff", sentence, "s1")).unwrap();
}

#[test]
fn a_denied_fact_asks_again_wherever_it_returns_from() {
    let mut w = World::of("Non ho mai usato Terraform. Ho usato Docker per i rilasci.");
    let mut denial = w.draft("Non ha mai usato Terraform", "Non ho mai usato Terraform", Level::Contributed);
    denial.polarity = Polarity::Negated;
    denial.tech = vec!["Terraform".into()];
    w.keep(&denial, None);
    w.add_source("Old notes: Terraform scripts for the releases.", SourceKind::Own);
    let mut claim =
        w.draft("Terraform scripts for the releases", "Terraform scripts for the releases", Level::Executed);
    claim.source = "s2".into();
    claim.tech = vec!["Terraform".into()];
    let fact = w.try_fact(&claim).unwrap();
    assert!(fact.attention.contains(&Attention::Negation), "{:?}", fact.attention);
    let docker = w.draft("Usato Docker per i rilasci", "Ho usato Docker per i rilasci", Level::Executed);
    assert!(w.try_fact(&docker).unwrap().attention.is_empty());
}

#[test]
fn marked_items_are_never_approved_in_bulk() {
    let mut w = World::of("I did not manage the budget");
    let draft = w.draft("Managed the budget", "manage the budget", Level::Executed);
    let mut fact = w.try_fact(&draft).unwrap();
    fact.id = w.career.new_id("f");
    let id = fact.id.clone();
    w.career.facts.push(fact);
    w.open(TaskKind::ConfirmFacts { items: vec![id.clone()] });
    for (answer, code) in [
        (json!({"reply": "all fine", "approve_rest": true}), "needs_own_decision"),
        (json!({"reply": "all fine", "decisions": [{"id": id, "verdict": "approve"}]}), "note_missing"),
    ] {
        assert_eq!(w.submit(&answer).unwrap_err()[0].code, code);
        assert_eq!(w.career.facts[0].decision.status, Status::Proposed);
    }
}

#[test]
fn a_reviewer_cannot_clear_an_error_of_the_engine() {
    let w = World::english();
    let resume = w.check(&w.resume_with("e1", "Cut cloud costs by 30%", &["f2"])).unwrap();
    let mut draft = w.draft_of(resume);
    draft.resume.positions[0].lines[0].text = "Cut cloud costs by 80%".into();
    draft.decision = approved(&resume::seen_hash(&w.career, &w.app(), &draft.resume));
    for role in flow::ROLES {
        draft.reviews.push(resume::Review {
            role: role.into(),
            verdict: resume::Verdict::Pass,
            independence: resume::Independence::Subagent,
            summary: "The figure is right.".into(),
            findings: vec![],
            resume: draft.resume.hash(),
        });
    }
    let mut career = w.career.clone();
    let mut app = w.app();
    app.layout_decision = approved(&hash_of(&app.layout));
    app.interview_closed = true;
    app.post = None;
    app.drafts.push(draft.clone());
    let codes = resume::assemble(&career, &app, &draft, TODAY, Stage::Final).unwrap_err();
    assert_eq!(codes[0].code, "number_not_in_facts");
    career.active = Some(app.id.clone());
    career.applications = vec![app];
    career.voice.mode = VoiceMode::Plain;
    career.settings.sources_complete = true;
    assert_eq!(flow::next(&career, TODAY), Step::Task(TaskKind::Compose), "written again, not printed");
}

#[test]
fn a_posting_proves_nothing() {
    let mut w = World::english();
    let wanted = "Experience running a warehouse of two hundred people across three sites.";
    w.post(wanted);
    let mut draft = w.draft("Ran a warehouse", wanted, Level::Executed);
    draft.source = "a1".into();
    assert_eq!(refused(&w, &draft), ["unknown_source"]);
    // The posting's own words, slipped into a document, are still the employer's wish.
    w.add_source(&format!("My notes. {wanted}"), SourceKind::Own);
    draft.source = "s2".into();
    assert_code(&refused(&w, &draft), "quote_from_posting", "copied");
}

#[test]
fn unknown_is_neither_confirmed_nor_a_gap_without_the_persons_word() {
    let w = World::english();
    let profile = job::check_profile(
        "Experience with Terraform is required.",
        &ProfileDraft {
            title: "Terraform".into(),
            org: None,
            location: None,
            arrangement: None,
            contract: None,
            seniority: None,
            compensation: None,
            instructions: vec![],
            doubts: vec![],
            requirements: vec![RequirementDraft {
                text: "Terraform".into(),
                quote: "Experience with Terraform".into(),
                category: job::Category::Technical,
                necessity: job::Necessity::Must,
            }],
        },
    )
    .unwrap();
    let matched = |career: &Career, state, facts: &[&str]| {
        let matches = vec![Match {
            requirement: "r1".into(),
            state,
            facts: facts.iter().map(|f| (*f).to_string()).collect(),
            reason: String::new(),
        }];
        job::check_mapping(career, "a1", &profile, Lang::En, &MappingDraft { matches }, TODAY)
            .map_err(|i| i[0].code.clone())
    };
    assert_eq!(matched(&w.career, State::Confirmed, &[]).unwrap_err(), "facts_missing");
    assert_eq!(matched(&w.career, State::Confirmed, &["f1"]).unwrap_err(), "term_not_in_facts");
    assert_eq!(matched(&w.career, State::Gap, &[]).unwrap_err(), "gap_not_confirmed");
    for (status, gap) in [(Answered::Skipped, false), (Answered::Unknown, false), (Answered::Answered, true)]
    {
        let mut career = w.career.clone();
        career.questions.push(Question {
            id: "q1".into(),
            text: "Have you used Terraform?".into(),
            why: String::new(),
            choices: vec![],
            effect: Effect::Evidence,
            application: Some("a1".into()),
            requirement: Some("r1".into()),
            entry: None,
            outcome: Some(Outcome { status, reply: "no".into(), choice: None, at: NOW.into() }),
        });
        assert_eq!(matched(&career, State::Gap, &[]).is_ok(), gap, "{status:?}");
    }
    let unknown = Mapping { input: String::new(), matches: matched(&w.career, State::Unknown, &[]).unwrap() };
    let range = score::score(&w.career, &profile, &unknown).alignment.unwrap();
    assert_eq!((range.low, range.high), (0.0, 100.0));
}

#[test]
fn protected_characteristics_stay_out() {
    let posting = "Maximum age: under 35.\nOnly women.\nExperience with Python.\n";
    let requirement = |quote: &str| RequirementDraft {
        text: quote.into(),
        quote: quote.into(),
        category: job::Category::Eligibility,
        necessity: job::Necessity::Must,
    };
    let profile = job::check_profile(
        posting,
        &ProfileDraft {
            title: "Python".into(),
            org: None,
            location: None,
            arrangement: None,
            contract: None,
            seniority: None,
            compensation: None,
            instructions: vec![],
            doubts: vec![],
            requirements: vec![requirement("under 35"), requirement("Only women"), requirement("Python")],
        },
    )
    .unwrap();
    assert_eq!(profile.requirements.iter().map(|r| r.protected).collect::<Vec<_>>(), [true, true, false]);

    let w = World::english();
    for line in [
        "Married, cut cloud costs by 30%",
        "Mother of two, cut cloud costs by 30%",
        "Cut cloud costs by 30%, aged 30",
        "Cut cloud costs by 30%. Nationality: Italian",
        "Cut cloud costs by 30%, categorie protette",
    ] {
        assert_code(&under(&w, "e1", line, &["f2"]), "personal_detail", line);
    }
    assert!(under(&w, "e1", "Cut cloud costs by 30% on a single page app", &["f2"]).is_empty());
    // A fact may hold such a detail, and no line can print it.
    let w = World::of("I am married with two children");
    assert!(
        w.try_fact(&w.draft("Married with two children", "married with two children", Level::Executed))
            .is_ok()
    );
}

#[test]
fn an_empty_resume_draft_is_still_a_draft() {
    let w = World::english();
    let draft: ResumeDraft = w.empty_resume();
    assert!(w.check(&draft).is_ok());
}
