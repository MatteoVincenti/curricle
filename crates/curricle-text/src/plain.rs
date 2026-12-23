//! The plain forms in which a resume says what somebody did or had. Any other form is a question for the person.
//!
//! No list of doubts is ever complete: "Kubernetes is Greek to me" holds none of the words of `denial`. So this
//! module works the other way round. It knows how plain lines are made, and what it does not know is not plain.
//! The words are data: `data/plain.toml`.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;
use serde::Deserialize;

use crate::lint::{Tense, Verb, english_forms, italian_forms};
use crate::wording::rx;

#[derive(Debug, Deserialize)]
struct File {
    en: English,
    it: Italian,
    had: Both,
    held: Held,
}

#[derive(Debug, Deserialize)]
struct English {
    verbs: String,
    doubled: String,
    irregular: Vec<Vec<String>>,
    nouns: String,
    unless: String,
    list: String,
}

#[derive(Debug, Deserialize)]
struct Italian {
    are: String,
    ire: String,
    ere: String,
    irregular: Vec<Vec<String>>,
    nouns: String,
    both: String,
    never: String,
    unless: String,
    list: String,
}

#[derive(Debug, Deserialize)]
struct Both {
    en: String,
    it: String,
}

#[derive(Debug, Deserialize)]
struct Held {
    job: String,
    study: String,
}

/// The vocabulary, with every form of its verbs.
struct Known {
    /// Forms that tell of something done, or that open a task.
    verbs: HashSet<String>,
    /// Forms that can also be a noun: "work", "design", "gestione".
    nouns: HashSet<String>,
    /// First person of a verb and name of a thing: "controllo", "negozio", "medico".
    both: HashSet<String>,
    /// Italian forms that say "I" or "we" and "now": "seguo", "seguiamo".
    now: HashSet<String>,
    /// English forms that say, after another word, what somebody else did: "Marco built".
    past: HashSet<String>,
    /// Words that end like the name of a task and tell of none: "fallimento", "iscrizione".
    never: HashSet<String>,
    unless: Regex,
    list: HashSet<String>,
    had: HashSet<String>,
    job: Regex,
    study: Regex,
}

fn set(words: &[&str]) -> HashSet<String> {
    words.iter().flat_map(|w| w.split_whitespace()).map(str::to_string).collect()
}

/// Lines and bars separate the patterns.
fn any(patterns: &str) -> String {
    patterns.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("|")
}

static KNOWN: LazyLock<Known> = LazyLock::new(|| {
    #[allow(clippy::expect_used, reason = "the embedded words are parsed by the tests of this module")]
    let file: File = toml::from_str(include_str!("../data/plain.toml")).expect("embedded words");
    let one = |words: &str| words.split_whitespace().map(|w| vec![w.to_string()]).collect::<Vec<_>>();
    let mut english = one(&file.en.verbs);
    for base in file.en.doubled.split_whitespace() {
        let last = base.chars().last().unwrap_or_default();
        english.push(vec![base.into(), format!("{base}{last}ed"), format!("{base}{last}ing")]);
        // "Travelled" and "traveled" are both in use.
        english.push(vec![base.into(), format!("{base}ed"), format!("{base}ing")]);
    }
    english.extend(file.en.irregular);
    let mut italian = one(&file.it.are);
    italian.extend(one(&file.it.ire));
    italian.extend(one(&file.it.ere));
    let mut verbs: HashSet<String> = HashSet::new();
    for verb in &italian {
        let stem = &verb[0][..verb[0].len() - 3];
        let vowel = &verb[0][verb[0].len() - 3..verb[0].len() - 2];
        // "Organizzava" is somebody else.
        verbs.extend(["vo", "vamo"].map(|end| format!("{stem}{vowel}{end}")));
    }
    // "Organizza" is somebody else, or an order.
    let listed: HashSet<String> = file.it.irregular.iter().flatten().cloned().collect();
    let mine = |form: &str, verb: &Verb| {
        verb.tense != Tense::Present
            || listed.contains(form)
            || form.ends_with("iamo")
            || form.ends_with('o') && !form.ends_with("ano") && !form.ends_with("ono")
    };
    italian.extend(file.it.irregular);
    // A bare form is also a noun, and "work in AutoCAD was for Dana" tells of no work.
    const PAST_TOO: [&str; 5] = ["cut", "put", "set", "spread", "split"];
    let bare = english.iter().map(|v| v[0].clone()).filter(|v| !PAST_TOO.contains(&v.as_str()));
    let bare: HashSet<String> = bare.collect();
    let mut past = HashSet::new();
    for (form, verb) in english_forms(&english).into_iter().filter(|(f, _)| !bare.contains(f)) {
        if verb.tense == Tense::Past && !PAST_TOO.contains(&form.as_str()) {
            past.insert(form.clone());
        }
        verbs.insert(form);
    }
    let infinitives: HashSet<String> = italian.iter().map(|v| v[0].clone()).collect();
    let forms = italian_forms(&italian).into_iter().filter(|(f, v)| mine(f, v) && !infinitives.contains(f));
    let mut now = HashSet::new();
    for (form, verb) in forms {
        if verb.tense == Tense::Present {
            now.insert(form.clone());
        }
        verbs.insert(form);
    }
    // Forms of rare verbs that are common words: "uno" of "unire", "data" of "dare".
    for word in ["uno", "data", "date", "dati", "fate", "fata", "fati", "bed", "bes", "bing", "fo"] {
        verbs.remove(word);
    }
    let mut nouns = set(&[&file.en.nouns, &file.it.nouns]);
    nouns.extend(bare);
    nouns.extend(infinitives);
    Known {
        verbs,
        nouns,
        both: set(&[&file.it.both]),
        now,
        past,
        never: set(&[&file.it.never]),
        unless: rx(&format!(r"^(?:{}|{})\b", any(&file.en.unless), any(&file.it.unless))),
        list: set(&[&file.en.list, &file.it.list]),
        had: set(&[&file.had.en, &file.had.it]),
        job: rx(&format!(r"(?:^|[\s,;:.–—|-])(?:{})$", any(&file.held.job))),
        study: rx(&format!(r"(?:^|[\s,;:.–—|-])(?:{})$", any(&file.held.study))),
    }
});

/// How a clause begins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Start {
    /// With "I", or with a verb that says "I" by itself: "seguivo".
    Own,
    /// With something that was done, and no word on who did it: "Built", "Gestito".
    Plain,
    /// With the name of a task: "Gestione degli ordini", "Managing orders". Nobody is named, so what follows may
    /// still give the work to somebody else.
    Task,
    /// With no verb: a circumstance, or one more name of a list.
    Open,
    /// With anything else.
    Odd,
}

/// Where one clause ends and another begins.
static CLAUSE: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"[,;:()\n]|[.!?](?:\s|$)|\s[–—|·-]\s|\b(?:and|but|while|whereas|although|though|until|because|so|e|ed|ma|però|mentre|invece|anche se|finché|perché|quindi)\b",
    )
});
static MARK: LazyLock<Regex> = LazyLock::new(|| rx(r"^(?:[\s•●▪◦‣·#|>*+–—-]|\d{1,2}[.)]\s|\*\*)+"));
/// How people begin to speak: "So, ...", "Allora, ...".
static FILLER: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"^(?:(?:so|well|oh|(?:and )?yes|e sì|yeah|honestly|basically|sì|allora|guardi|guarda|beh|be['’]|ecco|dunque|diciamo che|diciamo|poi|poi anche|currently|now|attualmente|adesso|oggi|al momento)\b[\s,:]*)+",
    )
});
/// "Paid a student to crunch the survey in SPSS".
static FOR_ME: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"^(?:paid|hired|commissioned|engaged|contracted|employed|brought in|pagato|ingaggiato|incaricato|assunto)\b.{2,60}?\b(?:to|per|di) \w+",
    )
});
static AIM: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(?:to (?:ensure|verify|determine|check|identify|confirm|make sure)|per (?:assicurare|garantire|verificare)) .*$",
    )
});
static SOMEBODY: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(?:i|we|he|she|they|it|you|my|our|his|her|their|io|noi|lui|lei|loro|mi|ci|si|vi|ho|abbiamo|ha|hanno|mi[oa]|miei|mie|nostr[oaie]|su[oa]|suoi|sue)\b",
    )
});
static WITH: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\w.*\s(?:in|on|with|w/|via|using|con|su|tramite|usando)\s(?:(?:il|the) )?(?:(?:programma|gestionale|software|sistema|program|system) )?(?:[\w.+-]+(?:,| and| e|/) ?){0,2}$",
    )
});
static IS: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(?:was|wasn['’]t|were|weren['’]t|is|isn['’]t|are|aren['’]t|fell|falls|went|goes|belong\w*|remain\w*)\b",
    )
});
static DETERMINER: LazyLock<Regex> =
    LazyLock::new(|| rx(r"^(?:(?:the|an?|my|our|his|her|their|il|la|lo|i|gli|le|un|una|uno)\b|l['’])"));
static SAID: LazyLock<Regex> = LazyLock::new(|| {
    rx(r"\b(?:that|if|whether|what|che|se|come se|quello che)\s*$|\bpiù che\b|\bmore than\s*$")
});
/// Words before the verb that change nothing.
static BEFORE: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"^(?:(?:i|we|i['’]ve|we['’]ve|i have|we have|io|noi|ho|abbiamo|mi|ci|ne|lo|la|li|le|yes|sì|si|then|also|often|always|once|daily|regularly|first|later|now|currently|together|anche|poi|spesso|sempre|ogni giorno|inoltre|attualmente|oggi|insieme|tuttora|come|as|ha)\b|l['’]|[\w-]{2,}(?:ly|mente)\b|\d[\d/.-]*\b)[\s,]*",
    )
});
/// "Mentored by Marco", "Gestito dal capo": somebody else did it. "Reduced by 20%" and "by hand" name nobody.
static BY: LazyLock<Regex> = LazyLock::new(|| {
    rx(concat!(
        r"^\w+ (?:[\w-]+ ){0,3}?(?:",
        r"by (?:(?:my|our|the|an?|his|her|their|another|other|others|someone|somebody|colleagues?)\b|(?-i:\p{Lu}))",
        r"|da (?:(?:un|una|altri|altre|chi|colleghi)\b|(?-i:\p{Lu}))|da(?:l|llo|lla|i|gli|lle) \p{L}|dall['’]\p{L})",
    ))
});
/// "Completed by the vendor", "curata dall'impresa": what stands before the word for "by", and who did it.
static DONE_BY: LazyLock<Regex> = LazyLock::new(|| {
    rx(concat!(
        r"(?P<before>(?:\p{L}+ ){1,3})(?:(?P<by>by|da|dal|dallo|dalla|dai|dagli|dalle) |dall['’])",
        r"(?P<who>\p{L}+(?: \p{L}+)?)",
    ))
});
/// "By a third" tells how much.
static MUCH: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\bby (?:an?|over an?|almost an?|nearly an?|the) (?:third|quarter|half|fifth|tenth|factor|day|week|month|year|hour)\b",
    )
});
/// "Commissionata ogni inverno a una cooperativa", "ho fatto fare il sito da un amico". "Dati" and "date" are also nouns, "inserimento dati a sistema",
/// so these need somebody after them.
static GIVEN: LazyLock<Regex> = LazyLock::new(|| {
    rx(concat!(
        r"\b(?:commissionat|assegnat|demandat|cedut|lasciat|passat)[oaie] (?:in \p{L}+ )?(?:ogni \p{L}+ )?(?:(?:a|ad|al|allo|alla|ai|agli|alle) |all['’])\p{L}+",
        r"|\bdat[oaie] (?:in (?:gestione|appalto|affido|carico|mano|outsourcing)|ad? un[ao]?)\b|\bdat[oaie] a (?-i:\p{Lu}\p{Ll})",
        r"|\b(?:fatto|faccio|facciamo|facevo|facevamo) \p{L}+(?:[aei]|r)re\b[^,;.]* (?:(?:da|dal|dallo|dalla|dai|dagli|dalle) |dall['’])\p{L}",
    ))
});
/// "The magazine, which our neighbour lays out in InDesign", "the walk that the vicar led".
static OF_OTHERS: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(?:that|which|whom|che|cui) (?:the|our|my|his|her|their|an?|he|she|they|somebody|someone|il|lo|la|i|gli|le|un|una|mi[oa]|nostr[oaie]|lui|lei|loro)\b",
    )
});
/// "I trained before Cerner arrived".
static EARLIER: LazyLock<Regex> =
    LazyLock::new(|| rx(r"\b(?:before|until|prima (?:di|che|dell['’]|del|della|che arrivasse)|finché)\s*$"));
/// Adverbs that take back what follows them.
static WEAK: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"^(?:nearly|barely|hardly|scarcely|supposedly|theoretically|potentially|allegedly|merely|purely|reportedly|difficilmente|teoricamente|raramente|potenzialmente|scarsamente|presumibilmente|eventualmente|solamente|unicamente)\b",
    )
});
/// "I was responsible for", "sono referente per". After any other "was" something happened to the person.
static AM: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"^(?:(?:am|was|were|been|i['’]m|sono|ero|eravamo|siamo)\s+(?:(?:the|a|an|il|la|lo|un|una|l['’]|solely|jointly|also|anche|stat[oa])\s*)*(responsible|accountable|in charge|lead|head|responsabile|referente|incaricat[oa]|addett[oa]|\w+ing)|(?:mi sono|ci siamo) (?:anche |sempre |personalmente )?(?:occupat[oaie]|pres[oaie] cura) d(?:i|el|ei|egli|ella|elle|ello|ell))\b",
    )
});
/// A circumstance before the subject: "In 2021 I led", "Nel 2022 ho creato".
static CIRCUMSTANCE: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"^(?:in|at|during|from|since|for|with|within|across|on|after|over|before|between|under|through|to|by|using|via|as|every|each|of|nel|nell['’]|nella|nei|negli|nelle|dal|dalla|dall['’]|durante|presso|per|con|da|a|al|alla|ai|su|sul|sulla|tra|fra|dopo|prima|ogni|di|del|della|dei|come|tramite|usando|che|which|that|who|where|when|the|a|an|il|la|lo|i|gli|le|un|una)\b",
    )
});
static SUBJECT: LazyLock<Regex> =
    LazyLock::new(|| rx(r"\s(?:(?-i:I)|we|ho|abbiamo|mi sono|\w+[aei]v(?:o|amo))\s"));
/// "Nel mio reparto seguo 12 pazienti". Many of these forms are also nouns, "uso", "controllo", so an object follows.
static NOW: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\s(?P<verb>\p{L}+(?:o|iamo)) (?:il|lo|la|i|gli|le|un|uno|una|circa|tutt[ioae]|ogni|anche|\d+)\b|\s(?P<short>\p{L}+(?:o|iamo)) l['’]",
    )
});
/// Words that make a line with no verb of the person's say something else.
static TURNED: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(?:went|goes|go|was|were|is|are|be|belong\w*|remain\w*|stay\w*|no|not|none|never|nil|zero|nothing|missing|lacking|only|just|still|pending|planned|next|soon|later|others|other people|someone|somebody|era|erano|è|sono|rest(?:a|ano|ava|avano|at[oaie])|riman\w*|spetta(?:va|no|vano)?|tocc\w+|affidat\w*|delegat[oaie]|appaltat[oaie]|esclus[oaie]|in appalto|outsourced|subcontracted|contracted out|rimast\w*|andat\w*|passat\w*|nessun\w*|niente|nulla|non|mai|manca\w*|solo|soltanto|ancora|(?:da|di|a|ad|per) altri|altri (?:l['’]\s?)?(?:hanno|avevano|\w+vano)|prossim(?:[oaie]|amente)|prest\w|domani|tomorrow)\b",
    )
});

/// "Modellazione in Revit, mai appresa": a clause of its own that denies what stands before it.
static TAKEN_BACK: LazyLock<Regex> = LazyLock::new(|| {
    rx(r"^\W*(?:but |ma |e |and )?(?:not|never|non|mai|esclus[oaie]|delegat[oaie] a|excluded)\b")
});
/// Work that went out of the house, or was over before the person came.
static ELSEWHERE: LazyLock<Regex> = LazyLock::new(|| {
    rx(concat!(
        r"\b(?:outsourced|subcontracted|contracted out|externally|esternamente|esternalizzat[oaie]|in appalto)\b",
        r"|\b(?:external|outside|third[- ]party) (?:\p{L}+ )?(?:consultants?|contractors?|accountants?|agency|agencies|firm|company)\b",
        r"|\b(?:consulent[ei]|ditt[ae]|aziend[ae]|agenzi[ae]|fornitor[ei]|impres[ae]|studio|tecnic[oi]) estern[oaie]\b",
        r"|\b(?:a cura|a carico|opera|per mano|di competenza|compito)(?: \p{L}+)? (?:di|del|dello|della|dei|degli|delle)\b",
        r"|\b(?:a cura|a carico|opera|di competenza|compito)(?: \p{L}+)? dell['’]",
        r"|\bbefore (?:i (?:joined|arrived|started|came|got)|my (?:time|arrival))\b",
        r"|\bprima (?:del mio (?:arrivo|ingresso)|della mia (?:assunzione|entrata)|che (?:io )?(?:arrivassi|entrassi|iniziassi|cominciassi|fossi))\b",
    ))
});
/// The commonest denials of five more languages. A document in one of them is asked about as a whole, see
/// `Lang::foreign`; these are for a line of it in an English or Italian document. SEM, SANS and Source Sans are
/// names.
static ABROAD: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(?:nunca|jam[aá]s|jamais|ningun[ao]?|ningún|(?-i:[Ss]in|sans|[Ss]em)|keine?|nicht|ohne|niemals|geen|nooit|suspend(?:id|u)[oa]|rechazad[oa]|recusad[oa]|refusée?|abandonnée?|abandonad[oa]|abgelehnt|abgebrochen|afgewezen)\b",
    )
});

fn word(text: &str) -> &str {
    let end = text.find(|c: char| !(c.is_alphanumeric() || matches!(c, '-'))).unwrap_or(text.len());
    &text[..end]
}

fn verbal(word: &str) -> bool {
    const TOLD: &str = " left saw sat heard fell lost stood went came let got had has have was were is are felt thought \
        knew found quit read hoped would could should might may will can must did does seemed became ho hanno ha \
        aveva avevano era erano è sono va andò fu stava restava stavo andavo partiva sentiva vestiva drew spoke ";
    let low = word.to_lowercase();
    // "Preventiva", "operativo", "a 28-bed unit".
    const QUALITY: &str = " speed need seed limited detailed related based advanced dedicated mixed united integrated \
        combined unlimited sponsored included assorted ";
    if QUALITY.contains(&format!(" {low} ")) || low.contains(|c: char| c.is_ascii_digit()) {
        return false;
    }
    if ["tivo", "tiva", "sivo", "siva"].iter().any(|e| low.ends_with(e))
        && !TOLD.contains(&format!(" {low} "))
    {
        return false;
    }
    TOLD.contains(&format!(" {low} "))
        || low.len() > 4 && low.ends_with("ed")
        || low.len() > 5
            && [
                "avo", "evo", "ivo", "ava", "eva", "iva", "avamo", "evamo", "ivamo", "avano", "evano",
                "ivano",
            ]
            .iter()
            .any(|e| low.ends_with(e))
}

/// Whether a word tells of something done. "Line-managed" does, "mis-managed" does not.
fn does(word: &str) -> bool {
    const COINED: [&str; 6] = ["ised", "ized", "ified", "ising", "izing", "ifying"];
    const NOT: &str = " promised surprised realised realized advertised apologised apologized criticised criticized \
        promising surprising realising realizing disguised compromised ";
    let known = |w: &str| {
        KNOWN.verbs.contains(w)
            || w.len() > 7 && COINED.iter().any(|e| w.ends_with(e)) && !NOT.contains(&format!(" {w} "))
    };
    match word.rsplit_once('-') {
        Some((before, last)) => {
            known(word)
                || known(last) && !["mis", "non", "un", "half", "semi", "near", "ex"].contains(&before)
        }
        None => known(word),
    }
}

/// What follows a verb and does not follow a name: "controllo le merci".
static OBJECT: LazyLock<Regex> =
    LazyLock::new(|| rx(r"^(?:il|lo|la|i|gli|le|un|uno|una|circa|tutt[ioae]|ogni|anche|\d+)\b|^l['’]"));

/// Whether an Italian word is the name of a task: "potatura", "inserimento", "protocollazione".
fn task(word: &str) -> bool {
    word.len() > 6
        && ["zione", "zioni", "sione", "mento", "tura", "sura", "aggio", "grafia"]
            .iter()
            .any(|e| word.ends_with(e))
        && !KNOWN.never.contains(word)
}

/// A verb with somebody or something else for its subject.
fn finite(word: &str) -> bool {
    let low = word.to_lowercase();
    !(low.ends_with("ed") || low.ends_with("vo")) && verbal(&low)
}

/// "Head office introduced", "Support team resolved": a noun that opens a task is also the first word of somebody
/// else's name. Nothing but nouns stands between the two.
fn led_by_a_noun(rest: &str) -> bool {
    const BETWEEN: &str = " of for and or the a an with in on to from by at using via as per into all their our my its \
        his her any new daily ";
    let words: Vec<String> = rest.split_whitespace().map(|w| word(w).to_lowercase()).collect();
    let end =
        words.iter().position(|w| w.is_empty() || BETWEEN.contains(&format!(" {w} "))).unwrap_or(words.len());
    (2..end.min(5)).any(|i| KNOWN.past.contains(&words[i]))
}

/// "Revisione annuale svolta", "disegni forniti": an Italian line that opens with a thing and says that it was
/// done keeps silent about who did it. The participle agrees with the first noun, so "registrazione degli ordini
/// ricevuti" is not one of these.
fn done_by_nobody(clause: &str) -> bool {
    let words = clause
        .split_whitespace()
        .map(|w| word(w).to_lowercase())
        .filter(|w| w.chars().any(char::is_alphabetic));
    let words: Vec<String> = words.collect();
    let Some(head) = words.first() else { return false };
    let ends = |all: &[&str]| all.iter().any(|e| head.ends_with(e));
    let agrees = match head.chars().next_back() {
        Some('e') if ends(&["ione", "ice", "udine"]) => "a",
        Some('e') if ends(&["ore", "ale"]) => "o",
        Some('i') if ends(&["ioni"]) => "e",
        Some('à') => "a",
        Some(c @ ('a' | 'e' | 'i' | 'o')) => &c.to_string(),
        _ => return false,
    };
    // "Foto prodotto", "presa diretta", "vendita assistita": no participle, or one that says how.
    const NAMES: [&str; 4] = ["prodotto", "prodotti", "diretta", "assistita"];
    words.iter().skip(1).filter(|w| !NAMES.contains(&w.as_str())).any(|w| {
        let Some(stem) = w.strip_suffix(agrees) else { return false };
        let shape = ["at", "it", "ut", "tt", "st", "rs", "rt", "lt", "nt", "us", "is", "os"]
            .iter()
            .any(|e| stem.ends_with(e));
        shape && w.chars().count() > 5 && does(w) && !KNOWN.nouns.contains(w) && !KNOWN.now.contains(w)
    })
}

/// "Diretto il cantiere di via Roma l'architetto Sala": Italian can put the subject last. After a participle and
/// its object, an article with nothing before it that asks for one opens a second name, and that is who did it.
fn subject_last(rest: &str) -> bool {
    const ARTICLES: &str = " il lo la i gli le l un uno una ";
    const TIMES: &str = " mattina mattino pomeriggio sera notte giorno giorni settimana settimane mese mesi anno anni \
        volta volte estate inverno lunedì martedì mercoledì giovedì venerdì sabato domenica weekend fine prima primo \
        stesso stessa ";
    // "Seguendo le", "per il", "tutti i", "sia il": these go on with the same thing.
    const LINKS: &str = " di a da in con su per tra fra verso secondo durante entro tramite mediante lungo sotto sopra \
        senza dopo oltre presso contro dentro fuori tranne eccetto salvo tutto tutta tutti tutte entrambi entrambe \
        anche sia né più meno non compreso compresa compresi comprese incluso inclusa \
        inclusi incluse ogni poi circa quasi solo è era sono erano ";
    let spaced = rest.to_lowercase().replace(['\'', '’'], " ");
    let words: Vec<&str> = spaced.split_whitespace().map(word).collect();
    // What follows "che" has a subject of its own.
    const CLAUSES: [&str; 8] = ["che", "cui", "dove", "quando", "mentre", "se", "perché", "come"];
    let words = &words[..words.iter().position(|w| CLAUSES.contains(w)).unwrap_or(words.len())];
    let is = |list: &str, w: &str| list.contains(&format!(" {w} "));
    let open = words.iter().skip(1).position(|w| !is(" anche tutto tutta tutti tutte ", w));
    let Some(object) = open.map(|i| i + 1).filter(|i| is(ARTICLES, words[*i])) else { return false };
    (object + 2..words.len().saturating_sub(1)).any(|i| {
        let (before, name) = (words[i - 1], words[i + 1]);
        let verb = ["are", "ere", "ire", "rre", "ndo", "rlo", "rla", "rli", "rle"]
            .iter()
            .any(|e| before.ends_with(e));
        // "Pulito le strade" goes on with a verb, "di restauro la soprintendenza" does not.
        let verb = verb || does(before) && !is(" di a da in con su per ", words[i - 2]);
        is(ARTICLES, words[i]) && !is(LINKS, before) && !verb && !is(TIMES, name)
    })
}

/// "Coordinato i volontari era compito di Franca".
static WAS: LazyLock<Regex> = LazyLock::new(|| {
    rx(r"(?:^|\s)(?P<before>\p{L}+) (?:era|erano|è|sono|spettava|toccava|spettano|spetta)\b")
});

/// How a clause begins, once dates, adverbs and "I" are set aside.
fn start(clause: &str) -> Start {
    // No clause of a resume is this long, and what cannot be read is not plain.
    if clause.len() > 1000 {
        return Start::Odd;
    }
    let mut rest = FILLER.replace(MARK.replace(clause, "").trim(), "").into_owned();
    let mut own = false;
    let mut mine = false;
    let mut spoken = false;
    // "L'impianto era programmato": after an article stands a thing, after "lo" and "la" also what one did.
    let mut lent = String::new();
    loop {
        if rest.is_empty() {
            return Start::Open;
        }
        if WEAK.is_match(&rest) {
            return Start::Odd;
        }
        if let Some(found) = AM.captures(&rest) {
            let role = found.get(1).map_or("", |m| m.as_str()).to_lowercase();
            let doing = role.ends_with("ing");
            return if !doing || KNOWN.verbs.contains(&role) { Start::Own } else { Start::Odd };
        }
        let first = word(&rest).to_lowercase();
        let known = does(&first) || KNOWN.nouns.contains(&first);
        let Some(found) = BEFORE.find(&rest).filter(|m| !known && !m.as_str().is_empty()) else { break };
        let often = ["daily", "weekly", "monthly", "yearly"].contains(&first.as_str());
        own |= !first.is_empty() && !often && first.chars().all(char::is_alphabetic);
        mine |= ["i", "we", "io", "noi", "ho", "abbiamo"].contains(&first.as_str());
        spoken |= first == "io" || first == "mi" || first == "ne";
        lent = if ["la", "lo", "li", "le", "l"].contains(&first.as_str()) { first } else { String::new() };
        rest = rest[found.end()..].trim_start().to_string();
    }
    // The lower case of a letter can be longer than the letter.
    let length = word(&rest).len();
    let first = rest[..length].to_lowercase();
    let object = OBJECT.is_match(rest[length..].trim_start());
    let thing = KNOWN.both.contains(&first) && lent.is_empty() && !spoken && !object;
    if KNOWN.unless.is_match(&rest) {
        return Start::Odd;
    }
    let after = rest[length..].trim_start().to_lowercase();
    // "Proposta di aver diretto": a claim, not the thing.
    if after.starts_with("di aver ") || after.starts_with("di avere ") || after.starts_with("di esser") {
        return Start::Odd;
    }
    // "Asked to", "used to": what follows was not done, or is no longer.
    let tied = [
        "move",
        "respon",
        "contribut",
        "adapt",
        "add",
        "work",
        "deliver",
        "present",
        "report",
        "adher",
        "listen",
        "tend",
        "teach",
        "taught",
        "speak",
        "spoke",
        "cater",
        "sell",
        "sold",
        "market",
        "promot",
    ];
    if after.starts_with("to ") && !tied.iter().any(|t| first.starts_with(t)) {
        return Start::Odd;
    }
    // "La mantengo", "li seguivo", and not "la stampa", "lo studio", "le fatture".
    let told = first.ends_with("vo")
        || first.ends_with("amo")
        || first.ends_with('o') && lent != "lo" && lent != "l";
    if !lent.is_empty() && !(told && does(&first)) {
        let verb = rest.split_whitespace().skip(1).any(|w| finite(word(w)) || does(&word(w).to_lowercase()));
        return if verb || TURNED.is_match(&after) { Start::Odd } else { Start::Open };
    }
    // "To ensure that it is in order" says why, and nothing of who did it.
    let after = AIM.replace(&after, "");
    let other = || after.split_whitespace().any(|w| finite(word(w)));
    if does(&first) && !thing {
        return match first.ends_with("ing") {
            // "Listing the vans was my brother's department".
            true if IS.is_match(&after) || led_by_a_noun(&rest) => Start::Odd,
            true => Start::Task,
            false if FOR_ME.is_match(&rest) => Start::Odd,
            // "Ho raccolto le firme dai residenti": who says "I" did it.
            false if !mine && BY.is_match(&MUCH.replace_all(&rest, " ")) => Start::Odd,
            false if !mine && subject_last(&rest) => Start::Odd,
            false
                if !mine
                    && WAS.captures(&after).is_some_and(|c| {
                        !["che", "cui", "dove", "quando", "se", "non"]
                            .contains(&c["before"].to_lowercase().as_str())
                    }) =>
            {
                Start::Odd
            }
            false if mine || first.ends_with("vo") || first.ends_with("amo") => Start::Own,
            false => Start::Plain,
        };
    }
    if KNOWN.nouns.contains(&first) || task(&first) {
        return if TURNED.is_match(&after) || other() || led_by_a_noun(&rest) {
            Start::Odd
        } else {
            Start::Task
        };
    }
    // Italian needs no pronoun in the present either: "In cucina preparo i primi".
    if let Some(found) = NOW.captures(&rest).filter(|_| CIRCUMSTANCE.is_match(&rest))
        && let Some(verb) = found.name("verb").or(found.name("short"))
        && KNOWN.now.contains(&verb.as_str().to_lowercase())
        // "Di Photoshop conosco l'icona" is no work.
        && !["conosco", "conosciamo"].contains(&verb.as_str().to_lowercase().as_str())
    {
        let before = &rest[..verb.start()];
        let article = before.split_whitespace().next_back().is_some_and(|w| CIRCUMSTANCE.is_match(w));
        let told = SAID.is_match(before)
            || TURNED.is_match(before)
            || before.split_whitespace().any(|w| verbal(word(w)));
        if !article {
            return if told { Start::Odd } else { Start::Own };
        }
    }
    // Somebody or something else is the subject: "The electrician led the rewiring".
    if DETERMINER.is_match(&rest)
        && rest.split_whitespace().any(|w| finite(word(w)) || does(&word(w).to_lowercase()))
    {
        return Start::Odd;
    }
    // Somebody else, or a verb that is not in the vocabulary.
    if verbal(&first) || own && !CIRCUMSTANCE.is_match(&rest) {
        return Start::Odd;
    }
    // Italian needs no pronoun: "In officina programmavo i percorsi".
    let speaks = |m: &regex::Match<'_>| {
        let word = m.as_str().trim().to_lowercase();
        !(word.ends_with("vo") || word.ends_with("vamo")) || does(&word)
    };
    if let Some(subject) = SUBJECT.find_iter(&rest).find(speaks).filter(|_| CIRCUMSTANCE.is_match(&rest)) {
        let before = &rest[..subject.start()];
        // "They write that I led it".
        let told = SAID.is_match(before) || before.split_whitespace().any(|w| verbal(word(w)));
        return if told { Start::Odd } else { start(&rest[subject.start()..]) };
    }
    let past = |w: &str| verbal(w) || KNOWN.past.contains(&w.to_lowercase());
    if rest.split_whitespace().take(6).any(|w| past(word(w))) {
        return Start::Odd;
    }
    Start::Open
}

/// Whether a sentence says in a plain way that the person did the work, with the names of `needles` in clauses
/// that are plain too: "Built the site in Django and left AutoCAD to Dana" is plain for Django alone.
pub fn work(text: &str, needles: &[&str]) -> bool {
    if ABROAD.is_match(text) || by_another(text) || GIVEN.is_match(text) || ELSEWHERE.is_match(text) {
        return false;
    }
    let mut clauses = Vec::new();
    let mut from = 0;
    // The comma of "1,200" divides nothing.
    let digit = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit());
    let inside = |at: usize| digit(text[..at].chars().next_back()) && digit(text[at + 1..].chars().next());
    for found in CLAUSE.find_iter(text).filter(|m| m.as_str() != "," || !inside(m.start())) {
        clauses.push(from..found.start());
        from = found.end();
    }
    clauses.push(from..text.len());
    let starts: Vec<Start> = clauses.iter().map(|c| start(&text[c.clone()])).collect();
    // A list marker makes an empty clause of its own.
    let head =
        clauses.iter().map(|c| &text[c.clone()]).find(|c| c.chars().any(char::is_alphabetic)).unwrap_or("");
    match starts.iter().find(|s| **s != Start::Open) {
        None | Some(Start::Task) if done_by_nobody(head) => return false,
        None => return list(text, needles) || means(text, needles),
        Some(kind @ (Start::Plain | Start::Task)) if introduced(text, &clauses, &starts, *kind, needles) => {
            return false;
        }
        Some(Start::Odd) => return false,
        Some(Start::Task) if starts.contains(&Start::Odd) => return false,
        // "Modellazione in Revit, mai appresa": nobody is named, and what follows takes it back.
        Some(Start::Task)
            if clauses.iter().any(|c| TAKEN_BACK.is_match(&crate::denial::harmless(&text[c.clone()]))) =>
        {
            return false;
        }
        _ => {}
    }
    let low = text.to_lowercase();
    // "Docker? Never seen it, I repair lifts."
    let first = starts.iter().position(|s| *s != Start::Open).unwrap_or(0);
    let denied = clauses[..first].iter().any(|c| TURNED.is_match(&text[c.clone()]));
    let odd = |at: usize| {
        let i = clauses.iter().position(|c| at < c.end).unwrap_or(clauses.len() - 1);
        let before = &text[clauses[i].start.min(at)..at];
        // "Docker? I repair lifts": what is asked is not answered yet.
        let asked = text[clauses[i].end..].starts_with('?');
        if asked || OF_OTHERS.is_match(before) || EARLIER.is_match(before) {
            return true;
        }
        // A clause with no verb goes on with the one before, or opens the sentence: "In Excel, I built".
        match starts[..=i].iter().rev().find(|s| **s != Start::Open) {
            None => denied || !opening(&text[clauses[i].clone()], needles),
            last => last == Some(&Start::Odd),
        }
    };
    steady(text)
        && !needles.iter().any(|n| {
            // A line that names a tool a hundred times is not plain, and reading it all takes long.
            let places: Vec<usize> =
                low.match_indices(&n.to_lowercase()).map(|(at, _)| at).take(100).collect();
            !places.is_empty() && places.into_iter().all(odd)
        })
}

/// "The head chef, Maria Lopez, created the menu": who is named before a verb without "I" did it. "The same year"
/// and "Demo Bistro:" are no person.
fn introduced(
    text: &str,
    clauses: &[std::ops::Range<usize>],
    starts: &[Start],
    kind: Start,
    needles: &[&str],
) -> bool {
    clauses.iter().zip(starts).take_while(|(_, s)| **s == Start::Open).any(|(range, _)| {
        let clause = MARK.replace(text[range.clone()].trim(), "").into_owned();
        let words: Vec<&str> =
            clause.split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric())).collect();
        let when = words.iter().all(|w| CIRCUMSTANCE.is_match(w) || when(w));
        if when || needles.iter().any(|n| clause.to_lowercase().contains(&n.to_lowercase())) {
            return false;
        }
        let capital = |w: &&&str| w.starts_with(char::is_uppercase) && !CIRCUMSTANCE.is_match(w);
        let named =
            words.iter().take(2).filter(capital).count() == 2 && text[range.end..].starts_with([',', '(']);
        DETERMINER.is_match(&clause) || named && kind == Start::Plain
    })
}

/// Whether a text says that somebody else did the work: "Inventario eseguito da una ditta esterna". What comes
/// from others, "ordini ricevuti dai clienti", and what tells how or how much, "by hand", "da casa", is no such
/// thing.
fn by_another(text: &str) -> bool {
    const FROM_OTHERS: &str = " placed submitted sent requested required provided reported supplied raised used caused \
        affected produced recommended approved prescribed owned attended read visited funded commissioned sponsored \
        awarded recognised recognized certified accredited regulated inspected audited trusted referred generated \
        hosted downloaded viewed ordered set ";
    const FROM_OTHERS_IT: [&str; 39] = [
        "ricevut",
        "inviat",
        "fornit",
        "richiest",
        "prodott",
        "segnalat",
        "propost",
        "indicat",
        "consegnat",
        "previst",
        "stabilit",
        "restituit",
        "acquistat",
        "spedit",
        "trasmess",
        "emess",
        "definit",
        "lasciat",
        "lavorat",
        "rilevat",
        "generat",
        "causat",
        "usat",
        "utilizzat",
        "lett",
        "scaricat",
        "visitat",
        "frequentat",
        "apprezzat",
        "premiat",
        "finanziat",
        "commissionat",
        "approvat",
        "certificat",
        "riconosciut",
        "autorizzat",
        "ospitat",
        "passat",
        "abit",
    ];
    const HOW: &str = " hand phone telephone email mail post road air sea rail train bus car van foot bike appointment law \
        default date type size category priority name number week month day year half third about around over more up \
        nearly almost at roughly one two three four five six seven eight nine ten me myself us weight volume using way \
        the end the hour the day the week the month the deadline the book a third a quarter a half a factor \
        solo sola casa remoto zero inizio inizi sede mattina sera giorno primo prima quando subito capo sottoscritto \
        sottoscritta due tre quattro cinque sei sette otto nove dieci venti trenta cento cuoco autista gennaio febbraio \
        marzo aprile maggio giugno luglio agosto settembre ottobre novembre dicembre lunedì martedì mercoledì giovedì \
        venerdì sabato domenica allora parte sempre ";
    /// One person beside the candidate: whatever was done "by my colleague" was not done by the candidate.
    const SOMEBODY: &str = " collega colleague capo boss responsabile fratello sorella marito moglie figlio figlia \
        padre madre cugino cugina amico amica socio socia brother sister husband wife son daughter father mother \
        cousin friend partner flatmate ";
    /// What follows "da" with no article is mostly a use, "abiti da sposa", or a cause, "lesioni da pressione".
    const FIRMS: &str = " un una uno ditta impresa azienda agenzia società cooperativa personale terze altre mio mia \
        nostro nostra altro altra ";
    let how = |who: &str| HOW.contains(&format!(" {who} "));
    // Every place of "by" is looked at, and the words before one may hold another.
    let mut from = 0;
    while let Some(c) = DONE_BY.captures_at(text, from) {
        let (Some(before), Some(who)) = (c.name("before"), c.name("who")) else { break };
        from = who.start();
        let name = who.as_str().starts_with(char::is_uppercase);
        let who = who.as_str().to_lowercase();
        let first = word(&who);
        if how(first) || how(&who) || first.ends_with("ing") {
            continue;
        }
        let bare = c.name("by").is_some_and(|m| m.as_str().eq_ignore_ascii_case("da"));
        if bare && !name && !first.ends_with('i') && !FIRMS.contains(&format!(" {first} ")) {
            continue;
        }
        let person = who.split_whitespace().any(|w| SOMEBODY.contains(&format!(" {w} ")));
        // The verb nearest to "by" counts: "processed orders placed by customers".
        let mut words: Vec<String> =
            before.as_str().split_whitespace().rev().map(str::to_lowercase).collect();
        words.extend(text[..before.start()].split_whitespace().next_back().map(str::to_lowercase));
        for (i, w) in words.iter().enumerate().take(before.as_str().split_whitespace().count()) {
            let english = w.ends_with("ed") || KNOWN.past.contains(w);
            let italian = w.is_ascii()
                && ["ato", "ata", "ati", "ate", "ito", "ita", "iti", "ite", "uto", "uta", "uti", "ute"]
                    .iter()
                    .any(|e| w.ends_with(e))
                || does(w) && !w.ends_with("ndo") && !KNOWN.now.contains(w);
            if !(english || italian) || KNOWN.nouns.contains(w) {
                continue;
            }
            let before = words.get(i + 1).map_or("", String::as_str);
            // "Ho raccolto le firme dai residenti" is the person's work.
            if ["ho", "abbiamo", "avevo", "avevamo"].contains(&before) {
                break;
            }
            let theirs =
                FROM_OTHERS.contains(&format!(" {w} ")) || FROM_OTHERS_IT.iter().any(|s| w.starts_with(s));
            if person || !theirs {
                return true;
            }
            break;
        }
    }
    false
}

/// Whether the lower case of a text has every letter in the same place.
fn steady(text: &str) -> bool {
    text.chars().all(|c| c.to_lowercase().map(char::len_utf8).sum::<usize>() == c.len_utf8())
}

/// "Cartografia dei boschi in QGIS": no verb, no denial, and each tool stands after the word that says with what.
fn means(text: &str, needles: &[&str]) -> bool {
    let low = text.to_lowercase();
    !needles.is_empty()
        && steady(text)
        && !TURNED.is_match(text)
        && !crate::denial::open_work(text)
        && !crate::denial::by_others(text)
        // Only a thing and what it was made with: whoever is named may be the one who did it.
        && !SOMEBODY.is_match(text)
        && !CIRCUMSTANCE.is_match(MARK.replace(text, "").trim())
        && needles
            .iter()
            .all(|n| low.match_indices(&n.to_lowercase()).any(|(at, _)| at > 0 && WITH.is_match(&low[..at])))
}

/// Whether a text only goes on with what was said, as "CSAT 4.7/5)" does after "avg.": it has no verb and denies
/// nothing.
pub fn rest(text: &str) -> bool {
    !TURNED.is_match(text)
        && CLAUSE.split(text).all(|clause| matches!(start(clause), Start::Open | Start::Task))
}

/// "In Excel", "As team lead", "Excel": what stands before the first verb and says with what, when or as what.
fn opening(clause: &str, needles: &[&str]) -> bool {
    let mut rest = clause.to_lowercase();
    for needle in needles {
        rest = rest.replace(&needle.to_lowercase(), " ");
    }
    !TURNED.is_match(&rest)
        && rest
            .split_whitespace()
            .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
            .all(|w| w.is_empty() || CIRCUMSTANCE.is_match(w) || KNOWN.list.contains(w) || w == "team")
}

/// "Python, SQL, Excel", "English C1": names and words of a list of skills, and nothing else.
fn list(text: &str, needles: &[&str]) -> bool {
    let mut rest = text.to_lowercase();
    for needle in needles {
        rest = rest.replace(&needle.to_lowercase(), " ");
    }
    // Without a denial, a capital letter in the middle of a line is a name.
    if TURNED.is_match(&rest) {
        return false;
    }
    let names: HashSet<String> = text
        .split_whitespace()
        .filter(|w| !verbal(word(w)))
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
        .filter(|w| w.chars().any(|c| c.is_uppercase() || c.is_ascii_digit()))
        .map(str::to_lowercase)
        .collect();
    rest.split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | ':' | '/' | '(' | ')' | '|' | '•'))
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
        .filter(|w| !w.is_empty() && !w.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '%')))
        .all(|w| names.contains(w) || KNOWN.list.contains(w) || KNOWN.nouns.contains(w))
}

/// Months, years and the words between them.
static DATES: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(?:to date|ad oggi|(?:(?:since|from|to|until|till|dal|dall|al|all|da|a|fino a|fino al|di|del|of|in|nel)['’ ]\s*)?(?:(?:jan(?:uary)?|feb(?:ruary|braio|br)?|mar(?:ch|zo)?|apr(?:il|ile)?|may|june?|july?|aug(?:ust)?|sept?(?:ember)?|oct(?:ober)?|nov(?:ember|embre)?|dec(?:ember)?|gen(?:naio)?|mag(?:gio)?|giu(?:gno)?|lug(?:lio)?|ago(?:sto)?|sett?(?:embre)?|ott(?:obre)?|dic(?:embre)?)\b\.?|present|now|today|current|ongoing|oggi|presente|attuale|in corso|\d[\d/.,%-]*(?:st|nd|rd|th)?))(?:\b|\s|$)",
    )
});
/// What may follow a title of a job at once: a stop, a place, an employer, a date.
static JOB_AFTER: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"^\s*(?:(?:stagionale|a chiamata|part-time|full-time|freelance|volontari[oa]|supplente|temporary|seasonal|casual|interim|contract)\b\s*)?(?:$|[,;:|/()·•@→–—\n-]|\.\s+(?-i:\p{Lu}\p{Ll}+ \p{Lu})|\d|(?:at|for|with|in|from|since|until|and|on|of|to|presso|c/o|per|in|da|con|a|e|di|(?:n|d|a|su|da)?(?:el|l|ll|llo|lla|i|gli|lle)|del\w*|nei|negli)\b|['’])",
    )
});
/// A relative clause tells something more: "for which I never sat the exam".
static SAID_OF: LazyLock<Regex> =
    LazyLock::new(|| rx(r"\b(?:which|that|who|when|cui|che|quale|quando|se)\b"));
static COURSE: LazyLock<Regex> = LazyLock::new(|| {
    rx(r"^(?:\w+ )?(?:course|training|workshop|seminar|bootcamp|corso|seminario|formazione)\b")
});
static FOLLOWED: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"(?:^|\s)(?:(?:i |i['’]ve |i have )?(?:attended|took|taken|did|done|followed)|(?:ho )?(?:seguito|frequentato|fatto))(?: an?| the| un| il| una| la| lo)?$",
    )
});
static MORE: LazyLock<Regex> = LazyLock::new(|| rx(r"(?s)\b(?:and|e|ed) ((?:i|we|ho|abbiamo) .*)$"));
/// What a thesis or a course is about.
static ABOUT: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(?:(?:thesis|dissertation|tesi)(?: di laurea)? (?:on|about|in|su\w*|di|titled|dal titolo|intitolata)\b[^.;\n]*|(?:courses?|training|corso|formazione|abilitazione) (?:on|in|of|di|del\w*|all?\w*)\b[^.,:;()\n]*)",
    )
});
/// What an award was given for.
static REASON: LazyLock<Regex> = LazyLock::new(|| rx(r"\b(?:for|per|indirizzo) (?:[^.;,()\n]|[.,]\d)*"));
/// A certificate that does not expire, a check that found nothing.
static LIMIT: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(?:valid|expires?|scade|scadenza|valid[oa])\b[^.;,\n]*|\b(?:no|without|senza|nessuna) (?:expiry|expiration|restrictions?|scadenza|limitazion[ei]|restrizion[ei])\b|\bmai (?:sospes|revocat|scadut)\w\b|\bnever (?:suspended|revoked|lapsed)\b",
    )
});
static MISSED: LazyLock<Regex> =
    LazyLock::new(|| rx(r"\b(?:mancat\w|persa|perso|missed)\b|\S\s+(?:.*\s)?(?:no|not|non|never|mai)\b"));
/// A part of the way: "two of three years", "first year".
static PARTIAL: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(?:\w+ (?:out )?(?:of|su) (?:\d+|two|three|four|five|six|seven|eight|nine|ten|due|tre|quattro|cinque|sei|sette|otto|nove|dieci)\b|(?:year|anno) \d|(?:first|second|third|final|primo|secondo|terzo|ultimo|\d+(?:st|nd|rd|th|°|º)) (?:year|anno))",
    )
});
/// A place where people study, so that its name is no surprise.
static SCHOOL: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(?:university|college|school|institute|academy|polytechnic|universit[àa]|ateneo|istituto|scuola|liceo|accademia|politecnico|its)\b",
    )
});
/// A study that goes on, in an entry that says so itself.
static GOING: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(?:in corso|in progress|expected|ongoing|current(?:ly)?|studying|enrolled|attending|student|part-time|previst[oa]|iscritt[oa]|frequentante|studente|studentessa|laureand[oa]|year|anno|discussione|mi mancano|esami|ancora)\b",
    )
});

static ENROLLED: LazyLock<Regex> = LazyLock::new(|| {
    rx(r"\b(?:studying|enrolled|taking|working towards?|frequent\w+|segu(?:o|endo)|iscritt[oa])\b")
});

/// What an entry is, as far as its line is concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Job,
    /// Set when the entry itself says that the study goes on.
    Study {
        ongoing: bool,
    },
    Award,
}

/// Whether a line says in a plain way that the person had what the title names. `known` holds the other fields
/// of the entry.
pub fn entry(text: &str, title: &str, known: &[&str], kind: Kind) -> bool {
    let low = text.to_lowercase();
    let title = title.trim().to_lowercase();
    if !steady(text) || title.is_empty() || ABROAD.is_match(text) || text.contains('?') {
        return false;
    }
    let names: Vec<Regex> = known
        .iter()
        .filter(|n| !n.trim().is_empty())
        .filter_map(|n| Regex::new(&format!("(?iu){}", regex::escape(n.trim()))).ok())
        .collect();
    // A passage names the title once or twice. A longer one is not plain, and reading it all takes long.
    low.match_indices(&title).take(20).any(|(at, _)| {
        let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
        edge(low[..at].chars().next_back())
            && edge(low[at + title.len()..].chars().next())
            && around(&text[..at], &text[at + title.len()..], &names, kind, COURSE.is_match(&title))
    })
}

fn around(before: &str, after: &str, names: &[Regex], kind: Kind, course: bool) -> bool {
    let strip = |text: &str| {
        names.iter().fold(text.to_string(), |out, name| name.replace_all(&out, " ").into_owned())
    };
    let line = MARK.replace(before.rsplit('\n').next().unwrap_or(""), "");
    let line = FILLER.replace(&line, "");
    let named = strip(&line);
    let cleaned = DATES.replace_all(&named, " ").into_owned();
    let bare = cleaned.trim_matches(|c: char| !c.is_alphanumeric()).trim();
    // Names of places or employers that the entry does not hold, set apart: "Ward 4 | Demo Hospital | Nurse".
    let apart = line.trim_end().ends_with([',', '|', '–', '—', '·', '-'])
        && bare.split_whitespace().all(|w| !w.starts_with(char::is_lowercase))
        // "Every year since 2015: Cook", and not "Goal: Cook".
        || line.trim_end().ends_with(':') && bare.split_whitespace().all(|w| when(w.trim_matches(',')))
        || CONTRACT.is_match(bare);
    let spoken = if kind == Kind::Job { &KNOWN.job } else { &KNOWN.study };
    let spaced = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let spaced = spaced.trim_end_matches([' ', '"', '“', '«', '\'']);
    // Who followed a course had the course, and who followed a degree did not have the degree.
    let followed = (course && kind != Kind::Job).then(|| FOLLOWED.find(spaced)).flatten();
    let held = spoken.find(spaced).or(followed).is_some_and(|m| circumstance(&spaced[..m.start()]));
    // Who is enrolled has no degree yet, unless the entry says that it goes on.
    let unfinished =
        kind != (Kind::Study { ongoing: true }) && kind != Kind::Job && ENROLLED.is_match(spaced);
    if unfinished || !(bare.is_empty() || apart || held) {
        return false;
    }
    let rest = strip(after);
    if kind == Kind::Job {
        let told = !rest.trim_matches(|c: char| !c.is_alphanumeric()).is_empty();
        // An employer, a place or a date tells a line of a resume from a remark about a job.
        let placed = DATES.is_match(&rest)
            || rest != after
            || named != line
            || held
            || rest.split([',', '|', '(', '–', '—', '-', '•', '\n']).skip(1).any(|part| {
                let first = part.trim_start_matches([' ', '"', '“']).chars().next();
                first.is_some_and(char::is_uppercase)
            })
            || AT.is_match(&rest);
        return JOB_AFTER.is_match(after) && (!told || placed) && !crate::denial::open_job(&rest);
    }
    let mut rest = LIMIT
        .replace_all(&rest, |c: &regex::Captures<'_>| {
            // "Scadenza 2027" and "no expiry", and not "scadenza mancata" or "scadenza non rinnovata".
            let missed = MISSED.is_match(&c[0]);
            if missed { c[0].to_string() } else { " ".into() }
        })
        .into_owned();
    // "I took an evening course and I rebuilt the site" goes on with something else.
    if let Some(more) = MORE
        .captures(&rest)
        .and_then(|c| c.get(1))
        .filter(|m| matches!(start(m.as_str()), Start::Own | Start::Plain))
    {
        rest.truncate(more.start());
    }
    for rule in [&*ABOUT, &*REASON] {
        // A subject has no verb: "corso di primo soccorso", and not "corso di recupero ancora da fare".
        rest = rule
            .replace_all(&rest, |c: &regex::Captures<'_>| {
                let said = crate::denial::harmless(&c[0]);
                let turned = TURNED.is_match(&said)
                    || SAID_OF.is_match(&said)
                    || said.split_whitespace().any(|w| verbal(word(w)));
                if turned { c[0].to_string() } else { " ".into() }
            })
            .into_owned();
    }
    if kind == (Kind::Study { ongoing: false }) && PARTIAL.is_match(&rest) {
        return false;
    }
    if kind == (Kind::Study { ongoing: true }) {
        rest = GOING.replace_all(&rest, " ").into_owned();
    }
    let rest = DATES.replace_all(&rest, " ").replace(". ", "; ");
    rest.split([',', ';', '|', '(', ')', '\n', ':', '–', '—', '•']).all(|part| {
        let school = SCHOOL.is_match(part);
        let words: Vec<&str> = part
            .split(|c: char| !(c.is_alphanumeric() || c == '-'))
            .filter(|w| w.trim_matches('-').len() > 1)
            .collect();
        let capital = |w: &&str| w.starts_with(|c: char| c.is_uppercase() || c.is_ascii_digit());
        words.iter().enumerate().all(|(i, w)| {
            // A name has a capital letter where no sentence begins, or another one beside it.
            let times = w.strip_prefix(['x', 'X']).is_some_and(|n| n.chars().all(|c| c.is_ascii_digit()));
            let name = capital(w)
                && (school
                    || i > 0
                    || words.get(1).is_some_and(capital)
                    || w.chars().skip(1).any(char::is_uppercase))
                && !verbal(w)
                && !TURNED.is_match(w);
            KNOWN.had.contains(&w.to_lowercase()) || name || times
        })
    })
}

/// "Cook at Demo", "Cuoca presso Mensa Prova".
static CONTRACT: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"^(?:seasonal|temporary|part-time|full-time|freelance|relief|casual|interim|volunteer|self-employed)$",
    )
});
static AT: LazyLock<Regex> = LazyLock::new(|| {
    rx(r"^\s*(?:for|with|per|da|in)\s+(?-i:\p{Lu})|(?:\b(?:at|presso|c/o)|[@•])\s+(?-i:\p{Lu})")
});

/// Words that say when and where.
fn when(word: &str) -> bool {
    const PLAIN: &str = " years months weeks summers winters seasons year month company team shop office kitchen school \
        university same about around over nearly almost one two three four five six seven eight nine ten twelve \
        twenty anni mesi settimane estati inverni stagioni anno mese estate inverno stagione azienda ditta scuola \
        università stessa stesso circa quasi oltre ogni due tre quattro cinque sei sette otto nove dieci undici \
        dodici quindici venti ";
    let word = word.to_lowercase();
    PLAIN.contains(&format!(" {word} ")) || word.chars().all(|c| !c.is_alphabetic())
}

/// Nothing, or a time and a place: "In 2021", "Nel 2021 presso Demo". Any other word says something: "in search of
/// work" as a cook is no work as a cook.
fn circumstance(text: &str) -> bool {
    // The first word of a sentence has a capital letter anyway.
    let first = text.split_whitespace().next();
    first.is_none_or(|w| CIRCUMSTANCE.is_match(w))
        && text.split_whitespace().all(|word| {
            let word = word.trim_matches(|c: char| !c.is_alphanumeric());
            let own = word == "I" || word.starts_with("I'") || word.starts_with("I\u{2019}");
            !own && (word.is_empty()
                || word.starts_with(char::is_uppercase)
                || CIRCUMSTANCE.is_match(word)
                || when(word))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_person_did_is_plain_in_the_forms_of_a_resume() {
        for (text, needles) in [
            ("Built the site in Django", &["Django"][..]),
            ("In 2021 I moved the archive to SharePoint", &["SharePoint"]),
            ("Gestione degli ordini con Excel", &["Excel"]),
            ("Chiusura cassa e quadratura in Zucchetti", &["Zucchetti"]),
            ("In officina programmavo i percorsi con MasterCAM", &["MasterCAM"]),
            ("La mantengo da sola e la usano due comuni", &[]),
            ("Python, SQL, Excel", &["Python", "Excel"]),
            ("As team lead, I ran the standups", &["lead"]),
            ("Nel mio reparto seguo 12 pazienti per turno", &[]),
            ("In magazzino uso il carrello elevatore", &[]),
            ("In cucina preparo i primi piatti", &[]),
            ("A scuola coordino il laboratorio di teatro", &[]),
            ("Controllo le merci in arrivo con SAP", &["SAP"]),
            ("Gestisco ordini e resi con SAP", &["SAP"]),
            ("The same year, moved the archive to SharePoint", &["SharePoint"]),
            ("Demo Bistro, Leeds: created the seasonal menu", &[]),
            ("Reduced waste by 20%, packed by hand", &[]),
            ("Registrazione degli ordini ricevuti dai clienti in Excel", &["Excel"]),
            ("Catalogued 1,200+ donated items in Koha", &["Koha"]),
            ("Analysed vibration data in MATLAB", &["MATLAB"]),
            ("Preparazione dei piatti ordinati al banco", &[]),
            ("Preparazione quotidiana di pasta fresca, sughi e fondi", &[]),
            ("Ritocco in Photoshop delle foto prodotto per il catalogo", &["Photoshop"]),
            ("Catalogazione di un fondo archivistico, inventario pubblicato nel 2022", &[]),
            ("Kept Salesforce records up to date after every visit", &["Salesforce"]),
            ("Restauro di intonaci a calce, anche in prossimità di linee elettriche", &[]),
            ("Ritiro e stiratura di capi delicati; abiti da sposa compresi", &[]),
            ("Maintained equipment to ensure that it is in working order", &[]),
            ("Designed allergen posters and weekly boards in Canva", &["Canva"]),
            ("Gestione del magazzino senza errori", &[]),
            ("Inglese B2, francese A2", &["Inglese", "francese"]),
            ("Ho ridotto le lesioni da pressione del 20% in un anno", &[]),
            ("Stirati abiti da sposa e tovaglie", &[]),
            ("Ho raccolto le ordinazioni dai clienti con SAP", &["SAP"]),
            ("Reduced errors by automating invoices in SAP", &["SAP"]),
            ("Reduced waste by a third", &[]),
            ("Gestito da unità mobile il magazzino con SAP", &["SAP"]),
            ("Inserimento dati a sistema con SAP", &["SAP"]),
            ("Confirmed each delivery date a week ahead in SAP", &["SAP"]),
            ("Preparo la sala prima che arrivino i clienti", &[]),
            ("Ran SEM campaigns in Google Ads", &["Google Ads"]),
            ("Set the headings in Source Sans with InDesign", &["InDesign"]),
            ("Processed orders placed by customers in SAP", &["SAP"]),
            ("La sede di Modena, in centro: gestivo la sala", &[]),
            ("Io negozio contratti con i fornitori, Marco li firma", &[]),
            ("Controllo le merci con SAP, il capo firmava i resi", &["SAP"]),
            ("Gestito il magazzino e consegnato i pasti agli anziani il martedì", &[]),
            ("Aiutato i bambini a fare i compiti", &[]),
            ("Aiutato la squadra a tenere pulito il campo", &[]),
            ("Gestito il bar la sera", &[]),
            ("Sviluppato un gestionale in Python per il magazzino", &["Python"]),
            ("Ho fatto crescere le vendite dal 10% al 20%", &[]),
            ("Preparato la sala prima che arrivassero i clienti", &[]),
            ("Curato i giardini e pulito le strade la domenica", &[]),
            ("Montato i mobili seguendo le istruzioni del cliente", &[]),
            ("Curato tutti i turni e tutte le ferie", &[]),
            ("Riordinato il magazzino che era in disordine", &[]),
            ("Servito ai tavoli i piatti del giorno", &[]),
        ] {
            assert!(work(text, needles), "{text}");
        }
    }

    #[test]
    fn who_took_care_of_something_says_it_plainly() {
        assert!(work("Mi sono occupata degli ordini ai fornitori", &[]));
        assert!(work("Ci siamo occupati della contabilità", &[]));
        assert!(!work("Mi sono occupata poco degli ordini", &[]));
        assert!(!work("Si è occupato degli ordini un collega", &[]));
    }

    #[test]
    fn a_form_that_nobody_foresaw_is_not_plain() {
        for (text, needle) in [
            ("Kubernetes is Greek to me", "Kubernetes"),
            ("L'impianto era programmato in GrandMA, io reggevo i cavi", "GrandMA"),
            ("The designer drew in Vectorworks, I built the flats", "Vectorworks"),
            ("Listing the vans on AutoTrader was my brother's department", "AutoTrader"),
            ("I paid a student to crunch the survey in SPSS", "SPSS"),
            ("Niente Mosaico per le prenotazioni: usavo il registro", "Mosaico"),
            ("Più che guidare il comitato, portavo le sedie", "guidare"),
            ("Built the site in Django and AutoCAD went to Dana", "AutoCAD"),
            ("Sul gruppo scrivono che ho guidato lo sciopero", "guidato"),
            ("The head chef, Maria Lopez, created the seasonal menu", "created"),
            ("Sam Lee, our DevOps engineer, set up the Terraform modules", "Terraform"),
            ("La coordinatrice, Anna Russo, organizzava i turni", "turni"),
            ("Il responsabile, Luca Neri, ha ridotto gli errori", "errori"),
            ("Head office introduced self-checkouts", "self-checkouts"),
            ("Support team resolved the outage", "outage"),
            ("Marketing agency launched the online shop", "shop"),
            ("I proofread the magazine, which our neighbour lays out in InDesign", "InDesign"),
            ("I joined the back of the walk that the vicar led", "led"),
            ("I trained before Cerner arrived", "Cerner"),
            ("Potatura del frutteto commissionata ogni inverno a una cooperativa", "Potatura"),
            ("Migrazione del server di posta completata dal tecnico del fornitore", "server"),
            ("Inventario annuale di magazzino eseguito interamente da una ditta esterna", "Inventario"),
            ("Sanificazione delle sale operatorie curata dall'impresa di pulizie", "sale"),
            ("Payroll on Sage - handled by external accountant", "Sage"),
            ("Migration of the mail server completed by the vendor", "server"),
            ("Cruscotto vendite realizzato da un consulente in Power BI", "Power BI"),
            ("Ritocco delle immagini in Photoshop delegato alla grafica", "Photoshop"),
            ("Modellazione in Revit, mai appresa", "Revit"),
            ("Revisione annuale svolta in autunno", "Revisione"),
            ("Disegni in AutoCAD forniti in formato digitale", "AutoCAD"),
            ("- Disegni in AutoCAD forniti dall'architetto", "AutoCAD"),
            ("Buste paga: esternalizzate", "Buste"),
            ("Payroll: outsourced", "Payroll"),
            ("Layout in Figma rifatto dallo studio", "Figma"),
            ("Budget commissionato a uno studio", "Budget"),
            ("Excel? I kept the books on paper", "Excel"),
            ("Avvio di SAP (consulenti esterni)", "SAP"),
            ("Pulizia dei forni a carico della ditta", "forni"),
            ("Migrazione a Jira prima del mio ingresso", "Jira"),
            ("Proposta di aver diretto il cantiere respinta", "diretto"),
            ("Marco built the shop in Django", "Django"),
            ("Guido ha gestito il magazzino con SAP", "SAP"),
            ("Negozio su Shopify, opera di mio fratello", "Shopify"),
            ("Uno sviluppatore esterno ha fatto il sito in Django", "Django"),
            ("Medico di turno al computer con SAP, io alla barella", "SAP"),
            ("Usa SAP ogni giorno il mio collega", "SAP"),
            ("I built the site, Marco did the PostgreSQL part", "PostgreSQL"),
            ("Ho costruito il sito, Marco ha fatto la parte in PostgreSQL", "PostgreSQL"),
            ("Built the site with Marco, who took care of PostgreSQL", "PostgreSQL"),
            ("Ho costruito il sito con un amico, il quale curava la parte in PostgreSQL", "PostgreSQL"),
            ("Mentored by Marco Rossi on the migration", "migration"),
            ("Da domani seguo il magazzino", "magazzino"),
            ("SAP: Nunca", "SAP"),
            ("Uso dell'ecografo, 2024, frequentato dalla collega Ilenia Prova", "ecografo"),
            ("Orders placed by my colleague in SAP", "SAP"),
            ("Site in Django built and approved by the vendor", "Django"),
            ("Sito in Django costruito e approvato dal fornitore", "Django"),
            ("Ho fatto fare il sito in Django da un amico", "Django"),
            ("Ho fatto montare i mobili della sala dal falegname", "mobili"),
            ("Mappe dei boschi in QGIS da colleghi", "QGIS"),
            ("Ristrutturazione data a una ditta", "Ristrutturazione"),
            ("Con un controllo ogni ora", "controllo"),
            ("Impianto montato da ditta di zona", "Impianto"),
            ("Migrazione a Jira prima che arrivassi", "Jira"),
            ("Magazzino con SAP, sem uso", "SAP"),
            ("Diretto il cantiere di via Prova l'architetto Demo", "Diretto"),
            ("Diretto i lavori di restauro la soprintendenza", "Diretto"),
            ("Organizzato e guidato lo sciopero il delegato sindacale, io ho solo aderito", "guidato"),
            ("Coordinato i volontari era compito di Franca, io distribuivo i pasti", "Coordinato"),
            ("Guidato la migrazione è una frase che non posso scrivere", "Guidato"),
            ("Contabilità su TeamSystem di competenza esclusiva della collega", "TeamSystem"),
        ] {
            assert!(!work(text, &[needle]), "{text}");
        }
    }

    #[test]
    fn letters_that_change_length_and_endless_clauses_stop_nothing() {
        for text in ["Built the archive, İstanbul", "ẞ test", "GROẞ—Cook İ"] {
            work(text, &["test"]);
            entry(text, "Cook", &[], Kind::Job);
        }
        assert!(!work(&"in a i ".repeat(20_000), &[]));
        let began = std::time::Instant::now();
        work(&("Built it, ".to_string() + &"Excel ".repeat(200_000)), &["Excel"]);
        entry(&"Cook ".repeat(30_000), "Cook", &[], Kind::Job);
        assert!(began.elapsed().as_secs() < 5, "{:?}", began.elapsed());
    }

    #[test]
    fn a_line_of_a_resume_says_plainly_what_was_had() {
        const STUDY: Kind = Kind::Study { ongoing: false };
        for (text, title, known, kind) in [
            ("Cook, Demo Bistro, Leeds, 2019 – 2021", "Cook", &["Demo Bistro"][..], Kind::Job),
            ("Ho fatto il barista per quasi due anni", "barista", &[], Kind::Job),
            ("Site Foreman @ Harrow Demo, 2014 - 2020", "Site Foreman", &[], Kind::Job),
            ("BA History, University of Example, 2012", "BA History", &["University of Example"], STUDY),
            ("Laurea in Fisica, 110 e lode, tesi sulla neve", "Laurea in Fisica", &[], STUDY),
            ("Nurse of the Year 2022", "Nurse of the Year", &[], Kind::Award),
            ("Promoted to Head Chef, 2019", "Head Chef", &[], Kind::Job),
            ("Promosso a capo cuoco nel 2019", "capo cuoco", &[], Kind::Job),
            ("Cuoco, Mensa Prova, da marzo 2019 a oggi", "Cuoco", &[], Kind::Job),
            ("SEM Specialist, Demo Agency, 2021", "SEM Specialist", &[], Kind::Job),
            ("Patente C, senza scadenza", "Patente C", &[], STUDY),
            ("Forklift licence, valid until 2028", "Forklift licence", &[], STUDY),
        ] {
            assert!(entry(text, title, known, kind), "{text}");
        }
        for (text, title, kind) in [
            ("Cook, a job I dreamed of", "Cook", Kind::Job),
            ("In search of work as a Cook", "Cook", Kind::Job),
            ("BA History, two of three years", "BA History", STUDY),
            ("Enrolled in BA History", "BA History", STUDY),
            ("BA History, only the first lectures", "BA History", STUDY),
            ("Nurse of the Year went to my colleague", "Nurse of the Year", Kind::Award),
            ("Scrum Master, decertified", "Scrum Master", STUDY),
            ("Patente C, decaduta", "Patente C", STUDY),
            ("Patente C, scadenza non rinnovata", "Patente C", STUDY),
            ("Patente C, valid no longer", "Patente C", STUDY),
            ("Declined Head Chef", "Head Chef", Kind::Job),
            ("Gerente, Bar Prueba: solicitud rechazada", "Gerente", Kind::Job),
            (
                "Autista di scuolabus, Comune di Prova? Magari: mi hanno scartato alla visita",
                "Autista di scuolabus",
                Kind::Job,
            ),
            ("Site Foreman (applied, not appointed) - Demo Build", "Site Foreman", Kind::Job),
            ("Site Foreman (applied), Demo Build", "Site Foreman", Kind::Job),
            ("Site Foreman (not appointed), Demo Build", "Site Foreman", Kind::Job),
            ("Sales Manager (post deleted before appointment), Demo", "Sales Manager", Kind::Job),
            ("Premio Tesi, Banca Prova: scadenza mancata", "Premio Tesi", Kind::Award),
            ("Grado en Derecho, Universidad de Ejemplo, Sin Terminar", "Grado en Derecho", STUDY),
        ] {
            assert!(!entry(text, title, &[], kind), "{text}");
        }
        assert!(entry("Enrolled in BA History", "BA History", &[], Kind::Study { ongoing: true }));
    }
}
