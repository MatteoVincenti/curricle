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
pub(crate) fn rx(pattern: &str) -> Regex {
    Regex::new(&format!("(?iu){pattern}")).expect("constant pattern")
}

static OWNED: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(owned|owns|owner|co-?owner|founded|co-?founded|co-?founder|founder|accountable for|sole responsib\w+|fondat[oaie]|fondatore|fondatrice|co-?fondat\w+|titolare|proprietari[oa])\b",
    )
});
static LED: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(led|lead|leads|leading|headed|heads|heading|head of|directed|directs|directing|director|supervis\w+|oversaw|oversee\w*|overseen|spearhead\w*|chaired|architected|masterminded|pioneered|guid(?:o|a|ato|ata|ati|ate|are|avo|ando|ai)|dirett[oaie]|direttore|direttrice|dirig\w+|capitanat\w+|a capo d\w+|capo ?(?:progetto|squadra|team|reparto|turno|cantiere|sala|scout|officina|brigata|partita|area|settore|ufficio)|charge hand|took charge of|under me|(?:ran|runs|running|managed|managing) the (?:whole|entire)|ai miei ordini|sotto di me|(?:condott|condus|conduce)\w+ (?:un|una|il|la) (?:reparto|gruppo|team|squadra)|team leader|tech lead|responsabile|ideat[oaie]|coordinator[ei]|coordinatrice)\b",
    )
});
/// The forms of a bullet with no verb: "Coordinamento di una squadra", "Direzione lavori". "Assistente di
/// direzione" is no leading, so these stand at the beginning.
static LED_TASK: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"(?:^|[.;:,•–—-]\s+|\be )(?:direzione (?:lavori|artistica|tecnica|di|dei|del\w*|dell['’])|regia\b|coordinamento (?:di|dei|del\w*|dell['’])|guida (?:di|del\w*) (?:un|una|squadr\w+|grupp\w+|team)|conduzione (?:di|del\w*) (?:un|una|squadr\w+|grupp\w+|team))",
    )
});
/// "Lead time" is not leadership.
static LED_FALSE: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(lead(?:ing)? (?:time|times|generation|gen|magnet|scoring|to|provider|company|companies)|leads? (?:qualificat\w+|generat\w+)|(?:\d+|sales|show|new|inbound|outbound|warm|cold|qualified|web|business|incoming|more|the|of|up|with|from|into|generat\w+|convert\w+|chas\w+|track\w+|manag\w+|follow\w+|qualif\w+) leads|(?:presa|linea|vendita|vendite|esperienza|contatto|rapporto|in|trasmissione) dirett[aoe]|guida (?:utente|tecnica|rapida|all\w*)|direct(?:ed)? (?:graph|acyclic)|(?:without|under|no|senza|sotto) (?:the |la |my |direct |diretta |constant )?supervis\w+)\b",
    )
});
static MANAGE: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(manag(?:e|ed|es|ing)|coordinat(?:e|ed|es|ing)|gest(?:ito|ita|iti|ite|ire|isco|ivo|endo|ione)|coordinat[oaie]|coordin(?:o|are|avo|ando))\b(?:\W+\w+){0,4}?\W+(team|teams|people|staff|engineers?|developers?|reports|department|squad|squads|group|persone|risorse umane|collaborator[ei]|sviluppator[ei]|ingegner[ei]|tecnici|reparto|squadr[ae]|brigat[ae]|gruppo|dipendenti|consulenti|consultants?|volunteers?|volontari[eo]?)\b",
    )
});
/// The same with the people named by their trade. Only a figure or an adjective may stand between: "managed
/// the rota for 12 nurses" leads nobody.
static MANAGE_TRADE: LazyLock<Regex> = LazyLock::new(|| {
    let trades = "nurses teachers cooks chefs waiters waitresses bartenders baristas mechanics drivers workers \
        technicians assistants interns trainees apprentices employees analysts designers salespeople agents \
        operators cleaners guards electricians plumbers carpenters welders carers caregivers therapists doctors \
        physicians midwives paramedics instructors coaches tutors educators researchers scientists testers \
        accountants supervisors managers colleagues contractors freelancers associates receptionists porters \
        couriers pickers packers bakers gardeners translators editors writers journalists architects officers \
        stewards programmers \
        infermier[ie] insegnanti docenti maestr[ei] cuoch[ie] camerier[ie] baristi meccanic[ih]e? operai[e]? \
        autisti addett[ie] impiegat[ie] stagist[ie] tirocinanti apprendist[ie] analist[ie] commess[ie] venditor[ie] \
        magazzinier[ie] elettricist[ie] idraulici muratori saldatori medici ostetriche educator[ie] ricercator[ie] \
        assistenti receptionist collegh[ie] progettisti grafici redattor[ie] traduttor[ie] operator[ie] \
        lavorator[ie] programmator[ie] volontarie responsabili";
    let trades: Vec<&str> = trades.split_whitespace().collect();
    rx(&format!(
        r"\b(?:manag(?:e|ed|es|ing)|coordinat(?:e|ed|es|ing)|gest(?:ito|ita|iti|ite|ire|isco|ivo|endo|ione(?: e formazione)? di)|coordinat[oaie]|coordin(?:o|are|avo|ando))\s+(?:(?:the work of|il lavoro d(?:i|ei|egli|elle|ella|el))\s+)?(?:(?:\d+|the|a|an|up|to|over|other|all|new|junior|senior|night|two|three|four|five|six|seven|eight|nine|ten|twelve|fifteen|twenty|i|gli|le|due|tre|quattro|cinque|sei|sette|otto|nove|dieci|dodici|quindici|venti|oltre|altri|altre|nuovi|nuove|circa|about|some|several|alcuni|alcune)\s+){{0,3}}(?:{})\b",
        trades.join("|")
    ))
});
static CONTRIBUTED: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(contribut\w+|help(?:ed|ing|s)?|assist(?:ed|ing|s)?|support(?:ed|ing|s)?|participat\w+|took part|part of (?:a|the)|member of|worked (?:with|alongside)|contribui\w+|contribuit\w+|contributo|aiutat\w+|aiutando|aiuto|dato una mano|supportat\w+|supporto|affianc\w+|assist(?:o|evo|endo|iamo|evamo)|aiut(?:o|avo|iamo|avamo)|support(?:o|avo|iamo|avamo|ando)|partecipat\w+|partecipazione|collaborat\w+|collaborazione|parte del(?:la)? (?:team|squadra|gruppo)|membro)\b",
    )
});
pub(crate) static NEGATION: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"(\b(?:not|never|no|none|without|neither|nor|cannot|non|mai|senza|nessun\w*|né|neanche|nemmeno)\b|n['’]t\b)",
    )
});
pub(crate) static NEGATION_FALSE: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        // A target that was met is no plan.
        r"(\b(?:superat[oi]|raggiunt[oi]|centrat[oi]|exceed(?:ed|ing)|met|reach(?:ed|ing)|hit|beat(?:ing)?) (?:l['’]obiettivo|gli obiettivi|the (?:goal|target|aim|objective)s?)\b|\bnot only\b|\bnon solo\b|\bno (?:code|sql)\b|\bnon ?profit\b|\bnon (?:functional|blocking)\b|\bnon?-\w+|\bno\. ?\d)",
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

/// The words with which a text claims to have led or owned something.
pub fn responsibility(text: &str) -> Vec<String> {
    let cleaned = LED_FALSE.replace_all(text, " ");
    [&*OWNED, &*LED, &*LED_TASK, &*MANAGE, &*MANAGE_TRADE]
        .iter()
        .flat_map(|r| r.find_iter(&cleaned).map(|m| m.as_str().to_string()).collect::<Vec<_>>())
        .collect()
}

/// How often a text denies something, apart from denials that take nothing back.
pub fn denials(text: &str) -> usize {
    NEGATION.find_iter(&crate::denial::harmless(text)).count()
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

/// "Managed 12 doctors", and not "managed 12 doctors' appointments" or "gestivo le assistenti vocali".
fn manages(text: &str) -> bool {
    let people = |end: usize| {
        let after = &text[end..];
        let thing = after.trim_start().to_lowercase();
        !after.starts_with(['\'', '’'])
            && !["vocal", "virtual", "digital", "software"].iter().any(|w| thing.starts_with(w))
    };
    MANAGE.find_iter(text).chain(MANAGE_TRADE.find_iter(text)).any(|m| people(m.end()))
}

fn strongest(text: &str) -> Option<Level> {
    if OWNED.is_match(text) {
        Some(Level::Owned)
    } else if LED.is_match(text) || LED_TASK.is_match(text) || manages(text) {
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
    // "For almost three years" doubts nothing.
    HEDGE.is_match(&crate::denial::harmless(text))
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
    fn people_led_are_named_also_by_their_trade() {
        for text in [
            "I coordinated 4 teachers on the school exchange project",
            "I managed 3 cooks",
            "Managed 12 junior nurses",
            "Ho coordinato 5 meccanici nell'officina",
            "Ho coordinato 4 infermieri nel turno di notte",
        ] {
            assert_eq!(support(text).max, Level::Led, "{text}");
        }
        for text in
            ["Managed the rota for 12 nurses", "Managed 40 servers", "Ho gestito i turni di 12 infermieri"]
        {
            assert_eq!(support(text).max, Level::Executed, "{text}");
        }
    }

    #[test]
    fn helping_is_not_leading() {
        assert_eq!(support("Ho dato una mano nella migrazione a Kubernetes").max, Level::Contributed);
        assert_eq!(support("Helped the platform team move to Kubernetes").max, Level::Contributed);
        assert_eq!(claimed("Led the migration to Kubernetes"), Level::Led);
        assert_eq!(claimed("Followed up trade-show leads in HubSpot"), Level::Executed);
        assert_eq!(claimed("Registrazione in presa diretta con Pro Tools"), Level::Executed);
        assert_eq!(claimed("She leads a team of 4"), Level::Led);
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
