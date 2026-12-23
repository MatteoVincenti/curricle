//! Sentences that the person reads, in the two languages of the first release.

use curricle_text::Lang;

use crate::model::{Attention, Choice, Effect, Question};

/// Pick the wording for a language.
pub fn pick(lang: Lang, en: &'static str, it: &'static str) -> &'static str {
    match lang {
        Lang::En => en,
        Lang::It => it,
    }
}

fn question(text: &str, why: &str, choices: &[(&str, &str)], effect: Effect) -> Question {
    Question {
        id: String::new(),
        text: text.to_string(),
        why: why.to_string(),
        choices: choices
            .iter()
            .map(|(key, label)| Choice { key: (*key).to_string(), label: (*label).to_string() })
            .collect(),
        effect,
        application: None,
        requirement: None,
        entry: None,
        outcome: None,
    }
}

pub fn more_sources(lang: Lang) -> Question {
    question(
        pick(
            lang,
            "Do you have other documents about your work? An older resume, a LinkedIn export, certificates, a personal site, a reference letter.",
            "Hai altri documenti sul tuo lavoro? Un vecchio curriculum, l'esportazione di LinkedIn, attestati, un sito personale, una lettera di referenze.",
        ),
        pick(
            lang,
            "What is not written anywhere cannot be used.",
            "Quello che non è scritto da nessuna parte non si può usare.",
        ),
        &[
            ("yes", pick(lang, "Yes, I will add some", "Sì, ne aggiungo")),
            ("no", pick(lang, "No, go on", "No, andiamo avanti")),
        ],
        Effect::MoreSources,
    )
}

pub fn voice_mode(lang: Lang) -> Question {
    question(
        pick(lang, "How should your resume sound?", "Come deve suonare il tuo curriculum?"),
        pick(lang, "It decides the tone of every sentence.", "Decide il tono di ogni frase."),
        &[
            (
                "samples",
                pick(
                    lang,
                    "Like me: I will give you texts that I wrote",
                    "Come scrivo io: ti do dei testi scritti da me",
                ),
            ),
            (
                "questions",
                pick(lang, "I will answer three questions about tone", "Rispondo a tre domande sul tono"),
            ),
            ("plain", pick(lang, "Plain and direct, choose for me", "Semplice e diretto, scegli tu")),
        ],
        Effect::VoiceMode,
    )
}

pub fn voice_questions(lang: Lang) -> Vec<Question> {
    let why = pick(lang, "It goes into the voice guide.", "Entra nella guida alla voce.");
    vec![
        question(
            pick(
                lang,
                "How would a colleague describe the way you write or speak at work?",
                "Come descriverebbe un collega il tuo modo di scrivere o parlare al lavoro?",
            ),
            why,
            &[],
            Effect::VoiceAnswer,
        ),
        question(
            pick(
                lang,
                "Which words or phrases would you never want to read in your resume?",
                "Quali parole o frasi non vorresti mai leggere nel tuo curriculum?",
            ),
            why,
            &[],
            Effect::VoiceAnswer,
        ),
        question(
            pick(
                lang,
                "How much technical detail do you want for a reader who may not know your field?",
                "Quanto dettaglio tecnico vuoi per un lettore che potrebbe non conoscere il tuo campo?",
            ),
            why,
            &[],
            Effect::VoiceAnswer,
        ),
    ]
}

pub fn attention(lang: Lang, reason: Attention) -> &'static str {
    match reason {
        Attention::Negation => pick(
            lang,
            "there is a \"not\" here, in the sentence or in what you said before",
            "qui c'è un \"non\", nella frase o in quello che hai detto prima",
        ),
        Attention::Hedge => {
            pick(lang, "it sounds like a plan or an attempt", "sembra un progetto o un tentativo")
        }
        Attention::MixedResponsibility => pick(
            lang,
            "it is not clear how much of the work was yours",
            "non è chiaro quanta parte del lavoro fosse tua",
        ),
        Attention::Unfinished => pick(
            lang,
            "the line does not say plainly that you had it: did you?",
            "la riga non dice chiaramente che l'hai avuto: è così?",
        ),
        Attention::Unusual => pick(
            lang,
            "the sentence does not say plainly that you did it: did you?",
            "la frase non dice chiaramente che l'hai fatto tu: è così?",
        ),
        Attention::HigherTitle => {
            pick(lang, "it ranks above the titles of your jobs", "è più alto dei titoli dei tuoi lavori")
        }
        Attention::ThirdParty => pick(lang, "someone else wrote it", "lo ha scritto un'altra persona"),
        Attention::OtherPosition => pick(
            lang,
            "in the document it stands under another job",
            "nel documento sta sotto un altro lavoro",
        ),
        Attention::FromQuestion => pick(
            lang,
            "a name comes from the question, not from your words",
            "un nome viene dalla domanda, non dalle tue parole",
        ),
        Attention::JoinsFacts => pick(lang, "it joins several facts", "unisce più fatti"),
        Attention::UnknownName => pick(
            lang,
            "it contains a name that the facts do not have",
            "contiene un nome che i fatti non hanno",
        ),
        Attention::AddedNegation => {
            pick(lang, "it denies something that the facts do not", "nega qualcosa che i fatti non negano")
        }
        Attention::NewWords => {
            pick(lang, "most words are not in the facts", "gran parte delle parole non è nei fatti")
        }
        Attention::Summary => pick(lang, "it speaks for your whole career", "parla di tutta la tua carriera"),
        Attention::TranslatedTitle => pick(lang, "the job title is translated", "il titolo è tradotto"),
        Attention::OtherFigure => {
            pick(lang, "another source gives another figure", "un'altra fonte dà un'altra cifra")
        }
        Attention::Denied => pick(
            lang,
            "you also said the opposite: which one holds?",
            "hai detto anche il contrario: quale vale?",
        ),
        Attention::Refused => {
            pick(lang, "you had said no to this: is it true?", "a questo avevi detto no: è vero?")
        }
    }
}

/// A warning on the files, for the person. English readers get the detail of the check itself.
pub fn warning(lang: Lang, check: &str) -> Option<&'static str> {
    if lang == Lang::En {
        return None;
    }
    Some(match check {
        "pdf.size" => "il PDF è pesante: alcuni sistemi si fermano a 2 o 2,5 MB",
        "pdf.metadata" => "il PDF porta una proprietà che non ci aspettavamo",
        "pdf.author" => "l'autore indicato nel PDF non sei tu",
        "layout.last-page" => "l'ultima pagina ha solo poche righe: accorcia il testo o dagli respiro",
        "layout.font-size" => "il testo più piccolo è sotto i 9 punti",
        "layout.simple" => "qualche lettore potrebbe vedere più colonne o un'intestazione",
        "layout.images" => "ci sono immagini: il testo dentro non si legge",
        "sections.standard" => "non ci sono né esperienze di lavoro né progetti",
        "sections.education" => "manca la sezione sulla formazione",
        "dates.present" => "un lavoro non ha le date",
        _ => return None,
    })
}

/// Name and explanation of one of the eight measures.
pub fn measure(lang: Lang, name: &str) -> (&'static str, &'static str) {
    let (en, it) = match name {
        "requirement-alignment" => (
            (
                "Alignment",
                "Weighted credit of all the requirements. Open ones count 0 in the low value and 1 in the high one.",
            ),
            (
                "Allineamento",
                "Credito pesato di tutti i requisiti. Quelli aperti valgono 0 nel valore basso e 1 in quello alto.",
            ),
        ),
        "mandatory-coverage" => (
            ("Mandatory requirements", "The same, over the mandatory requirements alone."),
            ("Requisiti obbligatori", "Lo stesso, sui soli requisiti obbligatori."),
        ),
        "evidence-coverage" => (
            (
                "Requirements with evidence",
                "Share of the requirements, by weight, with at least one approved fact.",
            ),
            (
                "Requisiti con una prova",
                "Quota dei requisiti, in base al peso, con almeno un fatto approvato.",
            ),
        ),
        "evidence-confidence" => (
            (
                "Directness of the evidence",
                "How the cited facts reached the engine: 100 for files and pages, 90 for words typed in a terminal, 70 for words reported by the agent.",
            ),
            (
                "Quanto sono dirette le prove",
                "Come sono arrivati i fatti citati: 100 da file e pagine, 90 da parole scritte nel terminale, 70 da parole riferite dall'agente.",
            ),
        ),
        "resume-coverage" => (
            (
                "Coverage of this version",
                "Share of the supported requirements, by weight, whose facts appear in this version.",
            ),
            (
                "Copertura di questa versione",
                "Quota dei requisiti sostenuti, in base al peso, i cui fatti compaiono in questa versione.",
            ),
        ),
        "parsing-compatibility" => (
            (
                "Readable by programs",
                "Share of the printed texts that every reader gives back whole. It says nothing about a specific commercial product.",
            ),
            (
                "Leggibile dai programmi",
                "Quota dei testi stampati che ogni lettore restituisce interi. Non dice nulla su un prodotto commerciale specifico.",
            ),
        ),
        "editorial-quality" => (
            ("Lines without warnings", "Share of the lines without a warning from the writing rules."),
            ("Righe senza avvisi", "Quota delle righe senza un avviso delle regole di scrittura."),
        ),
        _ => (
            ("Separate reading", "Opinion of the recruiter and hiring manager roles. It is never a number."),
            ("Lettura separata", "Parere dei ruoli recruiter e responsabile. Non è mai un numero."),
        ),
    };
    match lang {
        Lang::En => en,
        Lang::It => it,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_warning_on_the_files_speaks_italian() {
        let checks = include_str!("ats.rs").split("#[cfg(test)]").next().unwrap_or_default();
        let mut seen = 0;
        for call in checks.split("c.verdict(").skip(1).filter(|c| c.contains("Status::Warn")) {
            let id = call.split('"').nth(1).unwrap_or_default();
            assert!(warning(Lang::It, id).is_some(), "{id}");
            seen += 1;
        }
        assert!(seen >= 10, "{seen}");
    }
}
