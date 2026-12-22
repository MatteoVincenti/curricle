//! Invented resumes: ordinary writing must stay nearly silent, stock phrases must not.

#![allow(clippy::print_stdout, reason = "the counts per rule are read when rules are tuned")]

use std::collections::BTreeMap;

use curricle_text::Lang;
use curricle_text::lint::{Config, Finding, Passage, Role, Severity, lint};

/// One text per line: `S:` summary, `H:` headline, `#` new position, anything else a bullet.
fn check(lang: Lang, text: &str) -> Vec<Finding> {
    let mut group = 0;
    let mut lines = Vec::new();
    for (n, line) in text.lines().map(str::trim).filter(|l| !l.is_empty()).enumerate() {
        if line.starts_with('#') {
            group += 1;
            continue;
        }
        let (role, body) = match line.split_at_checked(3) {
            Some(("S: ", body)) => (Role::Summary, body),
            Some(("H: ", body)) => (Role::Headline, body),
            _ => (Role::Bullet, line),
        };
        lines.push((n.to_string(), role, group.to_string(), body));
    }
    let passages: Vec<Passage<'_>> =
        lines.iter().map(|(id, role, group, text)| Passage { id, role: *role, group, text }).collect();
    lint(&passages, lang, &Config::default())
}

const NURSE_EN: &str = "H: Staff nurse, surgical ward
S: I have been a ward nurse for nine years, mostly on nights. I like teaching students and I am careful with drug rounds.
# St Example Hospital
Look after up to 8 patients after abdominal surgery on a 28 bed ward.
Run the medication round and check doses with a second nurse.
Mentor two student nurses each term.
Started a handover sheet that the night team still uses.
# Example Care Home
Gave personal care to residents with dementia.
Recorded falls and told families the same day.
Ordered dressings and kept the stock cupboard in order.";

const WAREHOUSE_EN: &str = "H: Warehouse operative, forklift licence
S: Reliable picker and forklift driver. Six years in cold storage and parcel depots, happy to work shifts.
# Example Logistics
Unload lorries on the early shift and book pallets in with the hand scanner.
Pick chilled orders, around 120 lines an hour.
Drive the counterbalance and reach trucks.
Show new starters the marked walkways and the fire points.
# Example Parcels
Sorted parcels by postcode during the Christmas peak.
Loaded vans in delivery order so drivers did not have to dig.
Reported a broken dock plate and got it replaced.";

const DEVELOPER_EN: &str = "H: Senior software developer
S: Backend developer, twelve years, mostly Java and Go. I prefer small services, boring databases and tests I can trust.
# Contoso
Split the billing monolith into three services over 18 months.
Cut the nightly invoice run from 6 hours to 40 minutes by batching database writes.
Chaired the weekly design review for a team of seven.
Wrote the on-call guide after a bad outage in March.
# Fabrikam
Built the REST API used by the mobile app.
Moved CI from Jenkins to GitHub Actions.
Fixed a memory leak that had restarted the search service every night for a year.";

const ACCOUNTANT_EN: &str = "H: Management accountant
S: Qualified accountant with experience in manufacturing. I close the books on time and explain variances in plain language.
# Northwind Foods
Prepare the month end close for two plants by working day four.
Reconcile stock accounts with the warehouse system and chase differences.
Build the annual budget with department heads.
Answer auditor queries and keep the supporting files.
# Example and Partners
Kept the ledgers for 30 small clients.
Filed VAT returns and payroll.
Set up a shared checklist so nothing was missed at year end.";

const TEACHER_EN: &str = "H: Secondary maths teacher
S: Maths teacher for 11 to 18 year olds. I want every pupil to try the problem before asking for the answer.
# Example Academy
Teach five classes, including two A level groups.
Tutor a Year 9 form and call home when attendance drops.
Run the Thursday problem club, which grew from 6 to 25 pupils.
Rewrote the Year 8 ratio unit with a colleague.
# Example High School
Taught Key Stage 3 maths and some computing.
Marked mock exams and ran revision sessions at lunch.
Helped organise the sports day.";

const SALES_EN: &str = "H: Regional sales manager
S: I lead a sales team selling packaging to food producers. Before managing I spent five years on the road.
# Tailspin Packaging
Manage six account managers across the north.
Grew regional revenue from £2.1m to £2.9m in three years.
Negotiate yearly contracts with the four largest customers.
Ride along with each rep once a month and agree one thing to work on.
# Example Supplies
Sold industrial tape and film to about 80 accounts.
Won back a lost bakery customer after fixing their late deliveries.
Kept the CRM up to date so holidays could be covered.";

const NURSE_IT: &str = "H: Infermiera di reparto
S: Lavoro in ospedale da otto anni, quasi sempre in medicina. Mi piace spiegare le cure ai parenti con parole semplici.
# Ospedale San Esempio
Seguo fino a 10 pazienti per turno in un reparto di 30 letti.
Preparo e somministro la terapia con doppio controllo per i farmaci ad alto rischio.
Affianco gli studenti del terzo anno.
Ho proposto una scheda per le consegne che il turno di notte usa ancora.
# Residenza Esempio
Ho assistito anziani non autosufficienti nell'igiene e nei pasti.
Ho registrato le cadute e avvisato le famiglie in giornata.";

const WAREHOUSE_IT: &str = "H: Magazziniere con patentino per carrelli
S: Ho lavorato sei anni tra celle frigorifere e corrieri. Disponibile ai turni, patente B.
# Logistica Esempio
Scarico dei camion al mattino e registrazione dei bancali con il lettore.
Prelievo degli ordini refrigerati, circa 110 righe l'ora.
Uso del carrello frontale e retrattile.
Affiancamento dei nuovi sui percorsi pedonali.
# Corriere Esempio
Smistamento dei pacchi per CAP nel periodo di Natale.
Carico dei furgoni in ordine di consegna.
Segnalata una pedana rotta, poi sostituita.";

const DEVELOPER_IT: &str = "H: Sviluppatore senior
S: Sviluppo servizi backend da dodici anni, soprattutto in Java. Preferisco codice noioso e test di cui fidarmi.
# Contoso Italia
Ho diviso il monolite di fatturazione in tre servizi in 18 mesi.
Ho ridotto l'elaborazione notturna delle fatture da 6 ore a 40 minuti raggruppando le scritture sul database.
Conduco la revisione di progetto settimanale per un gruppo di sette persone.
Ho scritto la guida per le reperibilità dopo un guasto a marzo.
# Fabrikam
Ho realizzato le API usate dall'app mobile.
Ho spostato la CI da Jenkins a GitHub Actions.
Ho trovato la perdita di memoria che riavviava il motore di ricerca ogni notte.";

const ACCOUNTANT_IT: &str = "H: Contabile
S: Sono ragioniera e seguo la contabilità di piccole aziende manifatturiere. Chiudo i conti nei tempi e spiego gli scostamenti senza gergo.
# Alimentari Esempio
Chiusura mensile di due stabilimenti entro il quarto giorno lavorativo.
Riconciliazione dei conti di magazzino con il gestionale.
Preparazione del budget annuale con i responsabili di reparto.
Risposte ai revisori e archivio dei documenti di supporto.
# Studio Esempio
Tenuta della contabilità di circa 30 clienti.
Invio di F24, liquidazioni IVA e buste paga.
Creata una lista di controllo condivisa per la chiusura di fine anno.";

const TEACHER_IT: &str = "H: Docente di matematica
S: Insegno matematica alle superiori. Voglio che ogni studente provi il problema prima di chiedere la soluzione.
# Liceo Esempio
Insegno in cinque classi, due delle quali in quinta.
Coordino il consiglio di una terza e chiamo le famiglie quando le assenze aumentano.
Tengo il laboratorio del giovedì, passato da 6 a 25 iscritti.
Ho riscritto con una collega l'unità sulle proporzioni.
# Istituto Esempio
Ho insegnato matematica e informatica nel biennio.
Ho seguito i corsi di recupero estivi.
Ho collaborato all'organizzazione della giornata sportiva.";

const SALES_IT: &str = "H: Responsabile vendite di zona
S: Guido sei agenti che vendono imballaggi a produttori alimentari. Prima ho passato cinque anni in giro dai clienti.
# Imballaggi Esempio
Coordino sei agenti nel Nord Italia.
Ho portato il fatturato di zona da 2,1 a 2,9 milioni in tre anni.
Tratto i contratti annuali con i quattro clienti maggiori.
Esco con ogni agente una volta al mese e concordiamo un punto su cui lavorare.
# Forniture Esempio
Ho venduto nastri e film industriali a circa 80 clienti.
Ho recuperato un panificio perso risolvendo i ritardi di consegna.
Ho tenuto aggiornato il CRM perché le ferie fossero coperte.";

const HUMAN: [(&str, Lang, &str); 12] = [
    ("nurse en", Lang::En, NURSE_EN),
    ("warehouse en", Lang::En, WAREHOUSE_EN),
    ("developer en", Lang::En, DEVELOPER_EN),
    ("accountant en", Lang::En, ACCOUNTANT_EN),
    ("teacher en", Lang::En, TEACHER_EN),
    ("sales en", Lang::En, SALES_EN),
    ("nurse it", Lang::It, NURSE_IT),
    ("warehouse it", Lang::It, WAREHOUSE_IT),
    ("developer it", Lang::It, DEVELOPER_IT),
    ("accountant it", Lang::It, ACCOUNTANT_IT),
    ("teacher it", Lang::It, TEACHER_IT),
    ("sales it", Lang::It, SALES_IT),
];

const CLICHES: [(Lang, &str); 4] = [
    (
        Lang::En,
        "H: Passionate professional and thought leader
S: Results-driven, dynamic, motivated and creative team player with a proven track record in fast-paced environments!
Responsible for leveraging synergies, ensuring excellent communication skills.
Spearheaded innovative solutions, fostering a culture of success.
Delivered significant results.",
    ),
    (
        Lang::En,
        "S: Highly motivated self-starter who thinks outside the box, not only a go-getter but also a natural leader.
Successfully utilized cutting-edge tools to deliver world-class value.
Orchestrated game-changing initiatives, driving impact.
Added value across several departments, demonstrating a strong work ethic.",
    ),
    (
        Lang::It,
        "H: Professionista dinamico e proattivo
S: Persona orientata al risultato con comprovata esperienza, spiccate doti comunicative e consulenza a 360 gradi.
Responsabile di attività a valore aggiunto, garantendo efficienza.
Concluso con successo ogni progetto in un contesto dinamico e stimolante.
Ottenuti ottimi risultati.",
    ),
    (
        Lang::It,
        "S: Dinamico, motivato e flessibile, team player con ottime capacità relazionali e forte spirito di squadra!
Curate sinergie non solo interne ma anche esterne, favorendo la crescita.
Gestite soluzioni innovative per un'azienda leader del settore.
Capacità di lavorare sotto stress e voglia di mettersi in gioco.",
    ),
];

#[test]
fn ordinary_writing_is_left_alone() {
    let mut per_rule: BTreeMap<String, usize> = BTreeMap::new();
    let mut loud = Vec::new();
    for (name, lang, text) in HUMAN {
        let found = check(lang, text);
        for f in &found {
            *per_rule.entry(format!("{} ({:?})", f.rule, f.severity)).or_default() += 1;
            println!("{name}: {} {:?} {:?}", f.rule, f.severity, f.excerpt);
        }
        let warnings = found.iter().filter(|f| f.severity > Severity::Note).count();
        if warnings > 1 {
            loud.push(format!("{name}: {warnings} warnings"));
        }
    }
    println!("findings per rule on 12 texts: {per_rule:?}");
    assert!(loud.is_empty(), "{loud:?}");
}

#[test]
fn stock_phrases_are_reported() {
    for (lang, text) in CLICHES {
        let warnings: Vec<Finding> =
            check(lang, text).into_iter().filter(|f| f.severity == Severity::Warning).collect();
        assert!(warnings.len() >= 7, "{}: {warnings:#?}", warnings.len());
    }
}
