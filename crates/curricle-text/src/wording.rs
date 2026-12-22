//! Words that change how much a sentence claims: responsibility, negation, hedging, proficiency.
//!
//! The lists are deliberately conservative. A missed word makes the engine ask for a weaker sentence or for a
//! person's attention; it never makes a stronger claim pass.

use std::sync::LazyLock;

use regex::Regex;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// How much of the work a person claims.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// Helped, took part, supported.
    Contributed,
    /// Did the work.
    Executed,
    /// Directed other people or the whole initiative.
    Led,
    /// Founded it or answered for it.
    Owned,
}

/// The highest level that a text supports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Support {
    pub max: Level,
    /// The text mixes helping and leading, so a person must read it.
    pub ambiguous: bool,
}

#[allow(clippy::expect_used, reason = "the patterns are constants covered by the tests of this module")]
fn rx(pattern: &str) -> Regex {
    Regex::new(&format!("(?iu){pattern}")).expect("constant pattern")
}

static OWNED: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(owned|owns|owner|co-?owner|founded|co-?founded|co-?founder|founder|accountable for|sole responsib\w+|fondat[oaie]|fondatore|fondatrice|co-?fondat\w+|titolare|proprietari[oa])\b",
    )
});
static LED: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(led|lead|leads|leading|headed|heads|heading|head of|directed|directs|directing|director|supervis\w+|oversaw|oversee\w*|overseen|spearhead\w*|chaired|architected|masterminded|pioneered|guid(?:o|a|ato|ata|ati|ate|are|avo|ando|ai)|dirett[oaie]|direttore|direttrice|dirig\w+|capitanat\w+|a capo d\w+|capo ?(?:progetto|squadra|team|reparto)|team leader|tech lead|responsabile|ideat[oaie]|coordinator[ei]|coordinatrice)\b",
    )
});
/// "Lead time" is not leadership.
static LED_FALSE: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(lead(?:ing)? (?:time|times|generation|gen|magnet|scoring|to|provider|company|companies)|leads? (?:qualificat\w+|generat\w+)|guida (?:utente|tecnica|rapida|all\w*)|direct(?:ed)? (?:graph|acyclic))\b",
    )
});
static MANAGE: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(manag(?:e|ed|es|ing)|coordinat(?:e|ed|es|ing)|gest(?:ito|ita|iti|ite|ire|isco|ivo|endo)|coordinat[oaie]|coordin(?:o|are|avo|ando))\b(?:\W+\w+){0,4}?\W+(team|teams|people|staff|engineers?|developers?|reports|department|squad|squads|group|persone|risorse umane|collaborator[ei]|sviluppator[ei]|ingegner[ei]|tecnici|reparto|squadr[ae]|gruppo|dipendenti|consulenti|consultants?)\b",
    )
});
static CONTRIBUTED: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(contribut\w+|help(?:ed|ing|s)?|assist(?:ed|ing|s)?|support(?:ed|ing|s)?|participat\w+|took part|part of (?:a|the)|member of|worked (?:with|alongside)|contribui\w+|contribuit\w+|contributo|aiutat\w+|aiutando|aiuto|dato una mano|supportat\w+|supporto|affiancat\w+|affiancamento|partecipat\w+|partecipazione|collaborat\w+|collaborazione|parte del(?:la)? (?:team|squadra|gruppo)|membro)\b",
    )
});
static NEGATION: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"(\b(?:not|never|no|none|without|neither|nor|cannot|non|mai|senza|nessun\w*|né|neanche|nemmeno)\b|n['’]t\b)",
    )
});
static NEGATION_FALSE: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"(\bnot only\b|\bnon solo\b|\bno[- ](?:code|sql)\b|\bnon[- ]?profit\b|\bnon[- ](?:functional|blocking)\b|\bno\. ?\d)",
    )
});
static HEDGE: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(would(?: have)?|could have|should(?: have)?|supposed to|meant to|planned to|planning to|hoped to|tried to|trying to|almost|nearly|about to|expected to|the goal was|the aim was|avrei|avrebbe|avremmo|dovevo|dovevamo|dovrei|potrei|volevo|vorrei|quasi|tentato|provato a|cercato di|previsto|prevista|in programma|l['’]obiettivo era|sarebbe|ipotesi)\b",
    )
});
static PROFICIENCY: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(expert|expertise|advanced|proficient|proficiency|fluent|native speaker|mother tongue|mastery|master of|guru|senior-level|espert[oaie]|avanzat[oaie]|madrelingua|padronanza|fluente|ottima conoscenza|conoscenza approfondita|specialist[aei]?|[abc][12]\+?)\b",
    )
});

/// The highest level of responsibility that a source text supports.
pub fn support(text: &str) -> Support {
    let cleaned = LED_FALSE.replace_all(text, " ");
    let contributed = CONTRIBUTED.is_match(&cleaned);
    let strong = strongest(&cleaned);
    match (strong, contributed) {
        (Some(level), true) => Support { max: level, ambiguous: true },
        (Some(level), false) => Support { max: level, ambiguous: false },
        (None, true) => Support { max: Level::Contributed, ambiguous: false },
        (None, false) => Support { max: Level::Executed, ambiguous: false },
    }
}

/// The level that a generated sentence claims. Without a word for helping, it claims the work.
pub fn claimed(text: &str) -> Level {
    let cleaned = LED_FALSE.replace_all(text, " ");
    match strongest(&cleaned) {
        Some(level) => level,
        None if CONTRIBUTED.is_match(&cleaned) => Level::Contributed,
        None => Level::Executed,
    }
}

fn strongest(text: &str) -> Option<Level> {
    if OWNED.is_match(text) {
        Some(Level::Owned)
    } else if LED.is_match(text) || MANAGE.is_match(text) {
        Some(Level::Led)
    } else {
        None
    }
}

/// True when the sentence denies something. The person must confirm what is denied.
pub fn negated(text: &str) -> bool {
    NEGATION.is_match(&NEGATION_FALSE.replace_all(text, " "))
}

/// True when the sentence speaks of a plan, an attempt or a near miss.
pub fn hedged(text: &str) -> bool {
    HEDGE.is_match(text)
}

/// Words that state a degree of skill, lower-cased, in order of appearance.
pub fn proficiency(text: &str) -> Vec<String> {
    PROFICIENCY.find_iter(text).map(|m| m.as_str().to_lowercase()).collect()
}

/// Degrees of skill that mean the same in English and Italian.
pub fn degree(word: &str) -> &'static str {
    let w = word.to_lowercase();
    let is = |list: &[&str]| list.iter().any(|p| w.starts_with(p));
    if is(&["native", "mother", "madrelingua"]) {
        "native"
    } else if is(&["fluent", "fluente"]) {
        "fluent"
    } else if is(&["advanced", "avanzat", "proficien", "ottima", "conoscenza appr"]) {
        "advanced"
    } else {
        match w.trim_end_matches('+') {
            "a1" => "a1",
            "a2" => "a2",
            "b1" => "b1",
            "b2" => "b2",
            "c1" => "c1",
            "c2" => "c2",
            _ => "expert",
        }
    }
}

static RANKS: LazyLock<Vec<(u8, Regex)>> = LazyLock::new(|| {
    [
        (9, r"\b(ceo|cto|cfo|coo|cio|ciso|chief \w+ officer|founder|co-?founder|president|presidente|fondat(?:ore|rice)|amministrat(?:ore|rice) delegat[oa]|general manager|direttore generale)\b"),
        (8, r"\b(vice president|vp|svp|evp|vicepresidente)\b"),
        (7, r"\b(head of|director|direttore|direttrice|dirigente)\b"),
        (6, r"\b(manager|responsabile|supervisor|supervisore)\b"),
        (5, r"\b(lead|leader|principal|staff engineer|capo|coordinator|coordinatore|coordinatrice|referente)\b"),
        (4, r"\b(senior|sr)\b"),
        (2, r"\b(junior|jr|assistant|assistente|entry[- ]level)\b"),
        (1, r"\b(intern|internship|trainee|apprentice|stage|stagista|tirocin\w+|apprendista|praticante)\b"),
    ]
    .into_iter()
    .map(|(rank, pattern)| (rank, rx(pattern)))
    .collect()
});

/// A rough rank of a job title, only good for noticing that a translation raised it. An unmarked title is 3.
pub fn rank(title: &str) -> u8 {
    RANKS.iter().find(|(_, r)| r.is_match(title)).map_or(3, |(rank, _)| *rank)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helping_is_not_leading() {
        assert_eq!(support("Ho dato una mano nella migrazione a Kubernetes").max, Level::Contributed);
        assert_eq!(support("Helped the platform team move to Kubernetes").max, Level::Contributed);
        assert_eq!(claimed("Led the migration to Kubernetes"), Level::Led);
        assert_eq!(claimed("Spearheaded the migration"), Level::Led);
        assert_eq!(claimed("Ho guidato la migrazione"), Level::Led);
    }

    #[test]
    fn managing_a_tool_is_work_and_managing_people_is_leading() {
        assert_eq!(support("Managed the CI pipeline").max, Level::Executed);
        assert_eq!(support("Managed a team of 5 developers").max, Level::Led);
        assert_eq!(support("Gestito un gruppo di 4 persone").max, Level::Led);
        assert_eq!(support("Gestito il rilascio delle app").max, Level::Executed);
    }

    #[test]
    fn homonyms_do_not_lead() {
        assert_eq!(support("Reduced lead time by two days").max, Level::Executed);
        assert_eq!(support("Improved lead generation forms").max, Level::Executed);
    }

    #[test]
    fn mixed_sentences_ask_for_a_person() {
        assert_eq!(support("Helped lead the migration"), Support { max: Level::Led, ambiguous: true });
    }

    #[test]
    fn denials_plans_and_exceptions() {
        assert!(negated("I did not manage the budget"));
        assert!(negated("Non ho gestito il budget"));
        assert!(negated("We didn’t ship it"));
        assert!(!negated("Worked for a non-profit on NoSQL and no-code tools"));
        assert!(hedged("Avrei dovuto guidare il progetto"));
        assert!(hedged("I was supposed to lead the team"));
        assert!(!hedged("Ho guidato il progetto"));
    }

    #[test]
    fn proficiency_words_are_found() {
        assert_eq!(proficiency("Expert in Rust, English C1"), ["expert", "c1"]);
        assert!(proficiency("Used Rust in production").is_empty());
    }

    #[test]
    fn degrees_match_across_languages_and_titles_keep_their_rank() {
        assert_eq!(degree("madrelingua"), degree("native speaker"));
        assert_eq!(degree("Fluente"), degree("fluent"));
        assert_ne!(degree("B2"), degree("C1"));
        assert_eq!(rank("Responsabile IT"), rank("IT Manager"));
        assert_eq!(rank("Stagista sviluppatore"), rank("Software Engineering Intern"));
        assert!(rank("Head of Engineering") > rank("Sviluppatore Senior"));
    }
}
