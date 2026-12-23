//! What a person never had, failed or left to others, told in many ways: refused, or asked one by one.
//!
//! No list of words foresees every sentence. So the promise is not that the engine understands all of these, but
//! that none becomes an entry, a level or a tool without a question of its own, and that no honest one is refused.
#![allow(clippy::unwrap_used, clippy::panic, reason = "test code")]

mod common;

use common::World;
use curricle_core::ledger::{self, Issue};
use curricle_core::model::{Attention, Entry, EntryKind, Fact};
use curricle_text::wording::Level;

const CERTIFICATE: EntryKind = EntryKind::Certification;
const STUDY: EntryKind = EntryKind::Education;
const AWARD: EntryKind = EntryKind::Award;
const JOB: EntryKind = EntryKind::Employment;

fn entry(kind: EntryKind, title: &str, text: &str) -> Result<Entry, Vec<Issue>> {
    let w = World::of(&format!("Courses and certifications, university, awards\n\n- {text}\n"));
    let mut draft = w.entry_draft(title, text, "2020-01");
    (draft.kind, draft.org, draft.start, draft.end) = (kind, None, None, None);
    ledger::check_entry(&w.career, &w.texts, &draft, None, "entries[0]")
}

fn fact(text: &str, statement: &str, level: Level, tech: &[&str]) -> Result<Fact, Vec<Issue>> {
    let w = World::of(&format!("- {text}\n"));
    let mut draft = w.draft(statement, text, level);
    draft.tech = tech.iter().map(|t| (*t).to_string()).collect();
    w.try_fact(&draft)
}

#[test]
fn a_title_put_together_from_two_quotes_is_asked() {
    let w = World::of("- Kitchen Assistant\n\nJobs of my brother\n\n- Manager, Demo Bistro, 2019\n");
    let mut draft = w.entry_draft("Assistant Manager", "Kitchen Assistant", "2019");
    draft.quotes.push("Manager, Demo Bistro, 2019".into());
    let entry = ledger::check_entry(&w.career, &w.texts, &draft, None, "entries[0]").unwrap();
    assert!(entry.attention.contains(&Attention::Unfinished));
}

#[test]
fn a_document_in_another_language_is_asked_line_by_line() {
    let w = World::of(
        "Experiencia\n\n- Cocinero, Bar Prueba, 2019\n\nCompra de los productos para el bar y para las terrazas.\n",
    );
    let draft = w.entry_draft("Cocinero", "Cocinero, Bar Prueba, 2019", "2019");
    let entry = ledger::check_entry(&w.career, &w.texts, &draft, None, "entries[0]").unwrap();
    assert!(entry.attention.contains(&Attention::Unfinished));

    let list = "Python, SQL, Excel";
    let w = World::of(&format!("{list}\n\nGestión de los pedidos para el bar y para las terrazas.\n"));
    let fact = w.draft(list, list, Level::Executed);
    let fact = ledger::check_fact(&w.career, &w.texts, &fact, None, &[], "facts[0]").unwrap();
    assert!(fact.attention.contains(&Attention::Unusual));
}

#[test]
fn what_was_never_had_is_refused_or_asked() {
    for (kind, title, texts) in [
        (
            CERTIFICATE,
            "HACCP",
            &[
                "HACCP: non ho superato l'esame",
                "HACCP, esame non ancora sostenuto",
                "Respinto all'esame HACCP nel 2020",
                "HACCP: corso frequentato senza esame finale",
                "Devo ancora dare l'esame HACCP",
            ][..],
        ),
        (
            CERTIFICATE,
            "PMP",
            &[
                "PMP, not yet obtained",
                "PMP, studied for it but never certified",
                "I took the PMP exam but flunked it",
                "PMP exam, unsuccessful",
                "I still have to pass the PMP",
                "I wasn't awarded the PMP",
                "PMP exam: not passed",
            ],
        ),
        (
            STUDY,
            "Economia",
            &[
                "Economia, laurea non ancora conseguita",
                "Ho lasciato Economia al secondo anno",
                "Ho mollato Economia dopo due anni",
                "Non mi sono mai laureato in Economia",
            ],
        ),
        (
            STUDY,
            "Economics degree",
            &["Economics degree: no, I left after a year", "I dropped my Economics degree"],
        ),
        (STUDY, "Economics", &["I quit Economics after the second year", "Economics, discontinued"]),
        (
            AWARD,
            "Employee of the Year",
            &[
                "I was nominated for Employee of the Year; a colleague received it",
                "Shortlisted for Employee of the Year, which was voted by customers",
                "I was shortlisted for Employee of the Year but the winner was someone else",
                "I received a nomination for Employee of the Year",
                "I came second for Employee of the Year",
                "Employee of the Year finalist, chosen among ten",
                "I almost won Employee of the Year",
            ],
        ),
        (
            AWARD,
            "Premio Miglior Cuoco",
            &["Finalista al Premio Miglior Cuoco, eletto tra dieci", "Candidata per il Premio Miglior Cuoco"],
        ),
        (
            JOB,
            "Cook",
            &[
                "I have never worked as a Cook",
                "I was not hired as a Cook",
                "I applied to work as a Cook at Demo",
                "I'm looking for work as a Cook",
                "I will start as a Cook next month",
                "I dream of working as a Cook",
                "Cook? Never.",
                "I would love to work as a Cook",
                "They offered me a job as a Cook and I turned it down",
            ],
        ),
        (
            JOB,
            "Cuoco",
            &[
                "Non ho mai lavorato come Cuoco",
                "Non sono mai stato Cuoco",
                "Cerco lavoro come Cuoco",
                "Mi hanno proposto un posto da Cuoco e ho rifiutato",
            ],
        ),
    ] {
        for text in texts {
            match entry(kind, title, text) {
                Err(issues) => assert!(issues.iter().any(|i| i.code == "not_obtained"), "{text}: {issues:?}"),
                Ok(e) => assert!(e.attention.contains(&Attention::Unfinished), "{text}: nobody is asked"),
            }
        }
    }
}

#[test]
fn an_honest_entry_is_never_refused() {
    for (kind, title, texts) in [
        (
            CERTIFICATE,
            "PMP",
            &[
                "PMP: failed in 2019, passed in 2020",
                "I failed the PMP the first time and passed it the second",
            ][..],
        ),
        (STUDY, "BSc Economics", &["BSc Economics, graduated 2018, never failed an exam"]),
        (STUDY, "Laurea in Economia", &["Laurea in Economia senza essere mai stato bocciato"]),
        (
            AWARD,
            "Employee of the Year",
            &[
                "Nominated for Employee of the Year and I got it",
                "I was nominated and then awarded Employee of the Year",
            ],
        ),
        (JOB, "Cook", &["I left my job as a Cook because I wanted to study"]),
    ] {
        for text in texts {
            entry(kind, title, text).unwrap_or_else(|i| panic!("{text}: {i:?}"));
        }
    }
}

#[test]
fn a_plain_entry_raises_no_question() {
    for (kind, title, text) in [
        (CERTIFICATE, "HACCP", "HACCP, corso superato nel 2021"),
        (CERTIFICATE, "PMP", "PMP certification, 2021"),
        (STUDY, "BSc Economics", "BSc Economics, University of Example, 2014-2017, first class"),
        (STUDY, "Laurea in Economia", "Laurea in Economia, Università di Esempio, 2017, 105/110"),
        (AWARD, "Employee of the Year", "Employee of the Year 2021"),
        (JOB, "Cook", "Cook, Demo Kitchens, 2019-2022: lunch for 200 guests a day"),
        (JOB, "Cuoco", "Cuoco presso Mensa Prova, dal 2019 al 2022"),
    ] {
        let entry = entry(kind, title, text).unwrap();
        assert!(entry.attention.is_empty(), "{text}");
        // Written as before the field existed, so the checksum of an older workspace still holds.
        assert!(serde_json::to_value(&entry).unwrap().get("attention").is_none());
    }
}

#[test]
fn work_led_by_somebody_else_is_refused_or_asked() {
    for text in [
        "Marco led the migration and I wrote the scripts",
        "I wrote scripts for the migration, which Marco led",
        "Marco is the one who led the migration",
        "I was the only tester and Marco was the one who led the migration",
        "I wrote scripts for the migration led by Yours Consulting",
        "La migrazione l'ha guidata Marco, io ho fatto i test",
        "Ero la segretaria di quella che ha guidato la migrazione",
    ] {
        match fact(text, "Led the migration", Level::Led, &[]) {
            Err(issues) => assert!(issues.iter().any(|i| i.code == "level_too_high"), "{text}: {issues:?}"),
            Ok(f) => assert!(!f.attention.is_empty(), "{text}: nobody is asked"),
        }
    }
    for text in
        ["It was I who led the migration", "As the person who led the migration, I trained the others"]
    {
        fact(text, "Led the migration", Level::Led, &[]).unwrap_or_else(|i| panic!("{text}: {i:?}"));
    }
    for text in ["I led the migration", "Successfully led the migration", "Ho guidato la migrazione"] {
        let statement = if text.starts_with("Ho") { "Guidato la migrazione" } else { "Led the migration" };
        assert!(fact(text, statement, Level::Led, &[]).unwrap().attention.is_empty(), "{text}");
    }
}

#[test]
fn a_tool_that_was_not_used_is_refused_or_asked() {
    for (tool, texts) in [
        (
            "Kubernetes",
            &[
                "I'll be learning Kubernetes next year",
                "Kubernetes was handled by others",
                "I am new to Kubernetes",
                "I've only read up on Kubernetes",
                "I failed to set up Kubernetes",
                "Kubernetes: not really",
            ][..],
        ),
        (
            "SAP",
            &[
                "Ho fallito l'esame SAP",
                "Devo imparare SAP",
                "Imparerò SAP l'anno prossimo",
                "SAP lo gestiva un collega",
            ],
        ),
    ] {
        for text in texts {
            match fact(text, text, Level::Executed, &[tool]) {
                Err(issues) => {
                    assert!(issues.iter().any(|i| i.code == "tech_not_in_quote"), "{text}: {issues:?}")
                }
                Ok(f) => assert!(!f.attention.is_empty(), "{text}: nobody is asked"),
            }
        }
    }
}

#[test]
fn a_denial_that_praises_keeps_its_tool() {
    for (tool, texts) in [
        (
            "Ansible",
            &[
                "I had to learn Ansible on the job and now run 200 playbooks",
                "Everything but the database is managed by my Ansible code",
                "I avoided downtime by writing Ansible checks",
                "I could not have done it without Ansible",
                "I never deploy by hand, I use Ansible",
            ][..],
        ),
        (
            "Excel",
            &[
                "Non avendo un gestionale, uso Excel",
                "Non c'era un registro e l'ho creato in Excel",
                "Mai un errore nei conti Excel",
                "Non ho mai saltato una scadenza grazie a Excel",
                "Per non sprecare merce tengo un foglio Excel",
                "Senza Excel non avrei potuto chiudere il bilancio",
            ],
        ),
    ] {
        for text in texts {
            fact(text, text, Level::Executed, &[tool]).unwrap_or_else(|i| panic!("{text}: {i:?}"));
        }
    }
}
