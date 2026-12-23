//! The evidence ledger: nothing enters the knowledge base unless the engine finds it in a source.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use curricle_text::denial;
use curricle_text::numbers::{self, Decimal, Figure, Unit};
use curricle_text::wording::{self, Level};
use curricle_text::{Lang, normalize, sentence, terms};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::dates::{self, End, YearMonth};
use crate::guard::{self, Obtained};
use crate::model::{
    Approval, Attention, Career, Decision, Entry, EntryKind, Evidence, Fact, FactKind, Metric, Polarity,
    Source, SourceKind, Status,
};

/// Normalised texts by hash. The caller loads them; nothing in this crate reads files.
#[derive(Debug, Clone, Default)]
pub struct Texts(pub BTreeMap<String, String>);

impl Texts {
    pub fn get(&self, hash: &str) -> &str {
        self.0.get(hash).map_or("", String::as_str)
    }
}

/// A reason to refuse something, precise enough for an agent to correct it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Issue {
    /// Stable identifier such as `quote_not_found`.
    pub code: String,
    /// Where: `facts[2].quote`.
    pub path: String,
    pub message: String,
}

impl Issue {
    pub fn new(code: &str, path: impl Into<String>, message: impl Into<String>) -> Self {
        Self { code: code.to_string(), path: path.into(), message: message.into() }
    }
}

/// A position, degree or project proposed by the agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EntryDraft {
    /// A name for this entry inside the answer, for `facts[].entry`: "A", "B".
    pub key: String,
    /// The identifier of an entry that is already known and describes the same position. Its sources are joined.
    #[serde(default)]
    pub same_as: Option<String>,
    pub kind: EntryKind,
    /// Exactly as in the source, in its language.
    pub title: String,
    #[serde(default)]
    pub org: Option<String>,
    #[serde(default)]
    pub location: Option<String>,
    #[serde(default)]
    pub start: Option<YearMonth>,
    /// `"present"` or `{"on": "2023-05"}`.
    #[serde(default)]
    pub end: Option<End>,
    pub source: String,
    /// The words of the source that contain title, organisation, place and dates. Up to three passages.
    pub quotes: Vec<String>,
}

/// A fact proposed by the agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FactDraft {
    /// The key of an entry in this answer, or the identifier of a known one. Leave it out for general skills,
    /// languages and preferences.
    #[serde(default)]
    pub entry: Option<String>,
    pub kind: FactKind,
    /// One claim, in the language of the source, with no word that adds to it.
    pub statement: String,
    /// How much of the work the source gives to the person. When in doubt, the lower one.
    pub level: Level,
    #[serde(default)]
    pub polarity: Polarity,
    /// Technologies, tools and methods named in the quote.
    #[serde(default)]
    pub tech: Vec<String>,
    #[serde(default)]
    pub metrics: Vec<Metric>,
    pub source: String,
    /// The words of the source that prove the statement, copied exactly.
    pub quote: String,
}

/// Fold the differences that copying introduces: spaces, line breaks, typographic quotes and dashes, emphasis marks.
fn fold(text: &str) -> (String, Vec<usize>) {
    let mut out = String::with_capacity(text.len());
    let mut offsets = Vec::with_capacity(text.len());
    for (at, c) in text.char_indices() {
        let folded = match c {
            c if c.is_whitespace() => continue,
            '*' | '`' | '|' => continue,
            '’' | '‘' | 'ʼ' => '\'',
            '“' | '”' | '„' | '«' | '»' => '"',
            '–' | '—' | '‑' | '−' => '-',
            c => c,
        };
        for _ in 0..folded.len_utf8() {
            offsets.push(at);
        }
        out.push(folded);
    }
    offsets.push(text.len());
    (out, offsets)
}

/// Find a quote in a text, ignoring layout. The first occurrence after `from` wins, then the first of all.
pub fn locate(text: &str, quote: &str, from: usize) -> Option<Range<usize>> {
    let (needle, _) = fold(quote);
    if needle.is_empty() {
        return None;
    }
    let (hay, offsets) = fold(text);
    let start_in_hay = offsets.partition_point(|&o| o < from).min(hay.len());
    let at = hay
        .get(start_in_hay..)
        .and_then(|rest| rest.find(&needle).map(|i| i + start_in_hay))
        .or_else(|| hay.find(&needle))?;
    let start = *offsets.get(at)?;
    let last = *offsets.get(at + needle.len() - 1)?;
    let end = last + text[last..].chars().next().map_or(0, char::len_utf8);
    Some(start..end)
}

/// Build the evidence for a quote, or say why there is none.
fn evidence(source: &Source, texts: &Texts, quote: &str, from: usize, path: &str) -> Result<Evidence, Issue> {
    let text = texts.get(&source.text);
    let Some(span) = locate(text, quote, from) else {
        return Err(Issue::new(
            "quote_not_found",
            path,
            format!(
                "this passage is not in source {}: copy the words exactly, without joining distant parts",
                source.id
            ),
        ));
    };
    let context = sentence::widen(text, span.clone());
    Ok(Evidence {
        source: source.id.clone(),
        text: source.text.clone(),
        quote: text[span.clone()].to_string(),
        start: span.start,
        end: span.end,
        context: text[context].to_string(),
    })
}

/// The source that a draft names, when it may prove something.
fn proving_source<'a>(career: &'a Career, id: &str, path: &str) -> Result<&'a Source, Issue> {
    let Some(source) = career.source(id) else {
        return Err(Issue::new("unknown_source", path, format!("there is no source {id}")));
    };
    if source.kind == SourceKind::Voice {
        return Err(Issue::new(
            "source_proves_nothing",
            path,
            format!("{id} is a writing sample, not evidence"),
        ));
    }
    Ok(source)
}

/// A quote that also stands in a job posting is the employer's wish, not the person's history.
fn from_posting(career: &Career, texts: &Texts, quote: &str) -> bool {
    let (needle, _) = fold(quote);
    needle.chars().count() >= 40
        && career
            .applications
            .iter()
            .filter_map(|a| a.post.as_ref())
            .any(|p| fold(texts.get(&p.text)).0.contains(&needle))
}

/// True when `part` stands in `whole` as whole words, ignoring case, spaces and typographic differences.
pub fn contains_words(whole: &str, part: &str) -> bool {
    let (hay, needle) = (words_of(whole), words_of(part));
    !needle.trim().is_empty() && hay.contains(&needle)
}

/// A name in a text, where "APIs" is the plural of "API" and not another name.
pub fn contains_name(whole: &str, name: &str) -> bool {
    let single = name.strip_suffix('s').filter(|s| s.len() > 1 && s.chars().all(char::is_uppercase));
    contains_words(whole, name) || single.is_some_and(|s| contains_words(whole, s))
}

/// Lower-cased words separated and surrounded by single spaces.
fn words_of(text: &str) -> String {
    let mut out = String::from(" ");
    for c in text.chars() {
        if c.is_alphanumeric() || matches!(c, '+' | '#') {
            out.extend(c.to_lowercase());
        } else if !out.ends_with(' ') {
            out.push(' ');
        }
    }
    if !out.ends_with(' ') {
        out.push(' ');
    }
    out
}

fn later(date: YearMonth, than: YearMonth) -> bool {
    date.year > than.year
        || (date.year == than.year && date.month.zip(than.month).is_some_and(|(a, b)| a > b))
}

/// Characters before a passage in which a heading may say what it is.
const HEADING_REACH: usize = 1_500;

/// Whether a source calls something a certificate or a title of study, in the passage or shortly before it.
fn named_as(kind: EntryKind, source: &Source, texts: &Texts, found: &[Evidence]) -> bool {
    if !matches!(kind, EntryKind::Certification | EntryKind::Education) {
        return true;
    }
    let text = texts.get(&source.text);
    found.iter().any(|e| {
        let from = e.start.saturating_sub(HEADING_REACH);
        let from = (from..=e.start).find(|i| text.is_char_boundary(*i)).unwrap_or(e.start);
        text.get(from..e.end).is_some_and(|around| guard::names_study(kind, around))
    })
}

/// Facts of the same position, from another source, that say the same thing with another figure.
pub fn other_figures(career: &Career, fact: &Fact) -> Vec<String> {
    // A year beside the figure does not make it another claim.
    let figures = |f: &Fact| -> Vec<_> {
        guard::figures(&f.statement, f.lang).into_iter().filter(|(n, _)| !n.is_year()).collect()
    };
    let mine = figures(fact);
    if mine.is_empty() || fact.polarity != Polarity::Affirmed {
        return Vec::new();
    }
    let words = |f: &Fact| f.statement.chars().filter(|c| !c.is_numeric()).collect::<String>();
    career
        .facts
        .iter()
        .filter(|f| matches!(f.decision.status, Status::Proposed | Status::Approved))
        .filter(|f| f.polarity == Polarity::Affirmed && f.entry == fact.entry && f.lang == fact.lang)
        .filter(|f| f.evidence.source != fact.evidence.source)
        .filter(|f| {
            let theirs = figures(f);
            // Unit by unit: a duration that only one of them states is not a disagreement.
            let of = |all: &[(Figure, bool)], unit: Unit| -> Vec<_> {
                all.iter().filter(|(n, _)| n.unit == unit).cloned().collect()
            };
            mine.iter().any(|(n, _)| {
                let (ours, others) = (of(&mine, n.unit), of(&theirs, n.unit));
                !others.is_empty()
                    && !guard::unsupported_figures(&ours, &others).is_empty()
                    && !guard::unsupported_figures(&others, &ours).is_empty()
            }) && guard::same_claim(&words(fact), &words(f), fact.lang)
        })
        .map(|f| f.id.clone())
        .collect()
}

/// Check a proposed entry against its source and turn it into an entry that waits for the person.
///
/// `known` is the entry that the draft completes or corrects: what it repeats needs no new quote.
pub fn check_entry(
    career: &Career,
    texts: &Texts,
    draft: &EntryDraft,
    known: Option<&Entry>,
    path: &str,
) -> Result<Entry, Vec<Issue>> {
    let source = proving_source(career, &draft.source, &format!("{path}.source")).map_err(|i| vec![i])?;
    let mut issues = Vec::new();
    let mut found = Vec::new();
    if draft.quotes.is_empty() || draft.quotes.len() > 3 {
        issues.push(Issue::new("quote_count", format!("{path}.quotes"), "give one to three passages"));
    }
    for (i, quote) in draft.quotes.iter().enumerate() {
        match evidence(source, texts, quote, 0, &format!("{path}.quotes[{i}]")) {
            Ok(e) => found.push(e),
            Err(issue) => issues.push(issue),
        }
    }
    if from_posting(career, texts, &draft.quotes.join(" ")) {
        issues.push(Issue::new(
            "quote_from_posting",
            format!("{path}.quotes"),
            "this text comes from a job posting",
        ));
    }
    if !issues.is_empty() {
        return Err(issues);
    }
    if known.is_none() && !named_as(draft.kind, source, texts, &found) {
        issues.push(Issue::new(
            "kind_not_in_source",
            format!("{path}.kind"),
            "nothing near the quote calls this a certificate or a title of study: use another kind, or quote the words that do",
        ));
    }
    // One passage that states it plainly is enough.
    let whole = texts.get(&source.text);
    let names: Vec<&str> = [&draft.org, &draft.location].into_iter().flatten().map(String::as_str).collect();
    let obtained = known.is_none().then(|| {
        found
            .iter()
            .filter(|e| contains_words(&e.context, &draft.title))
            .map(|e| guard::obtained(draft.kind, &draft.title, &names, &e.context, draft.end.is_some()))
            .min()
            // The plain forms are those of two languages.
            .map(|o| if o == Obtained::Yes && Lang::foreign(whole) { Obtained::Unclear } else { o })
            // The title stands in no single passage.
            .unwrap_or(Obtained::Unclear)
    });
    if let Some(Obtained::No(words)) = &obtained {
        issues.push(Issue::new(
            "not_obtained",
            format!("{path}.title"),
            format!(
                "the passage speaks of something not finished, not obtained or only wished ({words}): leave the entry out, or ask the person and quote their answer; a study that goes on needs its end, \"present\" or the expected date"
            ),
        ));
    }
    let quoted: String = found.iter().map(|e| e.quote.as_str()).collect::<Vec<_>>().join("\n");
    let same = |field: Option<&String>, value: &str| {
        field.is_some_and(|f| normalize::skeleton(f) == normalize::skeleton(value))
    };
    for (field, value, before) in [
        ("title", Some(&draft.title), known.map(|k| &k.title)),
        ("org", draft.org.as_ref(), known.and_then(|k| k.org.as_ref())),
        ("location", draft.location.as_ref(), known.and_then(|k| k.location.as_ref())),
    ] {
        if let Some(value) = value
            && !contains_words(&quoted, value)
            && !same(before, value)
        {
            issues.push(Issue::new(
                "not_in_quote",
                format!("{path}.{field}"),
                format!("{value:?} is not in the quoted passages: quote the words that contain it, or leave the field out"),
            ));
        }
    }
    let seen = dates::mentions(&quoted);
    let end_date = match draft.end {
        Some(End::On(date)) => Some(date),
        Some(End::Present)
            if !(seen.present || draft.kind == EntryKind::Education && dates::studying(&quoted))
                && known.is_none_or(|k| k.end != Some(End::Present))
                && draft.start.is_none_or(|start| seen.dates.iter().any(|d| later(*d, start))) =>
        {
            issues.push(Issue::new(
                "date_not_in_quote",
                format!("{path}.end"),
                "the quote does not say that it is still going on: quote the words that do, or give the end",
            ));
            None
        }
        _ => None,
    };
    let known_end = known.and_then(|k| match k.end {
        Some(End::On(date)) => Some(date),
        _ => None,
    });
    for (field, date, before) in
        [("start", draft.start, known.and_then(|k| k.start)), ("end", end_date, known_end)]
    {
        if let Some(date) = date
            && before != Some(date)
            && !seen.supports(date)
        {
            issues.push(Issue::new(
                "date_not_in_quote",
                format!("{path}.{field}"),
                format!("{date} is not in the quoted passages with this precision"),
            ));
        }
    }
    if let (Some(start), Some(end)) = (draft.start, end_date)
        && end.year < start.year
    {
        issues.push(Issue::new("period_reversed", format!("{path}.end"), "the end comes before the start"));
    }
    if !issues.is_empty() {
        return Err(issues);
    }
    Ok(Entry {
        id: String::new(),
        kind: draft.kind,
        title: clean(&draft.title),
        org: draft.org.as_deref().map(clean),
        location: draft.location.as_deref().map(clean),
        start: draft.start,
        end: draft.end,
        lang: source.lang,
        evidence: found,
        translations: BTreeMap::new(),
        attention: (obtained == Some(Obtained::Unclear))
            .then_some(Attention::Unfinished)
            .into_iter()
            .collect(),
        decision: Decision::default(),
    })
}

fn clean(text: &str) -> String {
    normalize::normalize(text).text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Check a proposed fact against its source. `entry` is the position it belongs to, when there is one.
pub fn check_fact(
    career: &Career,
    texts: &Texts,
    draft: &FactDraft,
    entry: Option<&Entry>,
    entries: &[Entry],
    path: &str,
) -> Result<Fact, Vec<Issue>> {
    let source = proving_source(career, &draft.source, &format!("{path}.source")).map_err(|i| vec![i])?;
    let header = entry.and_then(|e| e.evidence.iter().find(|q| q.text == source.text)).map_or(0, |q| q.start);
    let evidence =
        evidence(source, texts, &draft.quote, header, &format!("{path}.quote")).map_err(|i| vec![i])?;
    let statement = clean(&draft.statement);
    let mut issues = Vec::new();
    if statement.chars().count() < 2 || statement.chars().count() > 400 {
        issues.push(Issue::new(
            "statement_length",
            format!("{path}.statement"),
            "write one claim of at most 400 characters",
        ));
    }
    if from_posting(career, texts, &draft.quote) {
        issues.push(Issue::new(
            "quote_from_posting",
            format!("{path}.quote"),
            "this text comes from a job posting",
        ));
    }
    let around = Around::of(career, source, &evidence.context);
    let from_question =
        supported(&statement, &around, entry, source.lang, &format!("{path}.statement"), &mut issues);
    // The person does not read this list word by word: a tool that the passage denies must not enter it.
    let named = match draft.polarity {
        Polarity::Affirmed => format!("{}\n{}", denial::lent(&around.full), denial::affirmed(&statement)),
        _ => around.full.clone(),
    };
    let named = Around { full: named, question: around.question.clone() };
    let (tech, tech_from_question) = check_tech(&draft.tech, &named, path, &mut issues);
    check_metrics(&draft.metrics, &around.full, source.lang, path, &mut issues);
    check_marks(&statement, &around, entry, path, &mut issues);

    let support = guard::support(&around.full);
    // A denial claims no work: its level means nothing.
    let claims = draft.polarity != Polarity::Negated;
    if claims && draft.level > support.max {
        issues.push(Issue::new(
            "level_too_high",
            format!("{path}.level"),
            format!(
                "the source supports at most {:?}: quote the words that say more, or lower the level",
                support.max
            )
            .to_lowercase(),
        ));
    }
    // "Helped residents to dress" is the work of who does it alone, and says enough of who lent a hand.
    let modest = draft.level == Level::Contributed && guard::says_helped(&statement);
    let claimed = guard::claimed(&statement);
    if claims && claimed > draft.level && !(modest && claimed == Level::Executed) {
        issues.push(Issue::new(
            "statement_above_level",
            format!("{path}.statement"),
            "the statement claims more responsibility than its level: use a plainer verb",
        ));
    }
    let (negated, hedged) = (wording::negated(&evidence.context), guard::hedged(&evidence.context));
    match draft.polarity {
        Polarity::Negated if !negated => {
            issues.push(Issue::new(
                "polarity_unsupported",
                format!("{path}.polarity"),
                "the source does not deny anything here",
            ));
        }
        Polarity::Planned if !hedged && !negated => {
            issues.push(Issue::new(
                "polarity_unsupported",
                format!("{path}.polarity"),
                "the source does not speak of a plan here",
            ));
        }
        _ => {}
    }
    if !issues.is_empty() {
        return Err(issues);
    }

    let mut attention = BTreeSet::new();
    if from_question || tech_from_question {
        attention.insert(Attention::FromQuestion);
    }
    // What the statement itself denies is before the eyes of the person. What it leaves out is not.
    let left_out = wording::denials(&evidence.context) > wording::denials(&statement);
    if negated && (left_out || draft.polarity != Polarity::Affirmed) {
        attention.insert(Attention::Negation);
    }
    // Context and preferences claim no work.
    let work = !matches!(draft.kind, FactKind::Context | FactKind::Preference);
    let known = !Lang::foreign(texts.get(&source.text));
    if claims && work && !(known && guard::plainly(&evidence.context, draft.level, &draft.tech)) {
        attention.insert(Attention::Unusual);
    }
    if hedged || claims && denial::open_work(&evidence.context) {
        attention.insert(Attention::Hedge);
    }
    let team = claims && (guard::team_result(&evidence.context) || guard::others_did(&evidence.context));
    let others = claims && denial::by_others(&evidence.context);
    if others || (support.ambiguous || team) && draft.level > Level::Contributed {
        attention.insert(Attention::MixedResponsibility);
    }
    // The person once said that they did not do this: a new source does not overrule them in silence.
    if claims && denied(career, &statement, &tech, entry, source.lang) {
        attention.insert(Attention::Negation);
    }
    if source.kind == SourceKind::ThirdParty {
        attention.insert(Attention::ThirdParty);
    }
    if entry.is_some_and(|e| stands_elsewhere(e, entries, &evidence)) {
        attention.insert(Attention::OtherPosition);
    }
    Ok(Fact {
        id: String::new(),
        entry: entry.map(|e| e.id.clone()),
        kind: draft.kind,
        statement,
        lang: source.lang,
        level: draft.level,
        polarity: draft.polarity,
        tech,
        metrics: draft.metrics.clone(),
        evidence,
        attention,
        settled: BTreeSet::new(),
        decision: Decision::default(),
    })
}

/// The words that a statement may rely on.
struct Around {
    /// The sentences of the source; for a correction, also the sentences that it corrects.
    full: String,
    /// The question that the source answers. It can lend a name to a "yes", never a figure or a responsibility.
    question: String,
}

impl Around {
    fn of(career: &Career, source: &Source, context: &str) -> Self {
        let corrected = career.corrected(source).map(|f| f.evidence.context.as_str());
        let question = source.question.as_deref().and_then(|id| career.questions.iter().find(|q| q.id == id));
        Self {
            full: std::iter::once(context).chain(corrected).collect::<Vec<_>>().join("\n"),
            question: question.map(|q| q.text.clone()).unwrap_or_default(),
        }
    }
}

/// Figures, names, technologies and degrees of skill that the statement adds to its evidence. Returns whether
/// some name is only in the question.
fn supported(
    statement: &str,
    words: &Around,
    entry: Option<&Entry>,
    lang: Lang,
    path: &str,
    issues: &mut Vec<Issue>,
) -> bool {
    let context = &words.full;
    let years: Vec<i16> = entry.map(|e| years_of(e.start, e.end)).unwrap_or_default();
    let known = guard::figures(context, lang);
    for (figure, _) in guard::unsupported_figures(&guard::figures(statement, lang), &known) {
        if figure.is_year() && years.iter().any(|y| y.to_string() == figure.value.to_string()) {
            continue;
        }
        issues.push(Issue::new(
            "number_not_in_quote",
            path,
            format!(
                "{:?} is not in the source sentence with the same meaning",
                &statement[figure.span.clone()]
            ),
        ));
    }
    let around = [
        Some(context),
        entry.map(|e| &e.title),
        entry.and_then(|e| e.org.as_ref()),
        entry.and_then(|e| e.location.as_ref()),
    ]
    .into_iter()
    .flatten()
    .map(String::as_str)
    .collect::<Vec<_>>()
    .join("\n");
    let names = |text: &str| -> BTreeSet<String> {
        terms::dictionary().find(text).into_iter().map(|t| t.canonical).collect()
    };
    let (known, asked) = (names(&around), names(&words.question));
    let mut from_question = false;
    let mut covered = Vec::new();
    for term in terms::dictionary().find(statement) {
        if !known.contains(&term.canonical) {
            if asked.contains(&term.canonical) {
                from_question = true;
            } else {
                issues.push(Issue::new(
                    "name_not_in_quote",
                    path,
                    format!("{:?} is not in the source sentence", &statement[term.span.clone()]),
                ));
            }
        }
        covered.push(statement[term.span].to_string());
    }
    for name in terms::proper_names(statement) {
        if covered.iter().any(|c| c.contains(&name)) || contains_name(&around, &name) {
            continue;
        }
        if contains_words(&words.question, &name) {
            from_question = true;
        } else {
            issues.push(Issue::new(
                "name_not_in_quote",
                path,
                format!("{name:?} is not in the source sentence"),
            ));
        }
    }
    let known = wording::proficiency(context);
    for word in wording::proficiency(statement) {
        if !known.contains(&word) {
            issues.push(Issue::new("degree_not_in_quote", path, format!("the source does not say {word:?}")));
        }
    }
    from_question
}

/// What a statement may not carry besides invented figures and names.
fn check_marks(statement: &str, words: &Around, entry: Option<&Entry>, path: &str, issues: &mut Vec<Issue>) {
    let path = format!("{path}.statement");
    let around = format!("{}\n{}", words.full, entry.map(|e| e.title.as_str()).unwrap_or_default());
    let known = guard::credentials(&around);
    let certificate = entry.is_some_and(|e| e.kind == EntryKind::Certification);
    for kind in guard::credentials(statement) {
        if !known.contains(&kind) && !(certificate && kind == "certification") {
            issues.push(Issue::new("credential_not_in_quote", &path, format!("the source names no {kind}")));
        }
    }
    if let Some(word) = guard::look_alike(statement, &around) {
        issues.push(Issue::new(
            "look_alike_characters",
            &path,
            format!("{word:?} is written with look-alike characters: type it again"),
        ));
    }
}

/// True when an approved fact of the person denies what this statement claims.
fn denied(career: &Career, statement: &str, tech: &[String], entry: Option<&Entry>, lang: Lang) -> bool {
    career.facts.iter().filter(|f| f.polarity == Polarity::Negated && f.approved()).any(|f| {
        let here = f.entry.is_none() || f.entry.as_deref() == entry.map(|e| e.id.as_str());
        here && (f.tech.iter().any(|t| tech.contains(t))
            || (f.lang == lang && guard::same_claim(statement, &f.statement, lang)))
    })
}

/// Ask again about a fact that was refused or replaced, or about a job: the person said that their no was wrong.
/// Returns what is asked again with it.
///
/// A fact cannot be printed while its job is refused, so the job is asked too. The facts that went with the job come
/// back as they were, because nobody spoke of them: their refusal holds the hash of the job.
pub(crate) fn reopen(career: &mut Career, id: &str) -> Vec<String> {
    let mut with = Vec::new();
    let job = career.fact(id).map_or(Some(id), |f| f.entry.as_deref()).map(str::to_string);
    let refused = |e: &&mut Entry| Some(&e.id) == job.as_ref() && e.decision.status == Status::Rejected;
    if let Some(entry) = career.entries.iter_mut().find(refused) {
        let no = std::mem::take(&mut entry.decision).approval;
        entry.attention.insert(Attention::Refused);
        with.push(entry.id.clone());
        let with_it = |other: &Option<Approval>| match (&no, other) {
            (Some(job), Some(fact)) => job.hash == fact.hash,
            _ => false,
        };
        for fact in career.facts.iter_mut().filter(|f| f.entry == job) {
            if fact.decision.status == Status::Rejected && with_it(&fact.decision.approval) {
                fact.decision = Decision::default();
                with.push(fact.id.clone());
            }
        }
    }
    let denied = career.fact(id).is_some_and(|f| !denials(career, f).is_empty());
    let gone = |f: &&mut Fact| f.id == id && f.decision.status != Status::Proposed;
    if let Some(fact) = career.facts.iter_mut().find(gone) {
        fact.attention.insert(Attention::Refused);
        fact.attention.remove(&Attention::Denied);
        fact.attention.extend(denied.then_some(Attention::Denied));
        fact.decision = Decision::default();
    }
    with.retain(|other| other != id);
    with
}

/// The refused facts that an approved denial speaks of. When that denial goes away they lose the reason of their no.
pub(crate) fn denied_by(career: &Career, denial: &str) -> Vec<String> {
    let refused = career.facts.iter().filter(|f| f.decision.status == Status::Rejected);
    refused.filter(|f| denials(career, f).iter().any(|id| id == denial)).map(|f| f.id.clone()).collect()
}

/// Ask again about facts whose denial went away. One whose job is refused stays where it is.
pub(crate) fn reopen_denied(career: &mut Career, mut denied: Vec<String>) -> Vec<String> {
    let status = |id: &str| career.entry(id).map(|e| e.decision.status);
    denied.retain(|id| {
        let refused = career.fact(id).filter(|f| f.decision.status == Status::Rejected);
        refused.is_some_and(|f| f.entry.as_deref().and_then(status) != Some(Status::Rejected))
    });
    for id in &denied {
        reopen(career, id);
    }
    denied
}

/// Approved denials that seem to speak of this fact. Wider than `denied`, because here a mistake is a question:
/// "Mai fatto accessi venosi ecoguidati" puts "Uso dell'ecografo per accessi venosi" in doubt.
pub fn denials(career: &Career, fact: &Fact) -> Vec<String> {
    let near = |no: &Fact| {
        no.tech.iter().any(|t| fact.tech.contains(t))
            || no.lang == fact.lang
                && curricle_text::stems::new_words(&fact.statement, &[&no.statement], fact.lang).1 <= 0.6
    };
    career
        .facts
        .iter()
        .filter(|no| no.polarity == Polarity::Negated && no.approved() && fact.polarity == Polarity::Affirmed)
        .filter(|no| no.entry.is_none() || no.entry == fact.entry)
        .filter(|no| near(no))
        .map(|no| no.id.clone())
        .collect()
}

/// A refused fact that this one says again in other words, from the same passage.
pub fn refused_before<'a>(career: &'a Career, fact: &Fact) -> Option<&'a Fact> {
    career.facts.iter().find(|f| {
        f.decision.status == Status::Rejected
            // "I never did that" was wrong: the work itself was not refused.
            && f.polarity == fact.polarity
            && f.entry == fact.entry
            && f.evidence.text == fact.evidence.text
            && f.evidence.start < fact.evidence.end
            && fact.evidence.start < f.evidence.end
            && guard::same_claim(&fact.statement, &f.statement, fact.lang)
    })
}

fn years_of(start: Option<YearMonth>, end: Option<End>) -> Vec<i16> {
    let end = match end {
        Some(End::On(date)) => Some(date.year),
        _ => None,
    };
    start.map(|s| s.year).into_iter().chain(end).collect()
}

fn check_tech(items: &[String], words: &Around, path: &str, issues: &mut Vec<Issue>) -> (Vec<String>, bool) {
    let dictionary = terms::dictionary();
    let holds = |text: &str, item: &str| match dictionary.canonical(item) {
        Some(name) => dictionary.find(text).iter().any(|t| t.canonical == name),
        None => contains_words(text, item),
    };
    let mut out = Vec::new();
    let mut from_question = false;
    for (i, item) in items.iter().enumerate() {
        if !holds(&words.full, item) {
            if holds(&words.question, item) {
                from_question = true;
            } else {
                issues.push(Issue::new(
                    "tech_not_in_quote",
                    format!("{path}.tech[{i}]"),
                    format!(
                        "{item:?} is not in the source sentence, or stands beside a denial or a wish: in that case name in the statement what was really used"
                    ),
                ));
                continue;
            }
        }
        let name = dictionary.canonical(item).map_or_else(|| clean(item), str::to_string);
        if !out.contains(&name) {
            out.push(name);
        }
    }
    (out, from_question)
}

fn check_metrics(metrics: &[Metric], context: &str, lang: Lang, path: &str, issues: &mut Vec<Issue>) {
    let known = numbers::figures(context, lang);
    let said = |value: &str, unit: Unit| match unit {
        Unit::None => format!("{value} without a unit"),
        unit => format!("{value} {unit:?}").to_lowercase(),
    };
    for (i, metric) in metrics.iter().enumerate() {
        let ok = decimal(&metric.value).is_some_and(|value| {
            known.iter().any(|k| {
                // Durations are stored in months; an agent may write "2 years" as value 2 with unit months.
                k.value == value
                    && (k.unit == metric.unit || (metric.unit == Unit::None && k.unit == Unit::None))
            })
        });
        if !ok {
            issues.push(Issue::new(
                "metric_not_in_quote",
                format!("{path}.metrics[{i}]"),
                format!(
                    "{} is not in the source sentence. Figures there: {}",
                    said(&metric.value, metric.unit),
                    known.iter().map(|k| said(&k.value.to_string(), k.unit)).collect::<Vec<_>>().join(", ")
                ),
            ));
        }
    }
}

/// A plain decimal such as `1200000` or `99.95`.
fn decimal(text: &str) -> Option<Decimal> {
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    let digits = format!("{whole}{fraction}");
    (!digits.is_empty() && digits.len() < 30 && digits.bytes().all(|b| b.is_ascii_digit()))
        .then(|| digits.parse().ok())
        .flatten()
        .map(|mantissa| Decimal::new(mantissa, -i32::try_from(fraction.len()).unwrap_or(0)))
}

/// True when another position's heading stands between this position's heading and the quote.
fn stands_elsewhere(entry: &Entry, entries: &[Entry], evidence: &Evidence) -> bool {
    let nearest = entries
        .iter()
        .flat_map(|e| e.evidence.iter().map(move |q| (e, q)))
        .filter(|(_, q)| q.text == evidence.text && q.start <= evidence.start)
        .max_by_key(|(_, q)| q.start);
    nearest.is_some_and(|(e, _)| e.id != entry.id)
}

/// A fact that says the same thing, if the ledger has one.
pub fn twin<'a>(career: &'a Career, fact: &Fact) -> Option<&'a Fact> {
    let wanted = normalize::skeleton(&fact.statement).to_lowercase();
    career
        .facts
        .iter()
        .find(|f| f.entry == fact.entry && normalize::skeleton(&f.statement).to_lowercase() == wanted)
}

/// Problems in the stored ledger itself: broken references, changed texts, approvals that no longer match.
pub fn integrity(career: &Career, texts: &Texts) -> Vec<Issue> {
    let mut issues = Vec::new();
    let mut check = |owner: &str, evidence: &Evidence| {
        let text = texts.get(&evidence.text);
        if career.source(&evidence.source).is_none() {
            issues.push(Issue::new(
                "broken_reference",
                owner,
                format!("source {} no longer exists", evidence.source),
            ));
        } else if text.get(evidence.start..evidence.end) != Some(evidence.quote.as_str()) {
            issues.push(Issue::new(
                "evidence_changed",
                owner,
                "the quoted passage is no longer at its place in the source",
            ));
        }
    };
    for entry in &career.entries {
        entry.evidence.iter().for_each(|e| check(&entry.id, e));
    }
    for fact in &career.facts {
        check(&fact.id, &fact.evidence);
    }
    for entry in career.entries.iter().filter(|e| e.decision.status == Status::Approved && !e.approved()) {
        issues.push(Issue::new("approval_void", &entry.id, "the entry changed after its approval"));
    }
    for fact in &career.facts {
        if fact.decision.status == Status::Approved && !fact.approved() {
            issues.push(Issue::new("approval_void", &fact.id, "the fact changed after its approval"));
        }
        if let Some(entry) = &fact.entry
            && career.entry(entry).is_none()
        {
            issues.push(Issue::new("broken_reference", &fact.id, format!("entry {entry} no longer exists")));
        }
    }
    issues
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::document::Format;
    use crate::model::{Channel, sha256};

    pub(crate) const CV: &str = "Giulia Esempio\n\nSviluppatrice Senior, Fabbrica Demo S.r.l., Milano\ngen 2021 – oggi\n- Ho guidato un gruppo di 5 persone nella migrazione a Kubernetes\n- Ridotto i costi cloud del 30% (120.000 € l'anno)\n- Ho dato una mano al reparto vendite con i report in SQL\n- Non ho gestito il budget\n\nSviluppatrice, Studio Prova, Torino\nmar 2018 – dic 2020\n- Sviluppato API REST in Python e PostgreSQL\n\nLingue: Italiano madrelingua, Inglese C1\n";

    pub(crate) fn career(text: &str, kind: SourceKind) -> (Career, Texts) {
        let mut career = Career::new(Lang::It);
        let hash = sha256(text.as_bytes());
        let id = career.new_id("s");
        career.sources.push(Source {
            id,
            kind,
            name: "cv.md".into(),
            format: Format::Markdown,
            channel: Channel::File,
            original: hash.clone(),
            text: hash.clone(),
            added: "2026-01-01T00:00:00Z".into(),
            lang: Lang::It,
            extracted: false,
            notes: vec![],
            question: None,
            corrects: None,
        });
        (career, Texts([(hash, text.to_string())].into()))
    }

    fn entry_draft(title: &str, quote: &str, start: &str) -> EntryDraft {
        EntryDraft {
            key: "A".into(),
            same_as: None,
            kind: EntryKind::Employment,
            title: title.into(),
            org: None,
            location: None,
            start: Some(YearMonth::try_from(start.to_string()).unwrap()),
            end: None,
            source: "s1".into(),
            quotes: vec![quote.into()],
        }
    }

    pub(crate) fn fact_draft(statement: &str, quote: &str, level: Level) -> FactDraft {
        FactDraft {
            entry: None,
            kind: FactKind::Work,
            statement: statement.into(),
            level,
            polarity: Polarity::Affirmed,
            tech: vec![],
            metrics: vec![],
            source: "s1".into(),
            quote: quote.into(),
        }
    }

    fn codes(result: Result<Fact, Vec<Issue>>) -> Vec<String> {
        result.err().unwrap_or_default().into_iter().map(|i| i.code).collect()
    }

    fn check(draft: &FactDraft) -> Result<Fact, Vec<Issue>> {
        let (career, texts) = career(CV, SourceKind::Own);
        check_fact(&career, &texts, draft, None, &[], "facts[0]")
    }

    #[test]
    fn quotes_survive_line_breaks_and_typography() {
        let text = "Ha detto: «l’azienda è\ncresciuta» – molto.";
        let span = locate(text, "\"l'azienda è cresciuta\" - molto", 0).unwrap();
        assert_eq!(&text[span], "«l’azienda è\ncresciuta» – molto");
        assert!(locate(text, "l'azienda è calata", 0).is_none());
        assert!(locate(text, "   ", 0).is_none());
    }

    #[test]
    fn a_supported_fact_is_accepted() {
        let mut draft = fact_draft(
            "Ha guidato 5 persone nella migrazione a Kubernetes",
            "guidato un gruppo di 5 persone nella migrazione a Kubernetes",
            Level::Led,
        );
        draft.tech = vec!["k8s".into()];
        draft.metrics = vec![Metric { value: "5".into(), unit: Unit::None, object: "persone".into() }];
        let fact = check(&draft).unwrap();
        assert_eq!(fact.tech, ["Kubernetes"]);
        assert!(fact.attention.is_empty());
        assert!(
            fact.evidence.context.starts_with("Ho guidato") || fact.evidence.context.contains("Ho guidato")
        );
    }

    #[test]
    fn help_given_to_people_is_said_at_the_level_that_the_person_chooses() {
        let (career, texts) = career("Demo Ward\n- Aiutato gli ospiti a vestirsi\n", SourceKind::Own);
        let found = |statement: &str, level| {
            let draft = fact_draft(statement, "Aiutato gli ospiti a vestirsi", level);
            codes(check_fact(&career, &texts, &draft, None, &[], "facts[0]"))
        };
        for level in [Level::Contributed, Level::Executed] {
            assert_eq!(found("Aiutato gli ospiti a vestirsi", level), [""; 0]);
        }
        assert_eq!(found("Vestito gli ospiti", Level::Contributed), ["statement_above_level"]);
    }

    #[test]
    fn invented_details_are_refused() {
        let quote = "Ridotto i costi cloud del 30%";
        for (statement, code) in [
            ("Ridotto i costi cloud del 45%", "number_not_in_quote"),
            ("Ridotto i costi cloud del 30% su AWS", "name_not_in_quote"),
            ("Ridotto i costi cloud del 30% per Contoso", "name_not_in_quote"),
            ("Guidato la riduzione del 30% dei costi cloud", "statement_above_level"),
            ("Esperto di costi cloud, ridotti del 30%", "degree_not_in_quote"),
        ] {
            let found = codes(check(&fact_draft(statement, quote, Level::Executed)));
            assert!(found.contains(&code.to_string()), "{statement}: {found:?}");
        }
        assert_eq!(
            codes(check(&fact_draft("Ridotto i costi", "Ridotto i costi del personale", Level::Executed))),
            ["quote_not_found"]
        );
    }

    #[test]
    fn a_second_correction_still_rests_on_the_first_words() {
        let quote = "guidato un gruppo di 5 persone nella migrazione a Kubernetes";
        let (mut career, mut texts) = career(CV, SourceKind::Own);
        let mut last =
            check_fact(&career, &texts, &fact_draft("Guidato 5 persone", quote, Level::Led), None, &[], "f")
                .unwrap();
        for (n, words) in ["erano 6 persone", "no, 7"].into_iter().enumerate() {
            last.id = format!("f{}", n + 1);
            let mut answer = career.sources[0].clone();
            (answer.id, answer.kind) = (format!("s{}", n + 2), SourceKind::Answer);
            (answer.text, answer.corrects) = (words.into(), Some(last.id.clone()));
            career.facts.push(last);
            career.sources.push(answer);
            texts.0.insert(words.into(), words.into());
            let number = words.chars().find(char::is_ascii_digit).unwrap();
            let statement = format!("Guidato {number} persone nella migrazione a Kubernetes");
            let mut draft = fact_draft(&statement, words, Level::Led);
            draft.source = format!("s{}", n + 2);
            last = check_fact(&career, &texts, &draft, None, &[], "f").unwrap();
        }
        assert_eq!(last.statement, "Guidato 7 persone nella migrazione a Kubernetes");
    }

    #[test]
    fn helping_cannot_become_leading() {
        let found = codes(check(&fact_draft("Report in SQL per le vendite", "report in SQL", Level::Led)));
        assert!(found.contains(&"level_too_high".to_string()), "{found:?}");
    }

    #[test]
    fn a_denial_left_out_of_the_quote_is_brought_back() {
        let fact = check(&fact_draft("Gestito il budget", "gestito il budget", Level::Executed)).unwrap();
        assert!(fact.evidence.context.contains("Non ho gestito"));
        assert!(fact.attention.contains(&Attention::Negation));
    }

    #[test]
    fn writing_samples_and_postings_prove_nothing() {
        let (sample, texts) = career(CV, SourceKind::Voice);
        let draft = fact_draft("Ridotto i costi", "Ridotto i costi", Level::Executed);
        assert_eq!(codes(check_fact(&sample, &texts, &draft, None, &[], "f")), ["source_proves_nothing"]);

        let (mut own, texts) = career(CV, SourceKind::Own);
        own.applications.push(crate::testing::application(&own.sources[0].text));
        let draft = fact_draft(
            "Guidato 5 persone nella migrazione",
            "Ho guidato un gruppo di 5 persone nella migrazione a Kubernetes",
            Level::Led,
        );
        assert!(
            codes(check_fact(&own, &texts, &draft, None, &[], "f"))
                .contains(&"quote_from_posting".to_string())
        );
    }

    #[test]
    fn entries_need_their_words_and_dates() {
        let (career, texts) = career(CV, SourceKind::Own);
        let quote = "Sviluppatrice Senior, Fabbrica Demo S.r.l., Milano gen 2021 – oggi";
        let mut draft = entry_draft("Sviluppatrice Senior", quote, "2021-01");
        draft.org = Some("Fabbrica Demo S.r.l.".into());
        draft.end = Some(End::Present);
        assert!(check_entry(&career, &texts, &draft, None, "entries[0]").is_ok());
        let raised = entry_draft("Responsabile Sviluppo", quote, "2021-01");
        assert_eq!(check_entry(&career, &texts, &raised, None, "e").unwrap_err()[0].code, "not_in_quote");
        let earlier = entry_draft("Sviluppatrice Senior", quote, "2019-01");
        assert_eq!(
            check_entry(&career, &texts, &earlier, None, "e").unwrap_err()[0].code,
            "date_not_in_quote"
        );
    }

    #[test]
    fn a_fact_under_another_heading_asks_for_a_person() {
        let (career, texts) = career(CV, SourceKind::Own);
        let mut first = check_entry(
            &career,
            &texts,
            &entry_draft(
                "Sviluppatrice Senior",
                "Sviluppatrice Senior, Fabbrica Demo S.r.l., Milano gen 2021",
                "2021-01",
            ),
            None,
            "e",
        )
        .unwrap();
        first.id = "e1".into();
        let mut second = check_entry(
            &career,
            &texts,
            &entry_draft("Sviluppatrice", "Sviluppatrice, Studio Prova, Torino mar 2018", "2018-03"),
            None,
            "e",
        )
        .unwrap();
        second.id = "e2".into();
        let entries = [first.clone(), second.clone()];
        let draft =
            fact_draft("Sviluppato API REST in Python", "Sviluppato API REST in Python", Level::Executed);
        let right = check_fact(&career, &texts, &draft, Some(&second), &entries, "f").unwrap();
        assert!(right.attention.is_empty());
        let wrong = check_fact(&career, &texts, &draft, Some(&first), &entries, "f").unwrap();
        assert!(wrong.attention.contains(&Attention::OtherPosition));
    }

    #[test]
    fn integrity_finds_a_changed_source_and_a_changed_fact() {
        let (mut career, mut texts) = career(CV, SourceKind::Own);
        let mut fact = check_fact(
            &career,
            &texts,
            &fact_draft("Ridotto i costi", "Ridotto i costi", Level::Executed),
            None,
            &[],
            "f",
        )
        .unwrap();
        fact.id = "f1".into();
        fact.decision = crate::testing::approved(&fact.hash());
        career.facts.push(fact);
        assert!(integrity(&career, &texts).is_empty());
        career.facts[0].statement = "Ridotto i costi del 90%".into();
        assert_eq!(integrity(&career, &texts)[0].code, "approval_void");
        for text in texts.0.values_mut() {
            *text = text.replace("Ridotto", "Aumentato");
        }
        assert_eq!(integrity(&career, &texts)[0].code, "evidence_changed");
    }
}
