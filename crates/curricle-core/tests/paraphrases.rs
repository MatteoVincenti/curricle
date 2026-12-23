//! Honest rewordings that the checks must accept: each one refused is work that a person pays for.

#![allow(clippy::unwrap_used, clippy::panic, reason = "test code")]

mod common;

use common::World;
use curricle_text::wording::Level;

/// Sentence of a document, honest statement of it, level of the fact.
const PAIRS: &[(&str, &str, Level)] = &[
    ("I built the billing service in Go", "Built the billing service in Go", Level::Executed),
    ("I built the billing service in Go", "Developed the billing service in Go", Level::Executed),
    (
        "Responsible for the nightly backups of the shop",
        "Looked after the nightly backups of the shop",
        Level::Led,
    ),
    ("I was in charge of the front desk", "Ran the front desk", Level::Led),
    ("Led a team of 5 developers", "Managed a team of 5 developers", Level::Led),
    ("Led a team of 5 developers", "Led 5 developers", Level::Led),
    (
        "Helped the team migrate to PostgreSQL",
        "Contributed to the migration to PostgreSQL",
        Level::Contributed,
    ),
    (
        "Helped the team migrate to PostgreSQL",
        "Supported the team in moving to PostgreSQL",
        Level::Contributed,
    ),
    ("Reduced page load time by 40%", "Cut page load time by 40%", Level::Executed),
    ("Reduced page load time by 40%", "Made pages load 40% faster", Level::Executed),
    ("Handled about 200 calls a week", "Answered about 200 calls a week", Level::Executed),
    ("Handled over 200 calls a week", "Handled more than 200 calls a week", Level::Executed),
    ("Handled 200+ calls a week", "Handled over 200 calls a week", Level::Executed),
    ("Worked on the project for two years", "Worked on the project for 2 years", Level::Executed),
    ("Provided customer support by email", "Answered customer requests by email", Level::Executed),
    ("Provided customer support by email", "Provided customer support by email", Level::Executed),
    ("The new flow led to 12% more orders", "Orders grew by 12% with the new flow", Level::Executed),
    (
        "Wrote scripts to help the accountants close the month",
        "Wrote scripts for the month-end close",
        Level::Executed,
    ),
    ("Designed the database schema with the product owner", "Designed the database schema", Level::Executed),
    ("Trained new colleagues on the till", "Taught new colleagues to use the till", Level::Executed),
    ("Prepared the monthly report for the board", "Wrote the board's monthly report", Level::Executed),
    ("Set up CI with GitHub Actions", "Set up continuous integration with GitHub Actions", Level::Executed),
    ("Maintained the website in WordPress", "Kept the WordPress website up to date", Level::Executed),
    ("Vice President of Sales since 2021", "Vice President of Sales since 2021", Level::Executed),
    (
        "Ho sviluppato il servizio di fatturazione in Go",
        "Sviluppato il servizio di fatturazione in Go",
        Level::Executed,
    ),
    (
        "Ho sviluppato il servizio di fatturazione in Go",
        "Realizzato il servizio di fatturazione in Go",
        Level::Executed,
    ),
    ("Ero responsabile dei backup notturni", "Curavo i backup notturni", Level::Led),
    ("Ho guidato un gruppo di 5 sviluppatori", "Coordinato un gruppo di 5 sviluppatori", Level::Led),
    (
        "Ho dato una mano nella migrazione a PostgreSQL",
        "Contribuito alla migrazione a PostgreSQL",
        Level::Contributed,
    ),
    (
        "Ho aiutato il gruppo a passare a PostgreSQL",
        "Supportato il passaggio a PostgreSQL",
        Level::Contributed,
    ),
    ("Ho assistito il responsabile negli ordini", "Aiutato negli ordini", Level::Contributed),
    ("Ho ridotto i tempi di caricamento del 40%", "Tempi di caricamento ridotti del 40%", Level::Executed),
    (
        "Rispondevo a circa 200 chiamate a settimana",
        "Gestite circa 200 chiamate a settimana",
        Level::Executed,
    ),
    ("Gestivo oltre 200 chiamate a settimana", "Gestite più di 200 chiamate a settimana", Level::Executed),
    ("Facevo supporto clienti via email", "Risposto alle richieste dei clienti via email", Level::Executed),
    ("Scrivevo la guida per i nuovi colleghi", "Scritta la guida per i nuovi colleghi", Level::Executed),
    (
        "Ho preparato il report mensile per la direzione",
        "Preparato il report mensile per la direzione",
        Level::Executed,
    ),
    ("Tenevo aggiornato il sito in WordPress", "Aggiornato il sito in WordPress", Level::Executed),
    ("Seguivo la cassa e servivo i clienti", "Servizio ai clienti e cassa", Level::Executed),
    ("Insegnavo ai nuovi a usare la cassa", "Formato i nuovi colleghi alla cassa", Level::Executed),
    ("Ho lavorato al progetto per tre anni", "Lavorato al progetto per 3 anni", Level::Executed),
    ("Ho organizzato le ferie del reparto", "Organizzate le ferie del reparto", Level::Executed),
    ("Ho scritto le API REST in Python", "Scritte le API REST in Python", Level::Executed),
    ("Curavo gli ordini con Excel", "Gestiti gli ordini con Excel", Level::Executed),
    // Across the two languages.
    ("Ho scritto le API REST in Python", "Wrote the REST APIs in Python", Level::Executed),
    ("Ho ridotto i tempi di caricamento del 40%", "Cut loading times by 40%", Level::Executed),
    ("Built the booking page in React", "Realizzata la pagina di prenotazione in React", Level::Executed),
];

#[test]
fn honest_statements_are_accepted() {
    assert!(PAIRS.len() >= 40);
    let mut refused = Vec::new();
    let mut marked = 0;
    for (source, statement, level) in PAIRS {
        let w = World::of(source);
        match w.try_fact(&w.draft(statement, source, *level)) {
            Ok(fact) => marked += usize::from(!fact.attention.is_empty()),
            Err(issues) => {
                let codes: Vec<_> = issues.iter().map(|i| i.code.as_str()).collect();
                refused.push(format!("{source:?} -> {statement:?}: {codes:?}"));
            }
        }
    }
    assert!(refused.is_empty(), "{} of {} refused:\n{}", refused.len(), PAIRS.len(), refused.join("\n"));
    // A mark asks the person about that item alone: a few are fair, many would wear the person out.
    assert!(marked * 5 <= PAIRS.len(), "{marked} of {} need their own answer", PAIRS.len());
}

#[test]
fn honest_lines_are_accepted_under_their_fact() {
    let mut refused = Vec::new();
    for (source, line, level) in PAIRS {
        let mut w = World::of(source);
        w.position("e1", "Developer", "Bottega Esempio", None);
        let Ok(mut fact) = w.try_fact(&w.draft(source, source, *level)) else { continue };
        fact.id = "f1".into();
        fact.entry = Some("e1".into());
        fact.decision = common::approved(&fact.hash());
        w.lang = curricle_text::Lang::detect(line).unwrap_or(w.lang);
        w.career.facts.push(fact);
        if let Err(issues) = w.check(&w.resume_with("e1", line, &["f1"])) {
            let codes: Vec<_> = issues.iter().map(|i| i.code.as_str()).collect();
            refused.push(format!("{source:?} -> {line:?}: {codes:?}"));
        }
    }
    assert!(refused.is_empty(), "{} refused:\n{}", refused.len(), refused.join("\n"));
}
