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
        Attention::Negation => pick(lang, "the sentence contains a \"not\"", "la frase contiene un \"non\""),
        Attention::Hedge => {
            pick(lang, "it sounds like a plan or an attempt", "sembra un progetto o un tentativo")
        }
        Attention::MixedResponsibility => {
            pick(lang, "did you lead it or help?", "lo hai guidato o hai aiutato?")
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
    }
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
