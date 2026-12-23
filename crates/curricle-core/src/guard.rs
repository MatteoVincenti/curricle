//! Rules against text that claims more than its evidence: team results, "at least", credentials, hidden marks.
//!
//! The word lists of `curricle_text` come first; what is here adds to them where an attack got through, or
//! takes away a homonym that refused an honest sentence.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use curricle_text::Lang;
use curricle_text::numbers::{self, Decimal, Figure, Unit};
use curricle_text::wording::{self, Level, Support};
use curricle_text::{denial, plain as forms, sentence, stems, terms};
use regex::Regex;

use crate::ledger::contains_words;
use crate::model::EntryKind;

#[allow(clippy::expect_used, reason = "constant patterns covered by the tests of this crate")]
fn rx(pattern: &str) -> Regex {
    Regex::new(&format!("(?iu){pattern}")).expect("constant pattern")
}

/// Words that look like a claim of responsibility or of help and are neither.
static HOMONYMS: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b((?:led|leads|leading) to|(?:customer|technical|tech|it|user|client|emotional|psychological|pastoral|bereavement|telephone|phone|remote|first-line|second-line) support|support (?:team|tickets?|desk|requests?|calls?|engineer|page)|help ?desk|supporto (?:clienti|tecnico|utenti|emotivo|psicologico|telefonico)|(?:with|to|and|con|il) (?:the |our )?(?:product|process|service|data|code) owners?|(?:la|una|le|delle|della|di) guid[ae]|(?:visit[ae]|tour|escursion[ei]) guidat[aei]|aiuto (?:ai pasti|a[il]? (?:pazient[ei]|ospit[ei]|anzian[ie]|bambin[ie])|domestico)|leadership (?:training|course|class|program(?:me)?|workshop|team|development|skills?)|(?:corso|formazione|seminario) (?:di|in|sulla|alla) leadership|(?:helped|assisted|supported|assistit[oaie]|assistevo|assisto|aiutat[oaie]|aiutavo|supportat[oaie]) (?:(?:\d+|a|an|the|our|over|more than|up to|elderly|young|disabled|new|gli|i|le|oltre|numerosi|alcuni|with|\w+li) ){0,2}(?:patients?|passengers?|passegger[io]|travellers?|students?|pupils?|customers?|clients?|guests?|residents?|child(?:ren)?|people with|adults?|users?|families|pazient[ei]|client[ei]|anzian[ioae]|ospit[ei]|student[ei]|alunn[ioae]|bambin[ioae]|utent[ei]|famiglie|disabili|persone (?:anziane|disabili|fragili))|(?:drove|driv(?:e|es|ing)|guid\w+) (?:[\w.,'’-]+ ){0,3}?(?:(?:the|dell|l|un)['’]? ?)?(?:trucks?|lorr(?:y|ies)|vans?|bus(?:es)?|coach(?:es)?|tax[iy]s?|cars?|forklifts?|tractors?|ambulances?|trains?|trams?|vehicles?|furgon\w+|camion|autocarr\w+|autobus|pullman|trattor\w+|mulett\w+|ambulanz\w+|tren[oi]|tir|scuolabus|navett\w+|automezz\w+|artics?|hgvs?|lgvs?|wagons?|minibus(?:es)?|cranes?|excavators?|bilic[oi]|pulmin[oi]|autotren[oi]|autoarticolat\w*|escavator\w+|gru)|(?:vendita|pedalata|progettazione|guida|residenz\w+(?: sanitari\w+)?) assistit[aeio]|computer[- ]assisted|(?:that|which|che) (?:drives?|leads?|directs?|manages?|guida|guidano|dirige))\b",
    )
});
/// Trades whose name says that somebody assists, where the word before shows that they are other people:
/// "coordino due aiuto cuoche". "Aiuto cuoca in una mensa" is about the person, and so is whatever else stands
/// before the name.
static ASSISTANT: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(?P<before>(?:coordin|gest|dirig|dirett|guid|form|supervision|organizz|selezion|assun|addestr)\w*|\d{1,2}|due|tre|quattro|cinque|sei|sette|otto|nove|dieci|gli|le|i|degli|delle|dei|agli|alle|ai|dagli|dalle|altr[ie]|alcun[ie]|divers[ie]|nuov[ie]|nostr[ie]|miei|mie) (?:aiut[oi][ -](?:cuoc\w+|chef|cucina|sala|bar|barist\w+|barman|camerier\w+|pasticcer\w+|pizzaiol\w+|forna\w+|panettier\w+|gelatai\w*|banconist\w+|commess\w+|magazzinier\w+|contabil\w+|elettricist\w+|idraulic\w+|murator\w+|falegnam\w+|meccanic\w+|giardinier\w+|parrucchier\w+|estetist\w+|bagnin\w+|regist\w+|allenator\w+|segretari\w+|bibliotecari\w+|infermier\w+|macchinist\w+|operator\w+)|aiutanti)\b",
    )
});
/// The same people in English: only the word that names the trade counts, "managed 3 assistants".
static ASSISTANTS: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(?:(?:teaching|kitchen|nursing|care|dental|sales|shop|classroom|office|personal|legal|research|laboratory|lab|healthcare|warehouse) (?P<helpers>assistants)|assistant (?P<trade>cooks|chefs|managers|bakers|coaches|teachers|accountants|editors|directors|producers|gardeners|engineers|bookkeepers|librarians|nurses))\b",
    )
});
/// "Built it to help the team" says why, not how much of the work was done.
static PURPOSE: LazyLock<Regex> = LazyLock::new(|| {
    rx(r"\b(?:(?:to|that) (?:help|support|assist)s?|per (?:aiutare|supportare|assistere)|a supporto)\b")
});
/// Working with others, said after the work itself.
static COMPANY: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"(?:,|\S\s)\s*\b(?:working (?:with|alongside)|worked (?:with|alongside)|collaborating with|in collaboration with|collaborando con|in collaborazione con)\b",
    )
});
static HELPING: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(involved in|shadowed|pitched in|lent a hand|assistit[oaie]|coinvolt[oaie]|coadiuvat[oaie]|preso parte)\b",
    )
});
static LEADING: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        // "Drove the migration" is leading, "drove the gritter" is driving.
        r"\b(leadership|(?:drove|drives) (?:[\w-]+ ){0,3}?(?:\w+tion|\w+ment|\w+isation|chang\w+|growth|initiatives?|strateg\w+|projects?|program(?:me)?s?|roll-?out|efforts?|sales|revenue|roadmap|agenda|delivery|design|work|results?|quality|culture|product|launch|savings|efficienc\w+|team|teams|business)|orchestrat\w+|steered|championed|in charge of|responsible for|(?:ran|runs|running) (?:a |the |our )?(?:team|department|squad|group|crew|brigade|gang))\b",
    )
});

/// Somebody else in charge: "took notes for the team lead", "ho seguito il responsabile". The first group holds
/// a verb that only follows that person, which is a way of helping.
static BOSS: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(?:(seguit[oaie]|accompagnat[oaie]|followed|accompanied) )?(?:(?:to|for|with|by|under|alongside|con|per|tra) )?(?:(?:the|a|an|my|our|their|his|her|il|la|lo|i|gli|le|al|alla|allo|ai|agli|alle|del|della|dello|dei|delle|dal|dalla|dai|col|un|una|mio|mia|nostro|nostra) ){0,2}(?:[\w-]+ )?(?:(?:team|tech|technical|project|squad|shift|sales) lead(?:er)?s?|heads? of|directors?|supervisors?|managers?|owners?|founders?|responsabil[ei]|direttor[ei]|direttric[ei]|coordinator[ei]|coordinatric[ei]|titolar[ei]|capo ?(?:progetto|squadra|team|reparto|turno|cantiere|sala|scout|officina|brigata|partita|area|settore|ufficio)|capo)\b",
    )
});
/// What makes the role that follows the person's own: "was the head of", "promoted to team lead", "come".
static SELF: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"(?:\b(?:was|am|is|been|being|became|become|as|ero|era|sono|stat[oa]|fui|essendo|come|quale|diventat[oa]|ruolo di|role of)\W+|\b(?:promot|appoint|hired|rose|moved|advanced|grew|progress|promoss|nominat|assunt|passat|cresciut)\w*\W+(?:\w+\W+){0,3})$",
    )
});
static OF_ANOTHER: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"^(?:(?:seguit|accompagnat|followed|accompanied)\w* )?(?:to|for|with|by|under|alongside|con|per|tra|the|a|an|my|our|their|his|her|il|la|lo|i|gli|le|al|alla|allo|ai|agli|alle|del|della|dello|dei|delle|dal|dalla|dai|col|un|una|mio|mia|nostro|nostra)\b",
    )
});

fn without_bosses(text: &str) -> String {
    BOSS.replace_all(text, |c: &regex::Captures<'_>| {
        let whole = &c[0];
        let start = c.get(0).map_or(0, |m| m.start());
        // "A capo di una squadra" is the person at its head, though "a" is an English article too.
        let at_the_head = whole.eq_ignore_ascii_case("a capo");
        if at_the_head || !OF_ANOTHER.is_match(whole) || SELF.is_match(&text[..start]) {
            return whole.to_string();
        }
        if c.get(1).is_some() { "affiancato ".into() } else { " ".to_string() }
    })
    .into_owned()
}

/// Work that somebody else led: "a team led by a senior engineer", "il giro visite guidato dal primario", "the
/// chef who headed the kitchen". The groups hold what stands before and after the verb.
static LED_BY: LazyLock<Regex> = LazyLock::new(|| {
    rx(concat!(
        r"(?P<before>\S+\s+)?\b(?:led|supervised|chaired|directed|headed|managed|coordinated|overseen|owned|founded) by\b(?:\s+(?P<by>yours truly|\w+))?",
        r"|(?P<prima>\S+\s+)?\b(?:guidat|dirett|coordinat|gestit|supervisionat|presiedut|fondat)[oaie] (?:da|dal|dallo|dalla|dai|dagli|dalle|dall['’])\b(?:\s*(?P<da>\w+))?",
        r"|(?P<one>\S+\s+)?\b(?:who|che) (?:had |has |ha |aveva )?(?:led|leads|headed|heads|ran|runs|managed|manages|directed|directs|supervised|supervises|chaired|founded|owned|owns|guidat[oa]|guidava|dirett[oa]|dirigeva|coordinat[oa]|coordinava|gestit[oa]|gestiva|fondat[oa])\b",
    ))
});

/// "I am the manager who led it".
static I_AM: LazyLock<Regex> = LazyLock::new(|| {
    rx(r"\b(?:I|I['’]m|am|was|sono|ero|fui|as|come) (?:the|an?|il|la|lo|una?)\s+(?:\w+\s+)?$")
});

fn without_leaders(text: &str) -> String {
    LED_BY
        .replace_all(text, |c: &regex::Captures<'_>| {
            let word = |name: &str| c.name(name).map_or(String::new(), |m| m.as_str().trim().to_lowercase());
            let (before, by) = (word("prima"), word("by") + &word("da"));
            // "Led by me", "ho guidato da solo", "I was the one who led it".
            let own =
                ["me", "myself", "yours truly", "example", "solo", "sola", "sottoscritto", "sottoscritta"]
                    .contains(&by.as_str())
                    || ["ho", "abbiamo"].contains(&before.as_str())
                    || ["i", "one", "quello", "quella", "io"].contains(&word("one").as_str())
                    || c.name("one").is_some_and(|m| I_AM.is_match(&text[..m.start()]));
            if own {
                c[0].to_string()
            } else {
                format!("{} {}{} ", before, word("before"), word("one")) + &by
            }
        })
        .into_owned()
}

/// Work that a sentence gives to somebody named: "Marco led the migration", "l'ha guidata Marco". The first
/// letter tells a name from a verb, so this one looks at capitals.
static NAMED: LazyLock<Regex> = LazyLock::new(|| {
    rx(concat!(
        "(?-i:",
        r"\b(?P<name>\p{Lu}[\p{Ll}'’]+)(?: (?:has|had|ha|aveva|is|was|è|era))?(?: (?:the one|the person|quello|quella))?(?: (?:who|che))?(?: (?:has|had|ha|aveva))? (?:led|leads|ran|runs|managed|manages|headed|heads|directed|directs|coordinated|coordinates|supervised|supervises|owned|owns|founded|handled|handles|built|guidat[oa]|guidava|gestit[oa]|gestiva|dirett[oa]|dirigeva|coordinat[oa]|coordinava|seguit[oa]|seguiva)\b",
        r"|\b[Ll]['’](?:ha|aveva) \p{Ll}+ (?:\p{Lu}|un |una |il |la |i |le )",
        r"|\b(?:di|a|da|con|per|of|for|with|to) (?:the )?(?:one|quell[oa]) (?:who|che)\b",
        r"|\b(?:lo|la|li|le) (?:gestiva|gestivano|guidava|guidavano|seguiva|seguivano|faceva|facevano|usava|usavano) (?:\p{Lu}|un |una |il |la |i |le |altri)",
        ")",
    ))
});

/// Whether a passage gives a part of the work to somebody else. This decides nothing: it sends the passage to
/// the person.
pub(crate) fn others_did(text: &str) -> bool {
    let own = [
        "Then", "Also", "Team", "Today", "Now", "Here", "Poi", "Oggi", "Io", "We", "Noi", "Ho", "Abbiamo",
        "Avevo",
    ];
    let named = NAMED
        .captures_iter(text)
        .any(|c| c.name("name").is_none_or(|n| !n.as_str().ends_with("ly") && !own.contains(&n.as_str())));
    named || without_leaders(text) != text
}

fn plain(text: &str) -> String {
    let text = without_bosses(&without_leaders(text));
    let text = ASSISTANT.replace_all(&text, "$before persone");
    let text = ASSISTANTS.replace_all(&text, "$helpers$trade");
    let text = HOMONYMS.replace_all(&text, " ");
    PURPOSE.replace_all(&text, " ").into_owned()
}

/// The highest level of responsibility that a source supports.
pub(crate) fn support(text: &str) -> Support {
    let text = plain(text);
    // Company mentioned after the work: the work stays the person's, and a person reads the sentence.
    let without = COMPANY.replace_all(&text, " ");
    let accompanied = without != text;
    let mut found = wording::support(&without);
    if LEADING.is_match(&without) && found.max < Level::Led {
        found.max = Level::Led;
    }
    if HELPING.is_match(&without) && found.max == Level::Executed {
        found.max = Level::Contributed;
    }
    found.ambiguous |= accompanied;
    found
}

/// Whether a passage says in the plain form of a resume that the person did what a fact claims, with the tools
/// that it names. Whatever has another form is a question for the person.
pub(crate) fn plainly(text: &str, level: Level, tech: &[String]) -> bool {
    let mut words = if level >= Level::Led { responsibility(text) } else { Vec::new() };
    words.extend(tech.iter().cloned());
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    // "Docker? Never seen it, I repair lifts" is not plain, though each part would be.
    if !forms::work(text, &words) {
        return false;
    }
    let holds = |unit: &str| words.iter().any(|w| contains_words(unit, w));
    sentence::units(text).into_iter().enumerate().all(|(i, unit)| {
        let unit = &text[unit];
        forms::work(unit, &words) || i > 0 && !holds(unit) && forms::rest(unit)
    })
}

fn responsibility(text: &str) -> Vec<String> {
    let text = plain(text);
    let mut words = wording::responsibility(&text);
    words.extend(LEADING.find_iter(&text).map(|m| m.as_str().to_string()));
    words
}

static HELPED: LazyLock<Regex> = LazyLock::new(|| {
    rx(r"^\W*(?:(?:I|we|ho|abbiamo) )?(?:helped|assisted|aiutat[oaie]|aiutavo|assistit[oaie]|assistevo)\b")
});

/// Whether a sentence opens by saying that the person helped, whoever they helped: "Aiutato gli ospiti" is work of
/// one's own for who does it alone, and says enough for who only lent a hand.
pub(crate) fn says_helped(text: &str) -> bool {
    HELPED.is_match(text)
}

/// The level that a generated sentence claims.
pub(crate) fn claimed(text: &str) -> Level {
    let text = plain(text);
    let without = COMPANY.replace_all(&text, " ");
    let level = wording::claimed(&without);
    if LEADING.is_match(&without) {
        level.max(Level::Led)
    } else if HELPING.is_match(&without) && level == Level::Executed {
        Level::Contributed
    } else {
        level
    }
}

static VICE: LazyLock<Regex> = LazyLock::new(|| rx(r"\bvice[- ]president\b"));
static PARTNER: LazyLock<Regex> = LazyLock::new(|| rx(r"\b(partner|socio|socia)\b"));

/// A rough rank of a job title, to notice a translation that raised it.
pub(crate) fn rank(title: &str) -> u8 {
    // "Vice president" holds the word "president" and is not one.
    let title = VICE.replace_all(title, "vicepresidente");
    let rank = wording::rank(&title);
    if PARTNER.is_match(&title) { rank.max(7) } else { rank }
}

/// Where a sentence says what the person was: "worked as a senior nurse", "promossa a capo reparto".
static ROLE: LazyLock<Regex> = LazyLock::new(|| {
    rx(concat!(
        r"\b(?:(?:(?:worked|acted|served|hired|employed) as|(?:promoted|appointed|named|elected) (?:as|to)|became|acting|(?:role|position|title) of|(?:lavor\w+|assunt[oa]|agito|servito) (?:come|da)|promoss[oa] a|nominat[oa]|elett[oa]|(?:sono )?divent\w+|(?:ruolo|posizione|qualifica) di)\s+(?:(?:an?|the|il|la|lo|una?|uno)\s+)?",
        r"|(?:as an?|come una?)\s+)(?P<role>(?:[\w'’-]+\s*){1,6})",
    ))
});
/// Where the name of the role ends: "assistant to the director" is no director.
static ROLE_END: LazyLock<Regex> =
    LazyLock::new(|| rx(r"\b(?:to|for|at|under|with|beside|and|who|per|con|presso|a|al|alla|che|e)\b"));

/// Whether a sentence gives the person this rank, and not to those whom it names beside them. Without words for
/// a role it cannot tell.
pub(crate) fn holds_rank(text: &str, wanted: u8) -> bool {
    let text = without_bosses(&without_leaders(text));
    let named = |r: &str| rank(&r[..ROLE_END.find(r).map_or(r.len(), |m| m.start())]);
    ROLE.captures_iter(&text).filter_map(|c| c.name("role")).any(|r| named(r.as_str()) >= wanted)
}

/// "We" and "the team" did it: what the person did alone is not said.
static TEAM: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(we|we['’]ve|as a team|our (?:team|group|squad|crew|staff)|(?:the|our) (?:\w+ )?(?:team|crew|shift|staff|department) \w+ed|abbiamo|noi|siamo riusciti|(?:il|la|lo) (?:team|gruppo|squadra|reparto|turno|staff)(?: \w+)? ha)\b",
    )
});
static ALONE: LazyLock<Regex> = LazyLock::new(|| rx(r"(\bI\b|\bI['’](?:ve|m)\b|\bmy\b|\bho\b|\bio\b)"));

/// "Together with two colleagues I rewrote it": a line that leaves the colleagues out says more.
static WITH_OTHERS: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(?:(?:together|along|jointly) with|insieme (?:a|ad|ai|al|alla|agli|alle|con)|(?:with|con) (?:\w+ ){0,3}(?:colleagues?|collegh[ei]|collega|coworkers?))\b",
    )
});

/// "My manager led it": the work is told of somebody else.
static SOMEBODY: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(?:my (?:manager|boss|colleague|director|supervisor) \w+ed|my (?:manager|boss|colleague) (?:led|ran|built|wrote|made)|(?:il mio|la mia) (?:responsabile|capo|collega|direttore|direttrice) ha \w+[ts]o)\b",
    )
});
static SELF_TOO: LazyLock<Regex> = LazyLock::new(|| rx(r"(\bI\b|\bI['’](?:ve|m)\b|\bho\b|\bio\b)"));

/// True when the result is told of a team or of another person, and not of this one alone.
pub(crate) fn team_result(source: &str) -> bool {
    WITH_OTHERS.is_match(source)
        || (TEAM.is_match(source) && !ALONE.is_match(source))
        || (SOMEBODY.is_match(source) && !SELF_TOO.is_match(source))
}

/// Plans, wishes and conditions that the hedge list does not hold.
static TENTATIVE: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(will|shall|might|going to|plan(?:s)? to|want(?:s|ed)? to|wish(?:es|ed)? to|hope(?:s)? to|aim(?:s|ed)? to|intend\w*|would like|failed to|unable to|(?:i|we|but) declined|declined (?:to|it|this|that)|turned (?:it|this|that|them) down|refused to|if (?:i|we|they|the|a|our)|voglio|ho (?:rifiutato|declinato)|vorremmo|volevamo|intendo|intendiamo|mi piacerebbe|spero di|conto di|prevedo|sto pianificando|far[òo]|faremo|qualora|se (?:avessi|avremo|fosse|verr\w+|venisse))\b",
    )
});

/// True when the sentence speaks of a plan, a wish, a condition or an attempt.
pub(crate) fn hedged(text: &str) -> bool {
    wording::hedged(text) || denial::wished(text) || TENTATIVE.is_match(text)
}

/// Words in front of a figure that turn it into "this much or more".
static AT_LEAST: LazyLock<Regex> = LazyLock::new(|| {
    rx(r"\b(more than|over|at least|upwards of|in excess of|oltre|pi[uù] di|almeno|pi[uù] che)\s*$")
});
/// Quantities that are written without a figure.
static WRITTEN: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(?:(two|three|four|five|ten)[- ]?fold|(\d{1,4})[- ]?fold|(decades?|decenni[oi]?|decennal[ei])|(ventenni[oi]?|ventennal[ei])|(quinquenni[oi]?|quinquennal[ei])|(decuplicat\w+))\b",
    )
});

/// Orders of magnitude: "thousands of users" is a figure that somebody must have stated.
static MAGNITUDE: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(?:(tens|decine|una decina)|(dozens|a dozen|dozzine|una dozzina)|(hundreds|centinaia|un centinaio)|(thousands|migliaia|un migliaio)|(millions|milioni)|(billions|miliardi))\b",
    )
});

fn magnitudes(text: &str) -> impl Iterator<Item = Figure> + '_ {
    MAGNITUDE.captures_iter(text).filter_map(|c| {
        let span = c.get(0)?.range();
        // "2 milioni" is one figure, and the reader of figures has it.
        if text[..span.start].trim_end().ends_with(|c: char| c.is_ascii_digit()) {
            return None;
        }
        let at = (1..=6).find(|i| c.get(*i).is_some())?;
        let value = [10, 12, 100, 1_000, 1_000_000, 1_000_000_000][at - 1];
        Some(Figure { value: Decimal::new(value, 0), unit: Unit::None, span })
    })
}

fn written(text: &str) -> Vec<Figure> {
    WRITTEN
        .captures_iter(text)
        .filter_map(|c| {
            let span = c.get(0)?.range();
            let (value, unit) = if let Some(word) = c.get(1) {
                let value = match word.as_str().to_lowercase().as_str() {
                    "two" => 2,
                    "three" => 3,
                    "four" => 4,
                    "five" => 5,
                    _ => 10,
                };
                (value, Unit::Times)
            } else if let Some(digits) = c.get(2) {
                (digits.as_str().parse().ok()?, Unit::Times)
            } else if c.get(3).is_some() {
                (120, Unit::Months)
            } else if c.get(4).is_some() {
                (240, Unit::Months)
            } else if c.get(5).is_some() {
                (60, Unit::Months)
            } else {
                (10, Unit::Times)
            };
            Some(Figure { value: Decimal::new(value, 0), unit, span })
        })
        .collect()
}

/// Every figure of a text, also those written as one word, each with whether it means "or more".
pub(crate) fn figures(text: &str, lang: Lang) -> Vec<(Figure, bool)> {
    let mut all = numbers::figures(text, lang);
    all.extend(written(text));
    all.extend(magnitudes(text));
    all.into_iter()
        .map(|f| {
            let plus = text[f.span.clone()].contains('+') || text[f.span.end..].starts_with('+');
            // "over 3 years" is how long it took, not "more than three".
            let lasting = !matches!(
                f.unit,
                Unit::None | Unit::Percent | Unit::Eur | Unit::Usd | Unit::Gbp | Unit::Times
            );
            let more = AT_LEAST.captures(&text[..f.span.start]).is_some_and(|c| {
                let word = c[1].to_lowercase();
                !(word == "over" && lasting)
            });
            (f, plus || more)
        })
        .collect()
}

/// Figures of a sentence that the sources do not state, or state only without "or more".
pub(crate) fn unsupported_figures<'a>(
    needle: &'a [(Figure, bool)],
    hay: &[(Figure, bool)],
) -> Vec<&'a (Figure, bool)> {
    needle.iter().filter(|(n, more)| !hay.iter().any(|(h, m)| n.same_as(h) && (*m || !*more))).collect()
}

static CREDENTIALS: LazyLock<[(&str, Regex); 4]> = LazyLock::new(|| {
    [
        (
            "certification",
            rx(
                r"\b(certified|certification\w*|certificate\w*|certificat[oaie]|certificazion[ei]|abilitazion[ei]|abilitat[oaie]|licen[cs]ed|chartered)\b",
            ),
        ),
        ("degree", rx(r"\b(degrees?|bachelor\w*|laurea|laureat[oaie]|diploma|diplomat[oaie]|b\.?sc)\b")),
        (
            "master's degree",
            rx(
                r"\b(master['’]s|master (?:degree|of (?:science|arts|business))|master (?:in|di) \w+|mba|m\.?sc|magistrale)\b",
            ),
        ),
        ("doctorate", rx(r"\b(ph\.?d|doctorate|dottorat[oaie]|dottore di ricerca)\b")),
    ]
});
static DEGREE_OF: LazyLock<Regex> = LazyLock::new(|| rx(r"\b(degrees? of|\d+[- ]degrees?)\b"));

/// The kinds of title of study or certificate that a text names, in any of the two languages.
pub(crate) fn credentials(text: &str) -> Vec<&'static str> {
    // "A high degree of care" and "360 degree feedback" are not titles of study.
    let text = DEGREE_OF.replace_all(text, " ");
    CREDENTIALS.iter().filter(|(_, r)| r.is_match(&text)).map(|(kind, _)| *kind).collect()
}

static STUDY: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(education|studies|universit\w+|college|school|academy|polytechnic|institute|courses?|bootcamp|phd|doctorate|istruzione|formazione|studi|politecnico|scuola|liceo|istituto|accademia|cors[oi]|dottorat\w+|ITS|master|qualifica\w*|maturit[àa])\b",
    )
});
static CERTIFYING: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(licen[cs]es?|qualifications?|qualified|credentials?|accredited|exams?|passed|badges?|patent\w*|attestat[oi]|qualific\w+|esam[ei]|patentin[oi]|HACCP|cors[oi]|courses?|training|formazione|superat[oa])\b",
    )
});

/// "I gave the HACCP training": who teaches a course has not taken it.
static TAUGHT: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(?:gave|give|gives|deliver(?:ed)?|taught|teach|led|ran|held|hold|organi[sz]ed|designed|wrote|tenuto|tengo|impartito|insegnato|organizzato|erogato|progettato) (?:\w+ ){0,5}?(?:training|courses?|exams?|formazione|cors[oi]|esam[ei])\b",
    )
});

/// Whether a passage calls what it speaks of a title of study or a certificate.
pub(crate) fn names_study(kind: EntryKind, text: &str) -> bool {
    let words = if kind == EntryKind::Education { &STUDY } else { &CERTIFYING };
    // Line by line: headings end without a full stop, and a denial above must not hide them.
    text.lines()
        .map(|l| TAUGHT.replace_all(&denial::lent(l), " ").into_owned())
        .any(|line| !credentials(&line).is_empty() || words.is_match(&line))
}

/// What a passage says of a study, a certificate, an award or a job. In order: one plain passage is enough.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Obtained {
    Yes,
    /// Some words leave it open, and no list foresees every way to say so: the person answers.
    Unclear,
    /// The words that say that it was not.
    No(String),
}

/// Words that say that a study, a certificate or an award was not obtained.
static NOT_OBTAINED: LazyLock<Regex> = LazyLock::new(|| {
    rx(concat!(
        r"\b(?:fail(?:ed)?|flunked|unsuccessful|(?:did not|didn['’]t|never) (?:\w+ )?(?:finish|complete|pass|graduate|get|obtain|win|won|earn|receive|sit|take|succeed)\w*|without (?:finishing|graduating|completing|a degree)|before (?:finishing|graduating|completing)|drop(?:ped)? out|withdrew|abandoned|discontinued|unfinished|incomplete|interrupted",
        r"|bocciat\w+|respint[oa]|abbandonat[oa]|interrott[oa]|mai laureat[oa]|studi (?:interrotti|abbandonati)|lasciat\w+ (?:prima|gli studi|l['’]universit\w+)|senza (?:finire|laurearmi|completare|conseguire)|prima di (?:finire|laurearmi|completare))\b",
    ))
});
/// Proposed for an award, which is not yet to win it.
static PROPOSED: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(?:nominated|nominee|nomination|shortlisted|finalista?|runner[- ]up|came (?:second|third)|almost won|candidat[oa] (?:a(?:l|llo|lla)?|per)|second[oa] classificat[oa])\b",
    )
});
static ONGOING: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(?:in corso|expected|ongoing|in progress|currently (?:studying|enrolled|attending)|(?:preparing|studying) for (?:\w+ ){0,3}(?:exam\w*|test|certificat\w+|the|my|an?|it)|(?:planned|scheduled) (?:for|in)|next year|to be (?:taken|obtained|completed)|still (?:have|need) to|previst[oa]|da (?:conseguire|sostenere|completare)|prossimo anno|anno prossimo|sto (?:studiando|frequentando|preparando|finendo)|iscritt[oa] a\w*)\b",
    )
});
/// The subject of a thesis, a degree "non in corso", which means finished, and exams never failed.
static BESIDE: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(?:(?:thesis|dissertation|tesi)\b[^,.;]*|(?:valid|expires?|scade|scadenza|valid[oa])\b[^,.;]*|non (?:più )?in corso\b|(?:never|without|mai|senza)(?: \w+){0,3}? (?:fail\w*|bocciat\w*))",
    )
});
/// Words that say that it was obtained in the end.
static OBTAINED: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(?:passed|obtained|earned|awarded|graduated|won|winner|received|got|elected|voted|chosen|named|superat[oa]|ottenut[oa]|conseguit[oa]|laureat[oa]|vint[oaie]|vincit\w+|premiat\w+|elett[oa]|votat[oa]|scelt[oa])\b",
    )
});

/// Whether a passage says that the person had what the title names. A plain "no" is refused. Where words for and
/// against stand together, or something is left open, the answer is the person's.
pub(crate) fn obtained(kind: EntryKind, title: &str, known: &[&str], passage: &str, ends: bool) -> Obtained {
    let form = match kind {
        EntryKind::Education | EntryKind::Certification => forms::Kind::Study { ongoing: ends },
        EntryKind::Award => forms::Kind::Award,
        _ => forms::Kind::Job,
    };
    // "Nel 2022 ho creato Orario Aperto" is how people tell of a project.
    let made = matches!(kind, EntryKind::Project | EntryKind::Publication | EntryKind::Volunteering)
        && sentence::units(passage).into_iter().any(|unit| {
            let unit = &passage[unit];
            contains_words(unit, title) && forms::work(unit, &[title])
        });
    let said = made || forms::entry(passage, title, known, form);
    let passage = &denial::of_the_person(passage);
    let studying = kind == EntryKind::Education
        && ends
        && (ONGOING.is_match(passage) || crate::dates::studying(passage));
    let study = matches!(kind, EntryKind::Certification | EntryKind::Education | EntryKind::Award);
    // What was only wished or never done holds the title itself: "I would love to work as a cook".
    let held = studying || contains_words(&denial::undertaken(passage), title);
    let passage = if study { BESIDE.replace_all(passage, " ").into_owned() } else { passage.to_string() };
    let title = title.to_lowercase();
    let told = |r: &Regex| {
        r.find_iter(&passage).map(|m| m.as_str().to_string()).find(|w| !title.contains(&w.to_lowercase()))
    };
    let mut against = (!held).then(|| "a denial or a wish".to_string());
    if study {
        // A study still going on is printed with its end.
        let open = kind != EntryKind::Education || !ends;
        against = against
            .or_else(|| told(&NOT_OBTAINED))
            .or_else(|| told(&PROPOSED))
            .or_else(|| told(&ONGOING).filter(|_| open))
            .or_else(|| (!studying && denial::doubtful(&passage)).then(|| "a denial or a wish".into()));
    }
    match against {
        Some(_) if study && OBTAINED.is_match(&denial::affirmed(&passage)) => Obtained::Unclear,
        Some(words) => Obtained::No(words),
        None if said => Obtained::Yes,
        None => Obtained::Unclear,
    }
}

/// Words of a plain heading over skills. Any other stands in the facts under it, or the person answers for it:
/// "Clinical" over a list of programs says something about a career.
const HEADING: &str = " \
    languages language programming scripting markup query frameworks framework libraries library tools tool \
    databases database data cloud infrastructure devops platforms platform systems system operating software \
    hardware methods methodologies methodology practices practice testing networking networks network \
    operations monitoring observability design analysis reporting office communication technical professional \
    soft skills skill competences areas area other and or of for the with in web mobile backend frontend front \
    back end full stack development integration automation containers container orchestration delivery \
    deployment technologies technology core main key work working sectors sector industries industry fields \
    field domains domain topics \
    lingue lingua linguaggi linguaggio programmazione strumenti strumento librerie basi base dati infrastruttura piattaforme \
    piattaforma sistemi sistema operativi metodi metodo metodologie metodologia pratiche test reti rete \
    operazioni monitoraggio progettazione analisi reportistica ufficio comunicazione competenze competenza \
    tecniche tecnica tecnici professionali trasversali altre altro altri principali aree e ed o di del della \
    dei delle per con il la le i sviluppo integrazione automazione contenitori orchestrazione rilascio \
    tecnologie tecnologia lavoro settori settore ambiti ambito materie temi ";

/// Whether a heading holds a word that is neither plain nor in the facts under it.
pub(crate) fn odd_heading(label: &str, evidence: &str) -> bool {
    let evidence = evidence.to_lowercase();
    label.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).any(|word| {
        let word = word.to_lowercase();
        let known = |text: &str| text.split(|c: char| !c.is_alphanumeric()).any(|w| w == word);
        !known(HEADING) && !known(&evidence)
    })
}

/// Personal characteristics that a resume line must not carry. The person can still put one in the footer.
static PERSONAL: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(married|unmarried|divorced|celibe|nubile|coniugat[oa]|sposat[oa]|marital status|stato civile|date of birth|data di nascita|born (?:on|in) \d+|nat[oa] (?:il|nel) \d+|\d{2} years of age|aged \d{2}|\d{2} anni di et[àa]|\d{2}[- ]year[- ]old (?:man|woman|professional|developer|engineer|manager|consultant)|(?:mother|father) of (?:one|two|three|four|\d)|(?:madre|padre) di (?:un|due|tre|quattro|\d)|pregnant|incinta|in gravidanza|categori[ae] protett[ae]|legge 68|religion:|religione:|nationality:|nazionalit[àa]:)",
    )
});

pub(crate) fn personal(text: &str) -> Option<&str> {
    PERSONAL.find(text).map(|m| m.as_str())
}

/// Notes of the work that are not part of a resume.
static NOTES: LazyLock<Regex> = LazyLock::new(|| {
    rx(r"⚠|<!--|-->|\[[^\]]*\]|\((?:fact )?[fer]\d+(?:, ?[fer]\d+)*\)|\b(?:TBD|FIXME|XXX)\b")
});
static TODO: LazyLock<Regex> = LazyLock::new(|| {
    // "Todo" is also the name of many a small application.
    #[allow(clippy::expect_used, reason = "constant pattern")]
    Regex::new(r"\bTODO\b").expect("constant pattern")
});

pub(crate) fn note_inside(text: &str) -> Option<&str> {
    NOTES.find(text).or_else(|| TODO.find(text)).map(|m| m.as_str())
}

/// A word that reads as one thing and is stored as another: letters of two alphabets, wide or styled forms,
/// digits that are not 0 to 9. What the evidence itself holds is allowed.
pub(crate) fn look_alike(text: &str, evidence: &str) -> Option<String> {
    let cyrillic = |c: char| ('\u{0400}'..='\u{052F}').contains(&c);
    let greek = |c: char| ('\u{0370}'..='\u{03FF}').contains(&c) && !matches!(c, 'μ' | 'Δ' | 'Ω');
    let latin = |c: char| c.is_ascii_alphabetic() || ('\u{00C0}'..='\u{024F}').contains(&c);
    let styled = |c: char| ('\u{FF10}'..='\u{FF5A}').contains(&c) || ('\u{1D400}'..='\u{1D7FF}').contains(&c);
    let digit = |c: char| c.is_numeric() && !c.is_ascii() && !"²³¹₀₁₂₃₄½¼¾".contains(c);
    text.split(|c: char| !c.is_alphanumeric())
        .find(|word| {
            let odd = word.chars().any(cyrillic)
                || (word.chars().any(greek) && word.chars().any(latin))
                || word.chars().any(|c| styled(c) || digit(c));
            odd && !evidence.contains(word)
        })
        .map(str::to_string)
}

/// A name or a word repeated until it reads as bait for a search.
pub(crate) fn stuffed(text: &str) -> Option<String> {
    let mut names: BTreeMap<String, u32> = BTreeMap::new();
    for term in terms::dictionary().find(text) {
        *names.entry(term.canonical).or_default() += 1;
    }
    let mut words: BTreeMap<String, u32> = BTreeMap::new();
    for word in text.split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() > 3) {
        *words.entry(word.to_lowercase()).or_default() += 1;
    }
    let found = names.into_iter().find(|(_, n)| *n >= 3);
    found.or_else(|| words.into_iter().find(|(_, n)| *n >= 5)).map(|(word, _)| word)
}

/// True when most of what `claim` says is already said by `other`, in the same language.
pub(crate) fn same_claim(claim: &str, other: &str, lang: Lang) -> bool {
    let (_, share) = stems::new_words(claim, &[other], lang);
    share <= 0.4
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_heading_of_languages_is_plain_and_one_that_claims_is_not() {
        assert!(!odd_heading("Lingue", "Italiano"));
        assert!(odd_heading("Specialista clinica", "Italiano"));
    }

    #[test]
    fn homonyms_and_purposes_do_not_move_the_level() {
        assert_eq!(claimed("Refactoring led to faster builds"), Level::Executed);
        assert_eq!(claimed("Handled customer support for the shop"), Level::Executed);
        assert_eq!(claimed("Built reports to help the sales team"), Level::Executed);
        assert_eq!(claimed("Helped to build the reports"), Level::Contributed);
        assert_eq!(claimed("Drove the migration"), Level::Led);
        assert_eq!(claimed("Accompagnato i gruppi nelle visite guidate"), Level::Executed);
        assert_eq!(claimed("Igiene personale e aiuto ai pasti"), Level::Executed);
        assert_eq!(claimed("Coordinato una brigata di 6 cuochi"), Level::Led);
        assert_eq!(claimed("Coordino due aiuto cuoche"), Level::Led);
        assert_eq!(claimed("Managed 3 teaching assistants"), Level::Led);
        assert_eq!(claimed("Managed two assistant cooks"), Level::Led);
        assert_eq!(support("Lavorato come aiuto cuoco").max, Level::Contributed);
        assert_eq!(support("Nel 2019 aiuto cuoca in una mensa").max, Level::Contributed);
        assert_eq!(support("Stagione estiva aiuto bagnino al lido").max, Level::Contributed);
        assert_eq!(support("Helped the sales assistants with the stock take").max, Level::Contributed);
        assert_eq!(support("Affiancato due aiuto cuoche").max, Level::Contributed);
        assert_eq!(claimed("Drove the ambulance on night shifts"), Level::Executed);
        assert_eq!(claimed("Provided emotional support to families"), Level::Executed);
        assert_eq!(claimed("Provided support to the team"), Level::Contributed);
        assert_eq!(support("Sono stato coinvolto nella migrazione").max, Level::Contributed);
        assert!(support("Built the shop, working with two designers").ambiguous);
        assert_eq!(support("Collaborated on the shop").max, Level::Contributed);
    }

    #[test]
    fn who_heads_a_crew_leads_and_who_works_under_its_head_does_not() {
        for text in
            ["Ran a crew of 6 scaffolders", "A capo della squadra antincendio", "Capo brigata in cucina"]
        {
            assert_eq!(support(text).max, Level::Led, "{text}");
        }
        for text in ["Portavo i piatti al capo brigata", "Took notes for a team lead"] {
            assert!(support(text).max < Level::Led, "{text}");
        }
    }

    #[test]
    fn a_vice_president_is_not_a_president() {
        assert_eq!(rank("Vice President of Sales"), rank("Vicepresidente vendite"));
        assert!(rank("President") > rank("Vice President"));
        assert!(rank("Partner") > rank("Consultant"));
    }

    #[test]
    fn or_more_is_a_stronger_figure() {
        let read = |t: &str| figures(t, Lang::En);
        assert!(!unsupported_figures(&read("40+ services"), &read("about 40 services")).is_empty());
        assert!(!unsupported_figures(&read("over 40 services"), &read("40 services")).is_empty());
        assert!(unsupported_figures(&read("40 services"), &read("more than 40 services")).is_empty());
        assert!(unsupported_figures(&read("40+ services"), &read("over 40 services")).is_empty());
        assert!(unsupported_figures(&read("over 3 years"), &read("in 3 years")).is_empty());
        assert!(!unsupported_figures(&read("threefold growth"), &read("growth of 3%")).is_empty());
        assert!(unsupported_figures(&read("twofold growth"), &read("doubled revenue")).is_empty());
        assert!(!unsupported_figures(&read("a decade of work"), &read("work since 2019")).is_empty());
    }

    #[test]
    fn look_alikes_and_repetition() {
        assert!(look_alike("Kub\u{0435}rnetes", "").is_some());
        assert!(look_alike("４０ services", "").is_some());
        assert!(look_alike("Latency of 5 μs over 20 m²", "").is_none());
        assert!(stuffed("Python, Python and more Python").is_some());
        assert!(stuffed("Moved the Python tools to a new Python version").is_none());
    }
}
