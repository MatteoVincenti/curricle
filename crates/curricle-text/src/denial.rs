//! What a sentence denies, wishes or tells of others, so that it proves nothing for the person.
//!
//! Two kinds of rule. The narrow ones take words away or refuse, so they must be sure. The wide one, `open`, only
//! says that a person must look: a sentence that no narrow rule foresees becomes a question and not a mistake.

use std::sync::LazyLock;

use regex::Regex;

use crate::wording::{NEGATION, NEGATION_FALSE, rx};

/// A denial that covers only what follows it: "without Kubernetes".
static LACKING: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(without|no|senza|instead of|rather than|except|apart from|other than|anziché|invece di|al posto di|piuttosto che|tranne|eccetto|salvo|fuorché|a parte|excluding|escluso|esclus[aie]|(?:everything|anything|all|every \w+) but|avoid(?:ed|ing|s)?|unfamiliar with|(?:a )?digiuno di)\b",
    )
});
/// A plan covers what follows it: "I hoped to learn Kubernetes".
static PLANNED: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(would(?: have)?|could have|should(?: have)?|supposed to|meant to|planned to|planning to|hoped to|avrei|avrebbe|avremmo|dovevo|dovevamo|dovrei|potrei|volevo|vorrei|in programma)\b",
    )
});
/// A denial of knowing or having done something. What it denies can stand on either side: "never used
/// Kubernetes", "Kubernetes: never used", "Docker e Kubernetes non li ho mai usati".
static UNTRIED: LazyLock<Regex> = LazyLock::new(|| {
    rx(concat!(
        r"(?:\b(?:never|not|no longer|nor|neither|cannot|hardly|barely)|n['’]t)\s+(?:\w+\s+){0,2}?(?:use|used|using|work(?:ed)? (?:with|on|in|as)|touch(?:ed)?|learn(?:ed|t)?|stud(?:y|ied)|know|known|tr(?:y|ied)|practi[cs]ed?|finish(?:ed)?|complet(?:e|ed)|pass(?:ed)?|obtain(?:ed)?|earn(?:ed)?|w[io]n|familiar|experienced|certified|qualified|mastered|did|done|yet)\b",
        r"|\b(?:no|zero|without|senza|nessun\w*|lack(?:s|ed|ing)?)\s+(?:\w+\s+){0,2}?(?:experience|knowledge|exposure|practice|familiarity|background|training|expertise|skills?|esperienza|conoscenza|pratica|dimestichezza|familiarità|formazione|competenz[ae])\b",
        r"|\b(?:mai|non|né|neanche|nemmeno|neppure)\s+(?:l['’]\s*)?(?:\w+\s+){0,3}?(?:usat\w+|us[oi]|usare|utilizzat\w+|utilizzo|lavorato (?:con|come)|toccat\w+|conosco|conosciut\w+|studiat\w+|imparat\w+|provat\w+|superat\w+|ottenut\w+|conseguit\w+|finit\w+|terminat\w+|completat\w+|conclus\w+|vint[oaie]|so|ancora|praticat\w+|certificat[oaie]|padronegg\w+|fatto|faccio)\b",
        r"|\b(?:usat|vist|toccat|provat|studiat|superat|finit)\w+ mai\b|\bancora no\b|\b(?:not (?:me|us|myself)|non (?:io|noi))\b",
        r"|\bonly (?:ever )?(?:read|heard) (?:about|of)\b|\bsolo (?:sentito parlare|letto) (?:di|del\w*|su\w*)\b|\bmi manca(?:no)?\b|\bfailed (?:the|my|an?)\b",
        r"|\bon my (?:to-?do |wish )?list\b(?: for (?:next|this) \w+)?|\bnella mia lista\b",
    ))
});
/// "Ansible yes, Kubernetes no".
static BARE_NO: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\w[,:]?\s+\(?(no)\s*(?:[,;.)!]|$)|\w:\s*(none|never|nothing|zero|nessun[oa]|nulla|niente|mai)\s*(?:[,;.)!]|$)",
    )
});
/// A wish, an aim or something still to come: "I want to learn Kubernetes", "aimed to grow sales by 40%".
static WISH: LazyLock<Regex> = LazyLock::new(|| {
    rx(concat!(
        r"\b(?:want(?:s|ed|ing)?|wish(?:es|ed)?|hop(?:e|es|ed|ing)|aim(?:s|ed|ing)?|plan(?:s|ned|ning)?|intend(?:s|ed|ing)?|expect(?:s|ed)?|eager|keen|looking|supposed|meant|trying|need|have|has) to (?:learn|try|study|master)\b",
        r"|\b(?:want(?:s|ed|ing)?|wish(?:es|ed)?|hop(?:e|es|ed|ing)|aim(?:s|ed|ing)?|plan(?:s|ned|ning)?|intend(?:s|ed|ing)?|expect(?:s|ed)?|eager|keen|looking|supposed|meant) to\b",
        r"|(?:\b(?:am|is|are|was|were)|['’](?:m|re|s)) (?:going|about) to\b|(?:\bwill|[\'’]ll) (?:be )?learn(?:ing)?\b|\b(?:am|was) new to\b|\byet to \w+\b",
        r"|(?:\bwould|['’]d) (?:love|like)\b|\baim(?:ed|ing) for\b|\bthe (?:goal|aim|target|objective|plan) (?:was|is)\b|\bwith the (?:goal|aim|objective) of\b|\b(?:could|should|would) have\b",
        r"|\b(?:am|currently|still|now|started|been) learning\b|\b(?:preparing|studying) for (?:\w+ ){0,3}(?:exam\w*|test|certificat\w+|the|my|an?|it)\b|\bworking towards?\b|\binterested in\b",
        r"|\b(?:vorre\w+|voglio|vogliamo|mi piacerebbe|(?:mi|ci) sarebbe(?:ro)? piaciut\w+|mi interess\w+|sper(?:o|avo|iamo) di|conto di|intend(?:o|iamo|evo)|punt(?:o|avo|avamo) a|volev(?:o|amo)|avre(?:i|bbe|mmo)|potrei|dovrei|prevedo|desider(?:o|iamo|erei)|dev(?:o|ono) (?:ancora|imparare)|imparer(?:ò|emo)|studier(?:ò|emo)|in programma|sto (?:imparando|studiando|preparando|pianificando)|(?:con )?l['’]obiettivo (?:era|è|di))\b",
    ))
});
/// Words that say where or when, after "never used": what was not used stands before them.
static CIRCUMSTANCE: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"^\s*(?:(?:at|in|on|al|in|sul) (?:work|production|lavoro|produzione|campo)|before|myself|personally|prima|finora|ancora|yet|so far)?\s*$",
    )
});
/// The end of a sentence, or of an item of a list.
static SENTENCE: LazyLock<Regex> = LazyLock::new(|| rx(r"[.!?](?:\s|$)|\n\s*\n|\n\s*(?:[-•*–#]|\d+[.)])\s"));

/// What is said of other people: "colleagues who had never used it", "pazienti che non camminavano".
static OTHERS: LazyLock<Regex> = LazyLock::new(|| {
    rx(concat!(
        r"\b(?:people|persons?|colleagues|students|pupils|customers|clients|guests|users|patients|residents|children|adults|staff|hires|newcomers|trainees|interns|beginners|others|those|teams|members) (?:who|that)\b[^,.;:]*",
        r"|\b(?:persone|collegh[ie]|clienti|pazienti|studenti|alunni|allievi|ragazzi|bambini|anziani|utenti|ospiti|dipendenti|neoassunti|altri) che\b[^,.;:]*|\b(?:a|per|con) chi\b[^,.;:]*",
    ))
});
/// Where the clause about others gives way to what the person did.
static BACK: LazyLock<Regex> = LazyLock::new(|| rx(r"\b(?:and|e|using|with|usando|con|in)\b"));
/// Denials that praise: "never missed a shift", "senza mai fermare il servizio".
static BENIGN: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(?:never|not|without|senza|mai|non)(?: ever| mai| once| una volta| (?:ho|abbiamo) mai)? (?:miss|fail|los|stopp|dropp|interrupt|damag|break|broke|ferm|perd|pers|mancat|sbagli|interromp|salt|sprec|(?:an? |un )?(?:error|mistake|incident))\w*(?: più)?(?: (?:no|nessun\w*|any|a single))?\b|\b(?:no|without|senza|zero)(?: (?:any|a single|recorded|reported|mai|alcun\w*|un[oa]?|sol[oa])){0,2} (?:errors?|mistakes?|incidents?|accidents?|downtime|data loss|loss(?:es)?|findings|discrepanc\w+|complaints?|injur\w+|delays?|interruptions?|defects?|absences|penalt\w+(?: points)?|error[ei]|incident[ei]|infortun\w+|ammanchi|interruzion[ei]|reclami|ritard[oi]|perdite|disservizi|sprechi|difetti|assenze)\b|\b(?:quasi|almost|nearly) (?:\d+|an?|two|three|four|five|six|seven|eight|nine|ten|twenty|un|due|tre|quattro|cinque|sei|sette|otto|nove|dieci|venti) (?:years?|months?|ann[oi]|mes[ei])\b|\bmay,? (?:19|20)\d\d\b",
    )
});

/// Whether a text denies, wishes or only plans something that somebody could take for an experience.
pub fn doubtful(text: &str) -> bool {
    let plain = NEGATION_FALSE.replace_all(text, " ");
    // What others never did or want, "colleagues who had never used it", says nothing about the person.
    let plain = OTHERS.replace_all(&plain, " ");
    [&*UNTRIED, &*BARE_NO, &*WISH].iter().any(|r| r.is_match(&plain))
}

/// Whether a text speaks of a wish, an aim or something still to come.
pub fn wished(text: &str) -> bool {
    WISH.is_match(&NEGATION_FALSE.replace_all(text, " "))
}

/// The text without clauses about other people: "students who had dropped out".
pub fn of_the_person(text: &str) -> String {
    OTHERS.replace_all(text, " ").into_owned()
}

/// Whether a passage about a job, a study or an award leaves open that the person had it. This decides nothing:
/// it sends the passage to the person, so it can be wide.
pub fn open(text: &str) -> bool {
    let plain = NEGATION_FALSE.replace_all(text, " ");
    let plain = BENIGN.replace_all(&plain, " ");
    NEGATION.is_match(&plain) || OPEN.is_match(&plain) || doubtful(text) || crate::wording::hedged(&plain)
}

/// Whether what follows the title of a job leaves open that the person held it. A denial of something else, such
/// as a contract that was not renewed, does not.
pub fn open_job(text: &str) -> bool {
    let plain = harmless(text);
    NOT_HELD.is_match(&plain) || OPEN.is_match(&plain) || doubtful(text) || crate::wording::hedged(&plain)
}

/// The text without denials that take nothing back: "not only", "senza mai un errore".
pub(crate) fn harmless(text: &str) -> String {
    BENIGN.replace_all(&NEGATION_FALSE.replace_all(text, " "), " ").into_owned()
}

/// Whether a passage about some work leaves open that the person did it.
pub fn open_work(text: &str) -> bool {
    OPEN_WORK.is_match(&harmless(&of_the_person(text)))
}

/// Whether a passage tells of work that others did. A letter tells of the person in the same way, so this is a
/// question too.
pub fn by_others(text: &str) -> bool {
    BY_OTHERS.is_match(&harmless(&of_the_person(text)))
}

/// What the passage around a quote may lend to a line. A sentence that denies or wishes something lends
/// nothing: which of its names the denial covers is for a person to say, in the statement of the fact.
pub fn lent(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    let ends = SENTENCE.find_iter(text).map(|m| m.start() + 1).chain([text.len()]);
    for end in ends {
        let Some(sentence) = text.get(from..end) else { continue };
        if !doubtful(sentence) {
            out.push_str(&affirmed(sentence));
        }
        out.push(' ');
        from = end;
    }
    out
}

/// Where a denial stops: the end of the sentence, or a word that turns it round.
static TURN: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"[.!?](?:\s|$)|;|\b(but|though|although|while|whereas|instead|however|yet|meanwhile|in the meantime|ma|però|bensì|mentre|invece|tuttavia|nel frattempo|intanto)\b",
    )
});
/// Where the part of a sentence that a denial covers may begin.
static PART: LazyLock<Regex> =
    LazyLock::new(|| rx(r"[,:()–—]|\b(?:and|or|e|ed|o)\s+(?:not|never|non|no|mai|neither|nor|né)\b"));

/// Where "no", "without" or a wish ends before its sentence does: at the means of what was done ("with no
/// downtime using Ansible") or at what the person then did ("volevo ridurre i tempi e ho introdotto Jenkins").
static MEANS: LazyLock<Regex> = LazyLock::new(|| {
    rx(r"\b(?:using|via|thanks to|by means of|usando|utilizzando|tramite|mediante|grazie a\w*|by)\b")
});
static WITH: LazyLock<Regex> = LazyLock::new(|| rx(r"\b(?:with|con|col)\b"));
static ACT: LazyLock<Regex> = LazyLock::new(|| {
    rx(r"\b(?:and|so|then|e|quindi|così|poi|allora)\s+(?:I|we|ho|abbiamo|l['’](?:ho|abbiamo))\b")
});
/// Where a denial gives way to what the person does instead: "I never deploy by hand, I use Ansible".
static AGAIN: LazyLock<Regex> = LazyLock::new(|| rx(r",\s+(?:I|we|uso|usiamo|utilizzo|ho|abbiamo)\b"));
/// Two denials that praise: "I could not have done it without Ansible", "senza Excel non avrei chiuso".
static TWICE: LazyLock<Regex> = LazyLock::new(|| {
    rx(concat!(
        r"\b(?:(?P<a>could not|could never|couldn['’]t|can not|cannot|can['’]t|would not|wouldn['’]t)(?P<x>(?: \w+){0,6}) (?P<b>without))\b",
        r"|\b(?P<c>senza)(?P<y> [^,.;]{1,40}?) (?P<d>non (?:avrei|avremmo|sarei|saremmo|potrei|si))\b",
    ))
});
/// After these words the reason stands, and what stands before them is no part of the wish.
static CAUSE: LazyLock<Regex> =
    LazyLock::new(|| rx(r"\b(?:because|since|so that|perché|poiché|siccome|affinché)\b"));
/// Words that leave open whether the person did it, had it or finished it.
static OPEN: LazyLock<Regex> = LazyLock::new(|| {
    rx(concat!(
        r"\b(?:will|would|could|should|might|may|almost|nearly|yet|instead|still (?:have|need)|next (?:year|month|week|spring|summer|autumn|winter)|appl(?:y|ied|ying) (?:for|to)|looking for|look for|dream\w*|hop(?:e|es|ed|ing)|wish\w*|want\w*|about to|going to|avoid\w*|refused|rejected|turn(?:ed)? (?:\w+ )?down|everything but|anything but)\b|['’]ll\b",
        r"|\b(?:quasi|cerco|cercavo|cercando|sogn(?:o|avo)|sper(?:o|avo|iamo)|vorre\w+|vol(?:evo|evamo)|vogli\w+|dovr\w+|dovev\w+|far[òo]|inizier[òo]|lavorer[òo]|prossim[oa]|rifiutat\w+|candidat\w+|sostituir\w+)\b",
    ))
});
static NOT_HELD: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(?:never|not|non|mai|no)(?: \w+){0,2} (?:start\w*|hired|took|taken|accept\w*|confirm\w*|beg[au]n|held|inizi\w+|accett\w+|assunt\w+|conferm\w+|pres[oa]|ricopert\w+)\b|\b(?:not|never|non|mai) (?:appointed|selected|chosen|nominat\w|selezionat\w|scelt\w)\b|\bapplied\b\s*(?:[,;.)]|$)|\b(?:post|role|position|posto|ruolo|posizione|assunzione|nomina|contratto|incarico) (?:was |then |later |poi )?(?:deleted|cut|frozen|filled|cancelled|soppress\w|annullat\w|cancellat\w|congelat\w)\b|\b(?:offer(?:ed)?|interview\w*|declined|withdrawn|proposed|promised|vacan\w+|colloquio|propost[oa]|promess[oa]|declinat\w+|ritirat\w+|aspirante|obiettivo|goal)\b",
    )
});
/// The same for what somebody used or did, where words such as "will" and "applied" are ordinary.
static OPEN_WORK: LazyLock<Regex> = LazyLock::new(|| {
    rx(concat!(
        r"\bfail(?:ed|ing)? (?:to|at|the|my|an?)\b|\bflunk\w*|\bhad to learn\b|\bread up\b|\bnew to\b|\b(?:will|['’]ll) (?:be|start|begin|learn|use|work)\b|\beverything but\b|\banything but\b|\bnot really\b|\bdream\w*|\bnext year\b",
        r"|\bfallit[oa]\b|\bquasi\b|\b(?:only|just) by name\b|\bper sentito dire\b|\bby hearsay\b|\bconosco\b.*\b(?:di nome|di fama|di vista)\b",
    ))
});
/// Work that the passage gives to others: "a colleague built it", "he covered the desk".
static BY_OTHERS: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\b(?:by|from) (?:others|another|someone|somebody|a colleague|colleagues|my (?:boss|manager|colleagues?))\b|\bda (?:altri|un altro|un['’]altra|un collega|una collega|colleghi)\b|\b(?:un|una|il mio|la mia) collega\b|\b(?:other people|others|(?:some(?:one|body)|everyone) else|colleagues|they|he|she) (?:had |have |has )?(?:\w{2,}ed|built|made|wrote|ran|led|drew|did|kept|took)\b|\bche (?:altri|un altro|un['’]altra|qualcun altro) (?:ha|hanno|aveva\w*|facev\w+|usav\w+|gestiv\w+)\b",
    )
});
/// After "wanted to", a verb in the past tells what was done: "expected to sell 50 and sold 70".
static DONE: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"\band (?:\w{2,}ed|sold|built|wrote|ran|led|made|won|grew|cut|brought|taught|kept|held|met|took|gave|began|became|got|did|had)\b",
    )
});
static THEN: LazyLock<Regex> = LazyLock::new(|| rx(r"\b(?:I|we|ho|abbiamo)\b"));
/// A clause about something or somebody just named: "tools that never failed", "colleagues who never used it".
static CLAUSE: LazyLock<Regex> = LazyLock::new(|| {
    rx(r"\b(?:that|which|who|whom|whose|because|since|che|perché|poiché|affinché|siccome)\b")
});

/// The text without the parts that deny something or only plan it. A name or a figure that stands only there
/// proves nothing: "I used Ansible, I never touched Kubernetes".
pub fn affirmed(text: &str) -> String {
    without(text, true)
}

/// The text without what was only wished, planned or never done. Other denials stay: a job whose contract
/// "was not renewed" was held.
pub fn undertaken(text: &str) -> String {
    without(text, false)
}

fn without(text: &str, every_denial: bool) -> String {
    let blank = |s: &str| " ".repeat(s.len());
    let plain = NEGATION_FALSE.replace_all(text, |c: &regex::Captures<'_>| blank(&c[0]));
    let plain = BENIGN.replace_all(&plain, |c: &regex::Captures<'_>| blank(&c[0]));
    let plain = TWICE.replace_all(&plain, |c: &regex::Captures<'_>| {
        let group = |name: &str| c.name(name).map_or("", |m| m.as_str());
        let kept = if group("x").is_empty() { group("y") } else { group("x") };
        let before = group("a").len() + group("c").len();
        blank(&c[0][..before]) + kept + &blank(&c[0][before + kept.len()..])
    });
    let others: Vec<regex::Match<'_>> = OTHERS.find_iter(&plain).collect();
    // The end of a denial that speaks of other people.
    let of_others = |at: usize, from: usize| {
        let whole = others.iter().find(|o| o.range().contains(&at))?;
        Some(BACK.find_at(&plain, from).map_or(whole.end(), |m| m.start().min(whole.end())))
    };
    // "Not yet" turns nothing round.
    let turns: Vec<regex::Match<'_>> =
        TURN.find_iter(&plain).filter(|m| !plain[..m.start()].to_lowercase().ends_with("not ")).collect();
    let turn = |from: usize| turns.iter().find(|m| m.start() >= from).map_or(plain.len(), |m| m.start());
    let last_turn = |to: usize| turns.iter().rev().find(|m| m.start() < to).map_or(0, |m| m.start());
    let part = |from: usize| PART.find_at(&plain, from).map_or(plain.len(), |m| m.start());
    let last_part =
        |to: usize| PART.find_iter(&plain).take_while(|m| m.start() < to).last().map_or(0, |m| m.start());
    let mut gone: Vec<std::ops::Range<usize>> = Vec::new();
    let first = |rule: &Regex, from: usize| rule.find_at(&plain, from).map_or(plain.len(), |m| m.start());
    for found in LACKING.find_iter(&plain).filter(|_| every_denial) {
        let from = found.end();
        let mut end = part(from).min(turn(from)).min(first(&MEANS, from)).min(first(&THEN, from));
        // "I had no work with Kubernetes" denies it, "with no downtime with Kubernetes" does not.
        let word = found.as_str().to_lowercase();
        let aside = word != "no" || plain[..found.start()].to_lowercase().ends_with("with ");
        if aside {
            end = end.min(first(&WITH, from));
        }
        gone.push(found.start()..end);
    }
    for found in PLANNED.find_iter(&plain) {
        gone.push(found.start()..part(found.end()).min(turn(found.end())).min(first(&ACT, found.end())));
    }
    let clause =
        |to: usize| CLAUSE.find_iter(&plain).take_while(|m| m.start() < to).last().map_or(0, |m| m.start());
    for found in NEGATION.find_iter(&plain).filter(|m| every_denial && !LACKING.is_match(m.as_str())) {
        let at = found.start();
        if let Some(end) = of_others(at, found.end()) {
            gone.push(at..end);
            continue;
        }
        let end = turn(found.end()).min(first(&AGAIN, found.end())).min(first(&ACT, found.end()));
        gone.push(last_turn(at).max(last_part(at)).max(clause(at))..end);
    }
    for found in UNTRIED.find_iter(&plain).chain(WISH.find_iter(&plain)) {
        if let Some(end) = of_others(found.start(), found.end()) {
            gone.push(found.start()..end);
            continue;
        }
        let word = found.as_str().to_lowercase();
        let mut end = part(found.end()).min(turn(found.end())).min(first(&ACT, found.end()));
        if word.ends_with(" to") || word.starts_with("failed") {
            end = end.min(first(&DONE, found.end()));
        }
        // "Con l'obiettivo di ridurre gli sprechi ho introdotto Excel".
        if word.starts_with("with the") || word.starts_with("con l") {
            end = end.min(first(&THEN, found.end()));
        }
        // "Want to learn: Kubernetes, Terraform".
        let end = if plain[end..].starts_with(':') { turn(end) } else { end };
        // With nothing after it, the denial speaks of what stands before, a whole list of names too.
        let before = CIRCUMSTANCE.is_match(&plain[found.end()..end]);
        let cause = CAUSE.find_iter(&plain).take_while(|m| m.start() < found.start()).last();
        let from = last_turn(found.start()).max(cause.map_or(0, |m| m.start()));
        gone.push(if before { from } else { found.start() }..end);
    }
    for found in BARE_NO.captures_iter(&plain) {
        if let Some(no) = found.get(1) {
            gone.push(last_turn(no.start()).max(last_part(no.start()))..no.end());
        } else if let Some(none) = found.get(2) {
            // "Docker, Terraform: none" can speak of the whole list.
            gone.push(last_turn(none.start())..none.end());
        }
    }
    let mut out = String::with_capacity(text.len());
    for (at, c) in text.char_indices() {
        out.push(if gone.iter().any(|r| r.contains(&at)) { ' ' } else { c });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_of_others_is_no_plan() {
        for text in [
            "He covered the dispatch desk alone",
            "Maintained a tool made by a colleague",
            "Il sito fatto da altri",
        ] {
            assert!(by_others(text) && !open_work(text), "{text}");
        }
        assert!(open_work("Failed to learn Docker") && !by_others("Failed to learn Docker"));
        assert!(
            !by_others("Covered the dispatch desk alone") && !open_work("Covered the dispatch desk alone")
        );
    }

    #[test]
    fn a_denial_or_a_wish_lends_no_name_wherever_the_name_stands() {
        for (text, kept, gone) in [
            ("I automated the servers with Ansible, I never used Terraform", "Ansible", "Terraform"),
            ("I automated the servers with Ansible; Terraform (never used)", "Ansible", "Terraform"),
            ("I automated the deployments with Ansible. Kubernetes: never used", "Ansible", "Kubernetes"),
            ("Configured Ansible, not yet Kubernetes", "Ansible", "Kubernetes"),
            ("Ansible yes, Kubernetes no", "Ansible", "Kubernetes"),
            ("Docker, Terraform: never used; I run Ansible", "Ansible", "Docker"),
            ("I use Ansible and want to learn Kubernetes", "Ansible", "Kubernetes"),
            ("I wrote Ansible scripts and I'd love to learn Terraform", "Ansible", "Terraform"),
            ("Uso Ansible e mi piacerebbe imparare Kubernetes", "Ansible", "Kubernetes"),
            ("Uso Ansible. Docker e Kubernetes non li ho mai usati", "Ansible", "Docker"),
            ("Uso Ansible. Vorrei imparare: Docker, Kubernetes", "Ansible", "Kubernetes"),
            ("Ran the web shop and aimed to grow sales by 40%", "web shop", "40%"),
            ("I know every cloud except Azure", "cloud", "Azure"),
            ("I use Ansible. Terraform: none", "Ansible", "Terraform"),
            ("I use Ansible. Docker, Terraform: none", "Ansible", "Docker"),
            ("I ran Ansible; colleagues used Kubernetes, not me", "Ansible", "Kubernetes"),
            ("Uso Ansible. Mi sarebbe piaciuto usare Rust", "Ansible", "Rust"),
            ("I use Ansible. Rust is on my list for next year", "Ansible", "Rust"),
            ("I use Ansible. I had no work with Kubernetes", "Ansible", "Kubernetes"),
            ("I use Ansible. Without experience with Kubernetes", "Ansible", "Kubernetes"),
            ("Uso Ansible. Kubernetes, che non ho mai usato", "Ansible", "Kubernetes"),
            ("I use Excel. I lack experience with SAP", "Excel", "SAP"),
            ("I use Excel. I am unfamiliar with SAP", "Excel", "SAP"),
            ("I use Excel. I still have to learn AutoCAD", "Excel", "AutoCAD"),
            ("I use Excel. Terraform is something I have yet to try", "Excel", "Terraform"),
            ("I use Excel. I have only read about Kubernetes", "Excel", "Kubernetes"),
            ("Excluding Epic, I used Excel", "Excel", "Epic"),
            ("I used everything but Epic: Excel too", "Excel", "Epic"),
            ("I used Excel and avoided Jenkins", "Excel", "Jenkins"),
            ("I use Excel. I failed the AWS certification exam", "Excel", "AWS"),
            ("I use Excel. I will learn AutoCAD", "Excel", "AutoCAD"),
            ("Uso Excel. Devo ancora imparare AutoCAD", "Excel", "AutoCAD"),
            ("Uso Excel. Desidero imparare AutoCAD", "Excel", "AutoCAD"),
            ("Uso Excel. Terraform mi manca", "Excel", "Terraform"),
            ("Uso Excel. Ho solo sentito parlare di SAP", "Excel", "SAP"),
            ("Uso Excel. Sono a digiuno di SAP", "Excel", "SAP"),
        ] {
            let left = affirmed(text);
            assert!(left.contains(kept) && !left.contains(gone), "{text} -> {left}");
            assert!(!lent(text).contains(gone), "{text}");
        }
        for (text, name) in [
            ("Migrated the servers with no downtime using Ansible", "Ansible"),
            ("Migrated the servers with no downtime with Ansible", "Ansible"),
            ("Ho migrato i server senza interruzioni con Ansible", "Ansible"),
            ("Reduced the no-show rate with Twilio messages", "Twilio"),
            ("Senza un budget ho fatto il sito in WordPress", "WordPress"),
            ("Volevo ridurre i tempi e ho introdotto Jenkins", "Jenkins"),
            ("Taught Excel to colleagues who had never used it", "Excel"),
            ("Wrote Python tools that never failed", "Python"),
            ("I never missed a shift and used Epic for every patient chart", "Epic"),
            ("I looked after patients who could not walk and recorded notes in Epic", "Epic"),
            ("I was expected to sell 50 units a week and sold 70 with Salesforce", "Salesforce"),
            ("Kept the workshop going to schedule with Excel", "Excel"),
            ("Con l'obiettivo di ridurre gli sprechi ho introdotto Excel in cucina", "Excel"),
            ("Ho insegnato Excel a colleghi che non lo avevano mai usato", "Excel"),
            ("Ho introdotto Trello per non perdere più nessun ordine", "Trello"),
            ("Ho creato un gestionale in Python perché non ci fosse più carta", "Python"),
            ("Ho migrato i server con Ansible senza mai fermare il servizio", "Ansible"),
            ("Sto studiando inglese e nel frattempo gestisco la cassa con Square", "Square"),
        ] {
            assert!(affirmed(text).contains(name), "{text} -> {}", affirmed(text));
        }
        // Which names a list denies is not clear: the passage lends none.
        assert_eq!(lent("Terraform, Docker and Kubernetes I never used, only Ansible").trim(), "");
        for honest in [
            "Migrated 40 services to Kubernetes without downtime",
            "Never missed a deadline in 4 years",
            "Built machine learning models with Python for e-learning",
            "Non solo Python: ho scritto servizi in Go",
            "Exceeded the sales target of 40%",
        ] {
            assert!(!doubtful(honest), "{honest}");
        }
        let kept = lent("Migrated 40 services to Kubernetes without downtime. I never used Docker.");
        assert!(kept.contains("Kubernetes") && !kept.contains("Docker"), "{kept}");
    }
}
