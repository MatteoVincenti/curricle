//! Compact texts for agents, and the pages that a person reads before deciding.

use std::fmt::Write as _;

use curricle_text::Lang;
use curricle_text::lint::Severity;

use crate::contacts;
use crate::dates::{YearMonth, print_period};
use crate::job::{Necessity, Profile, State};
use crate::ledger::Texts;
use crate::model::{Application, Career, Entry, Fact, Status, hash_of};
use crate::resume::{Draft, Line, Resume, Weight, fill, line_hash};
use crate::say::{self, pick};
use crate::score::Score;

/// Agents cut long outputs and long lines. Files stay under this size, and lines under [`WRAP`].
const CHUNK: usize = 18_000;
const WRAP: usize = 1_000;

/// Split a text into files that an agent can read whole. Quotes ignore line breaks, so wrapping is safe.
pub fn chunks(name: &str, text: &str) -> Vec<(String, String)> {
    let mut parts = vec![String::new()];
    for line in text.lines().flat_map(wrap) {
        if parts.last().is_some_and(|p| !p.is_empty() && p.len() + line.len() > CHUNK) {
            parts.push(String::new());
        }
        if let Some(part) = parts.last_mut() {
            part.push_str(line);
            part.push('\n');
        }
    }
    let many = parts.len() > 1;
    parts
        .into_iter()
        .enumerate()
        .map(|(i, part)| (if many { format!("{name}-{}.md", i + 1) } else { format!("{name}.md") }, part))
        .collect()
}

fn wrap(line: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = line;
    while rest.len() > WRAP {
        let limit = (0..=WRAP).rev().find(|i| rest.is_char_boundary(*i)).unwrap_or(rest.len());
        let cut = rest[..limit].rfind(' ').filter(|c| *c > 0).unwrap_or(limit);
        out.push(&rest[..cut]);
        rest = rest[cut..].trim_start();
    }
    out.push(rest);
    out
}

/// A source as the agent sees it: without contacts and identifiers.
pub fn source(career: &Career, texts: &Texts, id: &str) -> String {
    let Some(source) = career.source(id) else { return String::new() };
    let mut out =
        format!("Source {} ({:?}, {}): {}\n", source.id, source.kind, source.lang.code(), source.name)
            .to_lowercase();
    if let Some(question) =
        source.question.as_deref().and_then(|q| career.questions.iter().find(|k| k.id == q))
    {
        let _ = writeln!(out, "Question: {}", question.text);
        if let Some(entry) = &question.entry {
            let _ = writeln!(out, "About entry: {entry}");
        }
    }
    if let Some(corrected) = &source.corrects {
        let what = career
            .fact(corrected)
            .map(|f| f.statement.clone())
            .or_else(|| career.entry(corrected).map(|e| heading(e, e.lang)));
        let entry = career.fact(corrected).and_then(|f| f.entry.clone()).unwrap_or_else(|| "none".into());
        let _ = writeln!(
            out,
            "The person corrects {corrected}: {}\nEntry of that fact: {entry}",
            what.unwrap_or_default()
        );
    }
    let _ = write!(out, "\n---\n{}\n---\n", contacts::mask(texts.get(&source.text)));
    out
}

/// `Senior Developer, Fabbrica Demo S.r.l., Milan, Jan 2023 – Dec 2024`.
pub fn heading(entry: &Entry, lang: Lang) -> String {
    let dates = print_period(entry.start, entry.end, lang);
    [Some(entry.title.as_str()), entry.org.as_deref(), entry.location.as_deref(), dates.as_deref()]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(", ")
}

/// Approved knowledge, one line for each item. `quotes` adds the words of the source.
pub fn knowledge(career: &Career, quotes: bool) -> String {
    let mut out = String::new();
    let facts = |out: &mut String, entry: Option<&str>| {
        for f in career.usable_facts().filter(|f| f.entry.as_deref() == entry) {
            let _ = writeln!(out, "{}", fact_line(f, quotes));
        }
    };
    for entry in career.entries.iter().filter(|e| e.approved()) {
        let _ = writeln!(
            out,
            "\n{} {:?} [{}]: {}",
            entry.id,
            entry.kind,
            entry.lang.code(),
            heading(entry, entry.lang)
        );
        facts(&mut out, Some(&entry.id));
    }
    out.push_str("\nGeneral:\n");
    facts(&mut out, None);
    let denied: Vec<_> = career.facts.iter().filter(|f| f.approved() && !f.usable()).collect();
    if !denied.is_empty() {
        out.push_str("\nNot done, or only planned. Never print these:\n");
        for f in denied {
            let _ = writeln!(out, "  {} {:?}: {}", f.id, f.polarity, f.statement);
        }
    }
    out
}

fn fact_line(f: &Fact, quotes: bool) -> String {
    let mut line = format!("  {} {:?} {:?}: {}", f.id, f.kind, f.level, f.statement);
    if !f.tech.is_empty() {
        let _ = write!(line, " [{}]", f.tech.join(", "));
    }
    if quotes {
        let _ = write!(line, " «{}»", contacts::mask(&one_line(&f.evidence.context)));
    }
    line
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Everything already proposed, so that an extraction can link to it.
pub fn known(career: &Career) -> String {
    let mut out = String::new();
    for entry in
        career.entries.iter().filter(|e| !matches!(e.decision.status, Status::Rejected | Status::Superseded))
    {
        let _ = writeln!(out, "{} {:?}: {}", entry.id, entry.kind, heading(entry, entry.lang));
    }
    let refused: Vec<_> = career.facts.iter().filter(|f| f.decision.status == Status::Rejected).collect();
    if !refused.is_empty() {
        out.push_str("\nRefused by the person. Do not propose them again from the same source:\n");
        for f in refused {
            let _ = writeln!(out, "  {}", f.statement);
        }
    }
    if out.is_empty() { "Nothing yet.\n".into() } else { out }
}

/// Requirements with the current mapping.
pub fn requirements(profile: &Profile, score: Option<&Score>) -> String {
    let mut out = format!("Role: {}\n", profile.title);
    for (label, value) in [
        ("Company", &profile.org),
        ("Place", &profile.location),
        ("Arrangement", &profile.arrangement),
        ("Contract", &profile.contract),
        ("Seniority", &profile.seniority),
    ] {
        if let Some(value) = value {
            let _ = writeln!(out, "{label}: {value}");
        }
    }
    out.push('\n');
    for r in &profile.requirements {
        let _ =
            write!(out, "{} {:?} {:?}: {} «{}»", r.id, r.necessity, r.category, r.text, one_line(&r.quote));
        if r.protected {
            out.push_str(" (protected characteristic: ignore)");
        }
        if let Some(line) = score.and_then(|s| s.lines.iter().find(|l| l.requirement == r.id)) {
            let _ = write!(out, " → {:?} {}: {}", line.state, line.facts.join(" "), line.reason);
        }
        out.push('\n');
    }
    out
}

/// The voice guide for a writer or a reviewer.
pub fn voice(career: &Career) -> String {
    let mut out = match &career.voice.guide {
        Some(g) => format!("Tone: {}\nSentences: {}\nPrefer: {}\nAvoid: {}\nExample: {}\n", g.tone, g.sentences, g.prefer.join(", "), g.avoid.join(", "), g.example),
        None => "No guide: plain verbs, concrete nouns, short sentences, no first person, no adjectives about the person.\n".to_string(),
    };
    if !career.voice.rules.forbidden.is_empty() {
        let _ = writeln!(out, "Forbidden by the person: {}", career.voice.rules.forbidden.join(", "));
    }
    out
}

/// The resume with the identifiers of its lines. `facts` adds what stands behind each line.
pub fn resume(career: &Career, app: &Application, resume: &Resume, today: YearMonth, facts: bool) -> String {
    let mut out = String::new();
    let line = |out: &mut String, l: &Line| {
        let _ =
            writeln!(out, "{}: {}", l.id, fill(&l.text, career, today).unwrap_or_else(|_| l.text.clone()));
        if facts {
            for f in l.facts.iter().filter_map(|id| career.fact(id)) {
                let _ = writeln!(out, "    {}", fact_line(f, true).trim_start());
            }
            if !l.new_words.is_empty() {
                let _ = writeln!(out, "    words not in the facts: {}", l.new_words.join(", "));
            }
        }
    };
    for l in resume.headline.iter().chain(&resume.summary) {
        line(&mut out, l);
    }
    for g in &resume.skills {
        let _ = writeln!(
            out,
            "{}: {}",
            g.label,
            g.items.iter().map(|i| format!("{} ({})", i.term, i.fact)).collect::<Vec<_>>().join(", ")
        );
    }
    for p in &resume.positions {
        if let Some(entry) = career.entry(&p.entry) {
            let _ = writeln!(out, "\n{} {}", p.entry, heading(entry, app.lang));
        }
        for l in &p.lines {
            line(&mut out, l);
        }
    }
    out.push('\n');
    for l in &resume.languages {
        line(&mut out, l);
    }
    for o in &resume.omitted {
        let _ = writeln!(
            out,
            "Left out: {} ({})",
            career.entry(&o.entry).map(|e| heading(e, app.lang)).unwrap_or_default(),
            o.reason
        );
    }
    out
}

/// Open findings of rules, reviewers and the person.
pub fn findings(draft: &Draft, lines: &dyn Fn(&str) -> bool) -> String {
    let mut out = String::new();
    if !draft.notes.is_empty() {
        out.push_str("The person asks:\n");
        for note in &draft.notes {
            let _ = writeln!(out, "- {note}");
        }
    }
    for f in draft.findings.iter().filter(|f| f.severity >= Severity::Warning) {
        let _ = writeln!(out, "- rule {} on {}: {:?}. {}", f.rule, f.passages.join(", "), f.excerpt, f.hint);
    }
    for review in &draft.reviews {
        for f in review
            .findings
            .iter()
            .filter(|f| f.weight >= Weight::Should && f.line.as_deref().is_none_or(lines))
        {
            let _ = writeln!(
                out,
                "- {} ({:?}) on {}: {}{}",
                review.role,
                f.weight,
                f.line.as_deref().unwrap_or("the whole resume"),
                f.issue,
                f.suggestion.as_ref().map(|s| format!(" Suggestion: {s}")).unwrap_or_default()
            );
        }
    }
    out
}

/// Page: entries and facts to confirm.
pub fn show_facts(career: &Career, items: &[String]) -> String {
    let lang = career.settings.language;
    let mut out = pick(
        lang,
        "Is this right? Tell me what is wrong, what is missing and what you do not want. The words between «» come from your documents.\n",
        "È giusto? Dimmi che cosa è sbagliato, che cosa manca e che cosa non vuoi. Le parole tra «» vengono dai tuoi documenti.\n",
    )
    .to_string();
    let mut under: Option<Option<&str>> = None;
    for id in items {
        if let Some(entry) = career.entry(id) {
            let quote = entry.evidence.last().map(|e| one_line(&e.quote)).unwrap_or_default();
            let _ = writeln!(out, "\n**{}** [{id}]\n«{quote}»", heading(entry, lang));
            under = Some(Some(id));
        }
        if let Some(fact) = career.fact(id) {
            if under != Some(fact.entry.as_deref()) {
                let title = fact
                    .entry
                    .as_deref()
                    .and_then(|e| career.entry(e))
                    .map_or_else(|| pick(lang, "General", "In generale").to_string(), |e| heading(e, lang));
                let _ = writeln!(out, "\n**{title}**");
                under = Some(fact.entry.as_deref());
            }
            let mark = if fact.attention.is_empty() { "" } else { "⚠ " };
            let source = career.source(&fact.evidence.source).map(|s| s.name.as_str()).unwrap_or_default();
            let _ = write!(
                out,
                "- {mark}[{id}] {} — «{}» ({})",
                fact.statement,
                contacts::mask(&one_line(&fact.evidence.context)),
                short(source)
            );
            if !fact.attention.is_empty() {
                let reasons: Vec<_> = fact.attention.iter().map(|a| say::attention(lang, *a)).collect();
                let _ = write!(out, " — **{}**", reasons.join("; "));
            }
            out.push('\n');
        }
    }
    if items.iter().filter_map(|i| career.fact(i)).any(|f| !f.attention.is_empty()) {
        out.push_str(pick(
            lang,
            "\n⚠ needs an answer of its own, one by one.\n",
            "\n⚠ vuole una risposta apposta, una per una.\n",
        ));
    }
    out
}

fn short(text: &str) -> String {
    let mut out: String = text.chars().take(50).collect();
    if text.chars().count() > 50 {
        out.push('…');
    }
    out
}

/// Page: the reading of the posting.
pub fn show_job(career: &Career, profile: &Profile) -> String {
    let lang = career.settings.language;
    let mut out = format!("**{}**", profile.title);
    for value in [
        &profile.org,
        &profile.location,
        &profile.arrangement,
        &profile.contract,
        &profile.seniority,
        &profile.compensation,
    ]
    .into_iter()
    .flatten()
    {
        let _ = write!(out, ", {value}");
    }
    out.push('\n');
    for (necessity, title) in [
        (Necessity::Must, pick(lang, "Required", "Richiesto")),
        (Necessity::Nice, pick(lang, "A plus", "Gradito")),
        (Necessity::Implied, pick(lang, "Not written, read between the lines", "Non scritto, dedotto")),
    ] {
        let rows: Vec<_> =
            profile.requirements.iter().filter(|r| r.necessity == necessity && r.waived.is_none()).collect();
        if rows.is_empty() {
            continue;
        }
        let _ = writeln!(out, "\n{title}:");
        for r in rows {
            let _ = write!(out, "- [{}] {} — «{}»", r.id, r.text, one_line(&r.quote));
            if r.protected {
                out.push_str(pick(
                    lang,
                    " — **it touches a protected characteristic: it does not count in the score**",
                    " — **riguarda una caratteristica protetta: non conta nel punteggio**",
                ));
            }
            out.push('\n');
        }
    }
    for (title, rows) in [
        (pick(lang, "Doubtful points", "Punti dubbi"), &profile.doubts),
        (pick(lang, "How to apply", "Come candidarsi"), &profile.instructions),
        (
            pick(
                lang,
                "Sentences of the posting that nothing above covers",
                "Frasi dell'annuncio non coperte da nulla qui sopra",
            ),
            &profile.uncovered,
        ),
    ] {
        if !rows.is_empty() {
            let _ = writeln!(out, "\n{title}:");
            for row in rows {
                let _ = writeln!(out, "- {}", one_line(row));
            }
        }
    }
    out.push_str(pick(
        lang,
        "\nIs this reading right? Tell me if a requirement is wrong, or does not apply to you.\n",
        "\nHo letto bene l'annuncio? Dimmi se un requisito è sbagliato o non ti riguarda.\n",
    ));
    out
}

/// Page: name and contacts to confirm. Values are shortened; their owner recognises them.
pub fn show_identity(career: &Career) -> String {
    let lang = career.settings.language;
    let id = &career.identity;
    let mut out = pick(lang, "This goes at the top of the resume:\n", "Questo va in testa al curriculum:\n")
        .to_string();
    let _ = writeln!(out, "- {}: {}", pick(lang, "Name", "Nome"), id.name.as_deref().unwrap_or("?"));
    let _ = writeln!(out, "- {}: {}", pick(lang, "Place", "Luogo"), id.location.as_deref().unwrap_or("?"));
    out.push_str(pick(
        lang,
        "\nContacts found in the documents. Which ones do you want?\n",
        "\nContatti trovati nei documenti. Quali vuoi?\n",
    ));
    for (i, found) in id.found.iter().enumerate() {
        let _ = writeln!(out, "- [c{}] {}", i + 1, contacts::hint(found.field, &found.value));
    }
    if id.found.is_empty() {
        out.push_str(pick(
            lang,
            "- none: which email or phone should I print?\n",
            "- nessuno: quale email o telefono devo stampare?\n",
        ));
    }
    out
}

/// Page: the resume to approve, with the lines that need their own answer.
pub fn show_draft(
    career: &Career,
    app: &Application,
    draft: &Draft,
    preview: &str,
    score: Option<&Score>,
) -> String {
    let lang = career.settings.language;
    let mut out = format!("{preview}\n---\n\n{}\n", draft.resume.positioning);
    let open: Vec<_> = crate::resume::open_lines(career, app, &draft.resume);
    if !open.is_empty() {
        out.push_str(pick(
            lang,
            "\n⚠ These lines need an answer each:\n",
            "\n⚠ Queste righe vogliono una risposta ciascuna:\n",
        ));
        for l in open {
            let reasons: Vec<_> = l.attention.iter().map(|a| say::attention(lang, *a)).collect();
            let _ = writeln!(out, "- [{}] {} — **{}**", l.id, l.text, reasons.join("; "));
            for f in l.facts.iter().filter_map(|id| career.fact(id)) {
                let _ = writeln!(out, "  «{}»", contacts::mask(&one_line(&f.evidence.context)));
            }
        }
    }
    for t in crate::resume::open_titles(career, app, &draft.resume) {
        let original = career.entry(&t.entry).map(|e| e.title.as_str()).unwrap_or_default();
        let _ = writeln!(out, "- ⚠ [title:{}] {} → {}", t.entry, original, t.title);
    }
    if !draft.resume.omitted.is_empty() {
        out.push_str(pick(lang, "\nLeft out:\n", "\nLasciato fuori:\n"));
        for o in &draft.resume.omitted {
            let _ = writeln!(
                out,
                "- {} — {}",
                career.entry(&o.entry).map(|e| heading(e, app.lang)).unwrap_or_default(),
                o.reason
            );
        }
    }
    if let Some(score) = score {
        out.push_str(&uncovered(score, lang));
    }
    let left: Vec<_> = draft
        .reviews
        .iter()
        .flat_map(|r| r.findings.iter().filter(|f| f.weight == Weight::Must).map(move |f| (&r.role, f)))
        .collect();
    if !left.is_empty() {
        out.push_str(pick(lang, "\nThe reviewers insisted on:\n", "\nI revisori hanno insistito su:\n"));
        for (role, f) in left {
            let _ = writeln!(out, "- {role}, {}: {}", f.line.as_deref().unwrap_or("-"), f.issue);
        }
    }
    out.push_str(pick(
        lang,
        "\nDo you approve this text, or what should change?\n",
        "\nApprovi questo testo, o che cosa va cambiato?\n",
    ));
    out
}

/// Requirements that the resume cannot answer.
pub fn uncovered(score: &Score, lang: Lang) -> String {
    let rows: Vec<_> = score
        .lines
        .iter()
        .filter(|l| {
            l.necessity == Necessity::Must && matches!(l.state, State::Gap | State::Unknown | State::Clarify)
        })
        .collect();
    if rows.is_empty() {
        return String::new();
    }
    let mut out = pick(
        lang,
        "\nRequired by the posting and not in your facts:\n",
        "\nRichiesto dall'annuncio e assente dai tuoi fatti:\n",
    )
    .to_string();
    for l in rows {
        let _ = writeln!(out, "- {}", l.text);
    }
    out
}

/// Whether a stored approval of a line is still good, for reports.
pub fn line_approved(career: &Career, app: &Application, draft: &Draft, line: &Line) -> bool {
    let hash = line_hash(career, app.lang, line);
    if line.attention.is_empty() {
        draft.decision.approved(&hash_of(&draft.resume))
    } else {
        app.approved_lines.contains_key(&hash)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_texts_are_split_and_wrapped_without_loss() {
        let text = format!("{}\n", "parola ".repeat(6_000));
        let parts = chunks("s1", &text);
        assert!(parts.len() > 1);
        assert!(parts.iter().all(|(_, p)| p.len() <= CHUNK + WRAP + 1 && p.lines().all(|l| l.len() <= WRAP)));
        let joined: String = parts.iter().map(|(_, p)| p.as_str()).collect();
        assert_eq!(joined.split_whitespace().count(), 6_000);
    }

    #[test]
    fn agents_never_see_contacts() {
        let mut career = crate::testing::career();
        let texts =
            Texts([("t1".to_string(), "Giulia, giulia@example.com, +39 02 0000 0000".to_string())].into());
        assert!(!source(&career, &texts, "s1").contains("example.com"));
        career.identity.found = vec![crate::model::Found {
            field: crate::model::ContactField::Email,
            value: "giulia@example.com".into(),
            source: "s1".into(),
        }];
        assert!(show_identity(&career).contains("gi…@example.com"));
        assert!(!show_identity(&career).contains("giulia@"));
    }
}
