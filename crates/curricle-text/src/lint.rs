//! Editorial rules for resume prose in English and Italian.
//!
//! A rule never decides whether a claim is true. It points at wording that a reader is likely to distrust.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;
use rust_stemmers::{Algorithm, Stemmer};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::chars::{self, Action, CharClass};
use crate::{Lang, sentence, terms};

/// Where a passage stands in the resume.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Headline,
    Summary,
    Bullet,
    Skill,
    Other,
}

/// A piece of prose to check.
#[derive(Debug, Clone, Copy)]
pub struct Passage<'a> {
    /// Identifier that findings refer to.
    pub id: &'a str,
    pub role: Role,
    /// Passages of the same position share a group.
    pub group: &'a str,
    pub text: &'a str,
}

/// What the person asked for.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, default)]
pub struct Config {
    /// Rules switched off by identifier.
    pub disabled: BTreeSet<String>,
    /// Words and phrases that the person never wants to see. A match is an error.
    pub forbidden: Vec<String>,
    /// Phrases that the person uses on purpose; no rule reports them.
    pub allowed: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// Worth a look; never sent back to the writer by itself.
    Note,
    /// Sent back to the writer once.
    Warning,
    /// The text cannot be accepted as it is.
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Finding {
    pub rule: String,
    pub severity: Severity,
    /// The passages concerned.
    pub passages: Vec<String>,
    /// The words that triggered the rule.
    pub excerpt: String,
    /// What to do about it, in one sentence.
    pub hint: String,
}

/// One entry of the catalogue, as written in `rules/*.toml`.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    /// Stable identifier, shared by the English and Italian forms of a rule.
    pub id: String,
    /// `None` for a rule that applies to both languages.
    #[serde(default)]
    pub lang: Option<Lang>,
    pub name: String,
    pub why: String,
    pub hint: String,
    pub category: String,
    pub severity: Severity,
    pub roles: Vec<Role>,
    pub detection: Detection,
    /// Passages that the rule must report.
    pub examples: Vec<Example>,
    /// Passages that it must leave alone.
    pub counterexamples: Vec<Example>,
    pub false_positive: String,
    /// Claim identifier in `docs/research/sources.json`, or `editorial` for our own judgement.
    pub source: String,
    /// Meaning depends on the detector: a count, a number of words or a percentage.
    #[serde(default)]
    pub threshold: Option<usize>,
}

/// How a rule finds its matches.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Detection {
    /// Regular expressions, matched without regard to case or to the form of apostrophes.
    Phrase {
        patterns: Vec<String>,
        /// Matches inside one of these are technical uses.
        #[serde(default)]
        except: Vec<String>,
        /// Only at the start of the passage.
        #[serde(default)]
        start: bool,
        /// The patterns carry their own word boundaries, as punctuation needs.
        #[serde(default)]
        raw: bool,
        /// A figure later in the sentence, or inside the match, supports the wording.
        #[serde(default)]
        unless_digit: bool,
    },
    Code {
        detector: Detector,
        /// Word list that the detector reads; its meaning depends on the detector.
        #[serde(default)]
        words: Vec<String>,
    },
}

/// Checks that need more than a pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Detector {
    Forbidden,
    HiddenCharacter,
    AdjectivePile,
    RepeatedOpening,
    ThreePartList,
    FirstPerson,
    TenseMix,
    NearDuplicate,
    KeywordStuffing,
    LongBullet,
    LongSentence,
    Fragment,
    Acronym,
    Parentheses,
    MixedQuotes,
    BulletPunctuation,
    BulletCapital,
}

/// A passage, or several passages of one resume, that shows what a rule does.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Example {
    One(String),
    Resume {
        text: Vec<String>,
        /// Position of each passage; all the same when empty.
        #[serde(default)]
        groups: Vec<String>,
        #[serde(default)]
        lang: Option<Lang>,
        #[serde(default)]
        forbidden: Vec<String>,
    },
}

#[derive(Debug, Deserialize)]
struct RuleFile {
    rule: Vec<Rule>,
}

/// The catalogue: rules for both languages first, then English, then Italian.
pub fn rules() -> &'static [Rule] {
    static RULES: LazyLock<Vec<Rule>> = LazyLock::new(|| {
        let files = [
            (None, include_str!("../rules/common.toml")),
            (Some(Lang::En), include_str!("../rules/en.toml")),
            (Some(Lang::It), include_str!("../rules/it.toml")),
        ];
        let mut out = Vec::new();
        for (lang, source) in files {
            #[allow(
                clippy::expect_used,
                reason = "the embedded rules are parsed by the tests of this module"
            )]
            let file: RuleFile = toml::from_str(source).expect("embedded rules");
            out.extend(file.rule.into_iter().map(|rule| Rule { lang, ..rule }));
        }
        out
    });
    &RULES
}

/// A rule with its patterns ready.
struct Compiled {
    rule: &'static Rule,
    patterns: Vec<Regex>,
    except: Vec<Regex>,
}

static COMPILED: LazyLock<Vec<Compiled>> = LazyLock::new(|| {
    rules()
        .iter()
        .map(|rule| {
            let (patterns, except) = match &rule.detection {
                Detection::Phrase { patterns, except, start, raw, .. } => (
                    patterns.iter().map(|p| compile(p, *start, *raw)).collect(),
                    except.iter().map(|p| compile(p, false, false)).collect(),
                ),
                Detection::Code { .. } => (Vec::new(), Vec::new()),
            };
            Compiled { rule, patterns, except }
        })
        .collect()
});

const APOSTROPHES: &str = "'\u{2019}\u{2018}\u{02BC}";

/// Turn a rule pattern into a regex: spaces match any white space, apostrophes match every form.
fn widen(pattern: &str) -> String {
    let mut out = String::new();
    let (mut class, mut escaped) = (false, false);
    for c in pattern.chars() {
        match c {
            _ if escaped => out.push(c),
            '[' => {
                class = true;
                out.push(c);
            }
            ']' => {
                class = false;
                out.push(c);
            }
            ' ' if !class => out.push_str(r"\s+"),
            '\'' | '\u{2019}' if class => out.push_str(APOSTROPHES),
            '\'' | '\u{2019}' => out.push_str(&format!("[{APOSTROPHES}]")),
            _ => out.push(c),
        }
        escaped = !escaped && c == '\\';
    }
    out
}

#[allow(clippy::expect_used, reason = "the patterns are constants covered by the tests of this module")]
fn rx(pattern: &str) -> Regex {
    Regex::new(pattern).expect("constant pattern")
}

fn compile(pattern: &str, start: bool, raw: bool) -> Regex {
    let body = widen(pattern);
    // `\W*` lets an anchored pattern skip a list marker.
    let anchor = if start { r"^\W*?" } else { "" };
    // Half boundaries only look outwards, so a pattern may start or end with punctuation.
    let body = if raw { format!("(?:{body})") } else { format!(r"\b{{start-half}}(?:{body})\b{{end-half}}") };
    rx(&format!("(?iu){anchor}(?P<m>{body})"))
}

/// The non-empty matches of a compiled rule pattern.
fn matches<'a>(pattern: &'a Regex, text: &'a str) -> impl Iterator<Item = Range<usize>> + 'a {
    pattern.captures_iter(text).filter_map(|c| c.name("m").map(|m| m.range())).filter(|span| !span.is_empty())
}

/// Byte ranges of the given phrases in a text, on word boundaries.
fn phrase_spans(phrases: &[Regex], text: &str) -> Vec<Range<usize>> {
    phrases.iter().flat_map(|p| matches(p, text)).collect()
}

/// A person's phrase taken literally.
fn literal(phrase: &str) -> Option<Regex> {
    let phrase = phrase.trim();
    if phrase.is_empty() {
        return None;
    }
    let words: Vec<String> = phrase.split_whitespace().map(regex::escape).collect();
    let body = words.join(" ");
    let start = if phrase.starts_with(char::is_alphanumeric) { r"\b{start-half}" } else { "" };
    let end = if phrase.ends_with(char::is_alphanumeric) { r"\b{end-half}" } else { "" };
    Regex::new(&format!("(?iu)(?P<m>{start}{}{end})", widen(&body))).ok()
}

fn within(spans: &[Range<usize>], span: &Range<usize>) -> bool {
    spans.iter().any(|s| s.start <= span.start && span.end <= s.end)
}

pub(crate) struct Word<'a> {
    pub(crate) at: usize,
    pub(crate) text: &'a str,
    /// Lower case, with a plain apostrophe.
    pub(crate) low: String,
}

impl Word<'_> {
    fn span(&self) -> Range<usize> {
        self.at..self.at + self.text.len()
    }
}

/// Words with their positions; inner apostrophes and hyphens do not split them.
pub(crate) fn words(text: &str) -> Vec<Word<'_>> {
    static WORD: LazyLock<Regex> =
        LazyLock::new(|| rx(r"[\p{L}\p{M}\p{N}]+(?:['\u{2019}\-][\p{L}\p{M}\p{N}]+)*"));
    WORD.find_iter(text)
        .map(|m| Word {
            at: m.start(),
            text: m.as_str(),
            low: m.as_str().to_lowercase().replace('\u{2019}', "'"),
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tense {
    Past,
    Present,
    /// Gerunds, infinitives and forms that are both past and present.
    Other,
}

/// A form of one of the verbs in `rules/verbs.toml`.
#[derive(Debug)]
pub(crate) struct Verb {
    pub(crate) base: String,
    pub(crate) tense: Tense,
}

#[derive(Debug, Deserialize)]
struct VerbFile {
    en: Vec<Vec<String>>,
    it: Vec<Vec<String>>,
}

static VERBS: LazyLock<[HashMap<String, Verb>; 2]> = LazyLock::new(|| {
    #[allow(clippy::expect_used, reason = "the embedded verb list is parsed by the tests of this module")]
    let file: VerbFile = toml::from_str(include_str!("../rules/verbs.toml")).expect("embedded verbs");
    [english_forms(&file.en), italian_forms(&file.it)]
});

/// Every known verb form of a language.
pub(crate) fn verbs(lang: Lang) -> &'static HashMap<String, Verb> {
    &VERBS[usize::from(lang == Lang::It)]
}

fn add(map: &mut HashMap<String, Verb>, form: String, base: &str, tense: Tense) {
    map.entry(form)
        .and_modify(|v| {
            if v.tense != tense {
                v.tense = Tense::Other;
            }
        })
        .or_insert_with(|| Verb { base: base.to_string(), tense });
}

pub(crate) fn english_forms(list: &[Vec<String>]) -> HashMap<String, Verb> {
    let mut map = HashMap::new();
    for entry in list {
        let Some((base, extra)) = entry.split_first() else { continue };
        let stem = base.strip_suffix('e').unwrap_or(base);
        let consonant_y = base.strip_suffix('y').filter(|s| !s.ends_with(['a', 'e', 'o', 'u']));
        let sibilant = base.ends_with("ch") || base.ends_with("sh") || base.ends_with(['s', 'x']);
        let third = match consonant_y {
            Some(s) => format!("{s}ies"),
            None if sibilant => format!("{base}es"),
            None => format!("{base}s"),
        };
        add(&mut map, base.clone(), base, Tense::Present);
        add(&mut map, third, base, Tense::Present);
        // Listed forms replace the derived past, so that "builded" is not a word.
        if extra.is_empty() {
            let past = consonant_y.map_or_else(|| format!("{stem}ed"), |s| format!("{s}ied"));
            add(&mut map, past, base, Tense::Past);
        }
        for form in extra {
            let tense = if form.ends_with("ing") { Tense::Other } else { Tense::Past };
            add(&mut map, form.clone(), base, tense);
        }
        add(&mut map, format!("{stem}ing"), base, Tense::Other);
    }
    map
}

pub(crate) fn italian_forms(list: &[Vec<String>]) -> HashMap<String, Verb> {
    let mut map = HashMap::new();
    for entry in list {
        let Some((base, extra)) = entry.split_first() else { continue };
        add(&mut map, base.clone(), base, Tense::Other);
        for form in extra {
            let participle = form.ends_with("to")
                || form.ends_with("ta")
                || form.ends_with("ti")
                || form.ends_with("so")
                || form.ends_with("tte");
            add(&mut map, form.clone(), base, if participle { Tense::Past } else { Tense::Present });
        }
        let (stem, present, participle, gerund): (&str, &[&str], &str, &str) =
            if let Some(s) = base.strip_suffix("are") {
                (s, &["o", "a", "iamo", "ano"], "at", "ando")
            } else if let Some(s) = base.strip_suffix("ire") {
                (s, &["o", "e", "isco", "isce", "iamo", "ono", "iscono"], "it", "endo")
            } else if let Some(s) = base.strip_suffix("ere") {
                (s, &["o", "e", "iamo", "ono"], "ut", "endo")
            } else {
                continue;
            };
        // Irregular verbs list their own forms; deriving more would invent words.
        let irregular = extra.iter().any(|f| !f.starts_with(stem));
        if !irregular {
            for ending in present {
                add(&mut map, format!("{stem}{ending}"), base, Tense::Present);
            }
            for ending in ["o", "a", "i", "e"] {
                add(&mut map, format!("{stem}{participle}{ending}"), base, Tense::Past);
            }
        }
        add(&mut map, format!("{stem}{gerund}"), base, Tense::Other);
    }
    map
}

const STOPWORDS: &[&str] = &[
    "a", "an", "and", "the", "of", "to", "in", "on", "at", "for", "with", "by", "from", "as", "is", "was",
    "are", "were", "be", "been", "i", "my", "we", "our", "their", "his", "her", "its", "that", "this",
    "these", "which", "who", "or", "not", "but", "all", "new", "into", "over", "per", "il", "lo", "la", "i",
    "gli", "le", "un", "uno", "una", "di", "del", "dello", "della", "dei", "degli", "delle", "da", "dal",
    "dalla", "dai", "nel", "nella", "nei", "nelle", "con", "su", "sul", "sulla", "sui", "tra", "fra", "che",
    "e", "ed", "o", "è", "al", "allo", "alla", "ai", "agli", "alle", "si", "non", "come", "più", "ho",
    "sono", "mi", "ci", "anche",
];

/// Stems of the words that carry meaning.
fn stems(text: &str, lang: Lang) -> Vec<(String, Range<usize>)> {
    let stemmer = stemmer(lang);
    words(text)
        .iter()
        .filter_map(|w| {
            // "l'ordine" carries its meaning after the article.
            let bare = w.low.rsplit('\'').find(|p| p.chars().count() > 1)?;
            (!STOPWORDS.contains(&bare)).then(|| (stemmer.stem(bare).into_owned(), w.span()))
        })
        .collect()
}

fn stemmer(lang: Lang) -> Stemmer {
    Stemmer::create(match lang {
        Lang::En => Algorithm::English,
        Lang::It => Algorithm::Italian,
    })
}

/// A place where a rule matched.
struct Hit {
    /// Index of the passage that holds the excerpt.
    at: usize,
    span: Range<usize>,
    others: Vec<usize>,
}

impl Hit {
    fn new(at: usize, span: Range<usize>) -> Self {
        Self { at, span, others: Vec::new() }
    }
}

/// What a detector sees: the passages whose role the rule covers.
struct Scope<'r, 'a> {
    passages: &'r [Passage<'a>],
    picked: Vec<usize>,
    lang: Lang,
    threshold: usize,
    words: &'r [String],
    config: &'r Config,
}

impl<'a> Scope<'_, 'a> {
    fn texts(&self) -> impl Iterator<Item = (usize, &'a str)> + '_ {
        self.picked.iter().map(|&i| (i, self.passages[i].text))
    }

    fn bullets(&self) -> impl Iterator<Item = (usize, &'a str)> + '_ {
        self.texts().filter(|(i, _)| self.passages[*i].role == Role::Bullet)
    }

    fn groups(&self) -> BTreeMap<&'a str, Vec<usize>> {
        let mut out: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for &i in &self.picked {
            out.entry(self.passages[i].group).or_default().push(i);
        }
        out
    }

    fn has_word(&self, word: &str) -> bool {
        self.words.iter().any(|w| w == word)
    }
}

/// Check the passages of one resume.
pub fn lint(passages: &[Passage<'_>], lang: Lang, config: &Config) -> Vec<Finding> {
    let allowed: Vec<Regex> = config.allowed.iter().filter_map(|p| literal(p)).collect();
    let allowed: Vec<Vec<Range<usize>>> = passages.iter().map(|p| phrase_spans(&allowed, p.text)).collect();
    let mut found: Vec<(usize, Finding)> = Vec::new();
    for compiled in COMPILED.iter() {
        let rule = compiled.rule;
        if rule.lang.is_some_and(|l| l != lang) || config.disabled.contains(&rule.id) {
            continue;
        }
        let picked = (0..passages.len()).filter(|&i| rule.roles.contains(&passages[i].role)).collect();
        let words = match &rule.detection {
            Detection::Code { words, .. } => words.as_slice(),
            Detection::Phrase { .. } => &[],
        };
        let scope = Scope { passages, picked, lang, threshold: rule.threshold.unwrap_or(0), words, config };
        let mut hits = match &rule.detection {
            Detection::Phrase { unless_digit, .. } => phrase(compiled, &scope, *unless_digit),
            Detection::Code { detector, .. } => detect(*detector, &scope),
        };
        hits.retain(|h| !within(&allowed[h.at], &h.span));
        hits.sort_by_key(|h| (h.at, h.span.start));
        hits.dedup_by_key(|h| h.at);
        for hit in hits {
            let mut ids = vec![passages[hit.at].id.to_string()];
            ids.extend(hit.others.iter().filter(|&&i| i != hit.at).map(|&i| passages[i].id.to_string()));
            let finding = Finding {
                rule: rule.id.clone(),
                severity: rule.severity,
                passages: ids,
                excerpt: passages[hit.at].text[hit.span].to_string(),
                hint: rule.hint.clone(),
            };
            found.push((hit.at, finding));
        }
    }
    found.sort_by_key(|(at, _)| *at);
    found.into_iter().map(|(_, f)| f).collect()
}

fn phrase(compiled: &Compiled, scope: &Scope<'_, '_>, unless_digit: bool) -> Vec<Hit> {
    let mut out = Vec::new();
    for (i, text) in scope.texts() {
        let except = phrase_spans(&compiled.except, text);
        let units = if unless_digit { sentence::units(text) } else { Vec::new() };
        let supported = |span: &Range<usize>| {
            let end = units.iter().find(|u| u.end > span.start).map_or(span.end, |u| u.end.max(span.end));
            unless_digit && text[span.start..end].chars().any(|c| c.is_ascii_digit())
        };
        let spans = compiled.patterns.iter().flat_map(|p| matches(p, text));
        out.extend(
            spans
                .filter(|s| !except.iter().any(|e| e.start < s.end && s.start < e.end) && !supported(s))
                .map(|s| Hit::new(i, s)),
        );
    }
    out
}

fn detect(detector: Detector, scope: &Scope<'_, '_>) -> Vec<Hit> {
    match detector {
        Detector::Forbidden => forbidden(scope),
        Detector::HiddenCharacter => hidden(scope),
        Detector::AdjectivePile => adjective_pile(scope),
        Detector::RepeatedOpening => repeated_opening(scope),
        Detector::ThreePartList => three_part_list(scope),
        Detector::FirstPerson => first_person(scope),
        Detector::TenseMix => tense_mix(scope),
        Detector::NearDuplicate => near_duplicate(scope),
        Detector::KeywordStuffing => keyword_stuffing(scope),
        Detector::LongBullet => long_bullet(scope),
        Detector::LongSentence => long_sentence(scope),
        Detector::Fragment => fragment(scope),
        Detector::Acronym => acronym(scope),
        Detector::Parentheses => parentheses(scope),
        Detector::MixedQuotes => mixed_quotes(scope),
        Detector::BulletPunctuation => bullet_punctuation(scope),
        Detector::BulletCapital => bullet_capital(scope),
    }
}

fn forbidden(scope: &Scope<'_, '_>) -> Vec<Hit> {
    let patterns: Vec<Regex> = scope.config.forbidden.iter().filter_map(|p| literal(p)).collect();
    scope
        .texts()
        .flat_map(|(i, text)| phrase_spans(&patterns, text).into_iter().map(move |s| Hit::new(i, s)))
        .collect()
}

/// The excerpt is the word around the character, because the character alone cannot be seen.
fn hidden(scope: &Scope<'_, '_>) -> Vec<Hit> {
    let mut out = Vec::new();
    for (i, text) in scope.texts() {
        let mut previous = None;
        let mut iter = text.char_indices().peekable();
        while let Some((at, c)) = iter.next() {
            let next = iter.peek().map(|x| x.1);
            let bad = chars::classify(c).is_some_and(|class| {
                !matches!(class, CharClass::LineSeparator)
                    && (chars::action(c, class, previous, next) == Action::Remove
                        || matches!(class, CharClass::Replacement))
            });
            // A carriage return is a line ending, not a hidden character.
            if bad && c != '\r' {
                let from = text[..at]
                    .rfind(char::is_whitespace)
                    .map_or(0, |p| p + text[p..].chars().next().map_or(1, char::len_utf8));
                let to = text[at..].find(char::is_whitespace).map_or(text.len(), |p| at + p);
                out.push(Hit::new(i, from..to.max(at + c.len_utf8())));
                break;
            }
            previous = Some(c);
        }
    }
    out
}

fn adjective_pile(scope: &Scope<'_, '_>) -> Vec<Hit> {
    let mut out = Vec::new();
    for (i, text) in scope.texts() {
        let mut run: Vec<Range<usize>> = Vec::new();
        for word in words(text) {
            if matches!(word.low.as_str(), "and" | "e" | "ed") {
                continue;
            }
            let joined = run.last().is_none_or(|last| {
                text[last.end..word.at]
                    .split_whitespace()
                    .all(|gap| matches!(gap, "," | "&" | "and" | "e" | "ed"))
            });
            if !joined || !scope.has_word(&word.low) {
                run.clear();
            }
            if scope.has_word(&word.low) {
                run.push(word.span());
                if run.len() >= scope.threshold {
                    out.push(Hit::new(i, run[0].start..word.span().end));
                    break;
                }
            }
        }
    }
    out
}

/// The word that names a bullet's action, after any auxiliary or pronoun.
fn opening(text: &str) -> Option<Word<'_>> {
    words(text)
        .into_iter()
        .find(|w| !matches!(w.low.as_str(), "i" | "we" | "ho" | "abbiamo" | "mi" | "sono" | "ci" | "siamo"))
}

/// Passage index, verb or stem, and the span of the word.
type Opening = (usize, String, Range<usize>);

fn repeated_opening(scope: &Scope<'_, '_>) -> Vec<Hit> {
    let stemmer = stemmer(scope.lang);
    let known = verbs(scope.lang);
    let openings: Vec<Opening> = scope
        .bullets()
        .filter_map(|(i, text)| {
            let word = opening(text)?;
            let key =
                known.get(&word.low).map_or_else(|| stemmer.stem(&word.low).into_owned(), |v| v.base.clone());
            (!STOPWORDS.contains(&word.low.as_str())).then(|| (i, key, word.span()))
        })
        .collect();
    let mut by_group: BTreeMap<(&str, &str), Vec<&Opening>> = BTreeMap::new();
    let mut overall: BTreeMap<&str, Vec<&Opening>> = BTreeMap::new();
    for entry in &openings {
        by_group.entry((scope.passages[entry.0].group, &entry.1)).or_default().push(entry);
        overall.entry(&entry.1).or_default().push(entry);
    }
    let same_group = by_group.values().filter(|v| v.len() >= scope.threshold);
    // Across positions it takes one more, and a quarter of all bullets.
    let across = overall.values().filter(|v| v.len() > scope.threshold && v.len() * 4 > openings.len());
    let mut reported: HashSet<&str> = HashSet::new();
    let mut out = Vec::new();
    for entries in same_group.chain(across) {
        if reported.insert(&entries[0].1) {
            out.push(Hit {
                at: entries[0].0,
                span: entries[0].2.clone(),
                others: entries.iter().map(|e| e.0).collect(),
            });
        }
    }
    out
}

/// The span of an `a, b and c` list, unless it looks like a list of names.
fn triplet(text: &str, lang: Lang) -> Option<Range<usize>> {
    static EN: LazyLock<Regex> = LazyLock::new(|| triplet_pattern("and|&"));
    static IT: LazyLock<Regex> = LazyLock::new(|| triplet_pattern("e|ed|&"));
    let pattern = if lang == Lang::It { &IT } else { &EN };
    pattern.captures_iter(text).find_map(|c| {
        let names =
            [2, 3].iter().all(|&n| c.get(n).is_some_and(|m| m.as_str().starts_with(char::is_uppercase)));
        (!names).then(|| c.get(0).map(|m| m.range())).flatten()
    })
}

fn triplet_pattern(and: &str) -> Regex {
    let item = r"[\p{L}\p{N}][\p{L}\p{N}'\u{2019}\-]*";
    rx(&format!(r"({item}), ({item}(?: {item}){{0,2}}?),? (?:{and}) ({item})"))
}

fn three_part_list(scope: &Scope<'_, '_>) -> Vec<Hit> {
    let lists: Vec<(usize, Range<usize>)> =
        scope.texts().filter_map(|(i, text)| triplet(text, scope.lang).map(|s| (i, s))).collect();
    match lists.first() {
        Some((at, span)) if lists.len() >= scope.threshold => {
            vec![Hit { at: *at, span: span.clone(), others: lists.iter().map(|l| l.0).collect() }]
        }
        _ => Vec::new(),
    }
}

/// The first pronoun of a passage, leaving out "Phase I" and "gruppo di lavoro".
fn pronoun(text: &str, scope: &Scope<'_, '_>) -> Option<Range<usize>> {
    let all = words(text);
    all.iter().enumerate().find_map(|(n, w)| {
        let numeral = w.text == "I"
            && n > 0
            && matches!(
                all[n - 1].low.as_str(),
                "phase" | "type" | "class" | "level" | "part" | "tier" | "grade"
            );
        (scope.has_word(&w.low) && !numeral && w.text != "US").then(|| w.span())
    })
}

/// Pronouns are reported only when most of the resume does without them.
fn first_person(scope: &Scope<'_, '_>) -> Vec<Hit> {
    let hits: Vec<Hit> =
        scope.texts().filter_map(|(i, text)| pronoun(text, scope).map(|s| Hit::new(i, s))).collect();
    if hits.len() * 2 >= scope.picked.len() { Vec::new() } else { hits }
}

fn tense_mix(scope: &Scope<'_, '_>) -> Vec<Hit> {
    let known = verbs(scope.lang);
    let mut out = Vec::new();
    for group in scope.groups().values() {
        let (mut past, mut present) = (0, Vec::new());
        for &i in group {
            let Some(word) = opening(scope.passages[i].text) else { continue };
            if scope.has_word(&word.low) {
                continue;
            }
            match known.get(&word.low).map(|v| v.tense) {
                Some(Tense::Past) => past += 1,
                Some(Tense::Present) => present.push(Hit::new(i, word.span())),
                _ => {}
            }
        }
        // A position that is mostly in the present is taken to be the current one.
        if past >= present.len().max(1) {
            out.extend(present);
        }
    }
    out
}

fn near_duplicate(scope: &Scope<'_, '_>) -> Vec<Hit> {
    let sets: Vec<(usize, BTreeSet<String>)> = scope
        .texts()
        .map(|(i, text)| (i, stems(text, scope.lang).into_iter().map(|s| s.0).collect()))
        .collect();
    let mut out = Vec::new();
    for (n, (first, a)) in sets.iter().enumerate() {
        for (second, b) in &sets[n + 1..] {
            let shared = a.intersection(b).count();
            let total = a.len() + b.len() - shared;
            if shared >= 3 && shared * 100 >= total * scope.threshold {
                let text = scope.passages[*second].text.trim();
                let start =
                    scope.passages[*second].text.len() - scope.passages[*second].text.trim_start().len();
                out.push(Hit { at: *second, span: start..start + text.len(), others: vec![*first] });
            }
        }
    }
    out
}

/// A word is stuffed when it reaches the threshold and 3% of the resume, or four times and a tenth of the words
/// of one passage. A paragraph about one trade names it often: without the share, one Italian text in four was
/// marked.
fn keyword_stuffing(scope: &Scope<'_, '_>) -> Vec<Hit> {
    let mut uses: BTreeMap<String, Vec<(usize, Range<usize>)>> = BTreeMap::new();
    let mut total = 0;
    let mut lengths: BTreeMap<usize, usize> = BTreeMap::new();
    for (i, text) in scope.texts() {
        let length = words(text).len();
        total += length;
        lengths.insert(i, length);
        for (stem, span) in stems(text, scope.lang) {
            if text[span.clone()].chars().count() >= 4 && text[span.clone()].chars().any(char::is_alphabetic)
            {
                uses.entry(stem).or_default().push((i, span));
            }
        }
    }
    let mut out = Vec::new();
    for found in uses.values() {
        let everywhere = found.len() >= scope.threshold && found.len() * 100 > total * 3;
        let crowded = found.iter().find(|(i, _)| {
            let here = found.iter().filter(|(other, _)| other == i).count();
            here >= 4 && here * 10 >= lengths.get(i).copied().unwrap_or(0)
        });
        let first = if everywhere { found.first() } else { crowded };
        if let Some((at, span)) = first {
            let others = if everywhere {
                found.iter().map(|f| f.0).collect::<BTreeSet<_>>().into_iter().collect()
            } else {
                Vec::new()
            };
            out.push(Hit { at: *at, span: span.clone(), others });
        }
    }
    out
}

/// The first eight words of a long stretch of text, when it is longer than the limit.
fn too_long(text: &str, unit: Range<usize>, limit: usize) -> Option<Range<usize>> {
    let all = words(&text[unit.clone()]);
    let (first, eighth) = (all.first()?, all.get(7.min(all.len() - 1))?);
    (all.len() > limit).then(|| unit.start + first.at..unit.start + eighth.span().end)
}

fn long_bullet(scope: &Scope<'_, '_>) -> Vec<Hit> {
    scope
        .texts()
        .filter_map(|(i, text)| too_long(text, 0..text.len(), scope.threshold).map(|s| Hit::new(i, s)))
        .collect()
}

fn long_sentence(scope: &Scope<'_, '_>) -> Vec<Hit> {
    scope
        .texts()
        .flat_map(|(i, text)| {
            sentence::units(text)
                .into_iter()
                .filter_map(move |u| too_long(text, u, scope.threshold).map(|s| Hit::new(i, s)))
        })
        .collect()
}

/// Whether a word looks like a verb: a listed form, or an ending that only verbs usually have.
///
/// Many listed forms are also nouns ("stock control", "controllo"), so those need a place that a verb takes.
fn verbal(word: &str, previous: Option<&str>, scope: &Scope<'_, '_>) -> bool {
    let ending = |list: &[&str]| word.chars().count() > 4 && list.iter().any(|e| word.ends_with(e));
    let participle = match scope.lang {
        Lang::En => ending(&["ed", "ing"]),
        Lang::It => ending(&["ato", "ata", "ati", "ito", "ita", "iti", "uto", "uta", "uti", "ando", "endo"]),
    };
    let listed = verbs(scope.lang).get(word).is_some_and(|v| match scope.lang {
        _ if v.tense == Tense::Past => true,
        Lang::En => {
            previous.is_none_or(|p| matches!(p, "i" | "we" | "to" | "and" | "who" | "that" | "can" | "will"))
        }
        Lang::It => v.tense != Tense::Present || !word.ends_with('o'),
    });
    participle || listed || scope.has_word(word)
}

fn fragment(scope: &Scope<'_, '_>) -> Vec<Hit> {
    let mut out = Vec::new();
    for (i, text) in scope.texts() {
        for unit in sentence::units(text) {
            let all = words(&text[unit.clone()]);
            let mut previous = None;
            let found = all.iter().any(|w| {
                let found = w.low.split('\'').any(|p| verbal(p, previous, scope));
                previous = Some(w.low.as_str());
                found
            });
            if all.len() >= 2 && all.len() <= scope.threshold && !found {
                out.push(Hit::new(i, unit));
            }
        }
    }
    out
}

fn acronym(scope: &Scope<'_, '_>) -> Vec<Hit> {
    static ACRONYM: LazyLock<Regex> = LazyLock::new(|| rx(r"\b\p{Lu}[\p{Lu}\p{N}]{1,5}s?\b"));
    let everything: String = scope.passages.iter().map(|p| p.text).collect::<Vec<_>>().join("\n");
    let mut seen: HashSet<&str> = HashSet::new();
    let mut out = Vec::new();
    for (i, text) in scope.texts() {
        // A line in capitals is a heading, not a string of acronyms.
        if !text.chars().any(char::is_lowercase) {
            continue;
        }
        for m in ACRONYM.find_iter(text) {
            let word = m.as_str();
            let single = word.strip_suffix('s').unwrap_or(word);
            let letters = single.chars().filter(|c| c.is_alphabetic()).count();
            let explained =
                everything.contains(&format!("({single}")) || everything.contains(&format!("{single} ("));
            let known = scope.has_word(word)
                || scope.has_word(single)
                || terms::dictionary().canonical(single).is_some();
            if letters >= 2 && !known && !explained && seen.insert(single) {
                out.push(Hit::new(i, m.range()));
            }
        }
    }
    out
}

fn parentheses(scope: &Scope<'_, '_>) -> Vec<Hit> {
    static ASIDE: LazyLock<Regex> = LazyLock::new(|| rx(r"\([^()]*\)"));
    scope
        .texts()
        .filter_map(|(i, text)| ASIDE.find_iter(text).nth(scope.threshold).map(|m| Hit::new(i, m.range())))
        .collect()
}

/// Which family of marks a character belongs to, and its style within the family.
fn mark(c: char, before: Option<char>, after: Option<char>) -> Option<(u8, u8)> {
    let letter = |x: Option<char>| x.is_some_and(char::is_alphabetic);
    match c {
        '"' if !before.is_some_and(|b| b.is_ascii_digit()) => Some((0, 0)),
        '\u{201C}' | '\u{201D}' => Some((0, 1)),
        '\u{AB}' | '\u{BB}' => Some((0, 2)),
        '\'' if letter(before) && letter(after) => Some((1, 0)),
        '\u{2019}' if letter(before) && letter(after) => Some((1, 1)),
        _ => None,
    }
}

fn mixed_quotes(scope: &Scope<'_, '_>) -> Vec<Hit> {
    let mut first: [Option<(u8, usize)>; 2] = [None, None];
    for (i, text) in scope.texts() {
        let mut before = None;
        for (at, c) in text.char_indices() {
            let after = text[at + c.len_utf8()..].chars().next();
            if let Some((family, style)) = mark(c, before, after) {
                let (kept, origin) = *first[usize::from(family)].get_or_insert((style, i));
                if kept != style {
                    return vec![Hit { at: i, span: at..at + c.len_utf8(), others: vec![origin] }];
                }
            }
            before = Some(c);
        }
    }
    Vec::new()
}

/// Passage index and span.
type Place = (usize, Range<usize>);

/// Report the smaller of two camps of bullets, or the second camp when they are equal.
fn odd_ones(split: [Vec<Place>; 2]) -> Vec<Hit> {
    let [a, b] = split;
    let minority = if a.len() < b.len() { a } else { b };
    match minority.first() {
        Some((at, span)) => {
            vec![Hit { at: *at, span: span.clone(), others: minority.iter().map(|m| m.0).collect() }]
        }
        None => Vec::new(),
    }
}

fn bullet_punctuation(scope: &Scope<'_, '_>) -> Vec<Hit> {
    let mut split: [Vec<Place>; 2] = Default::default();
    for (i, text) in scope.bullets() {
        let Some(last) = words(text).pop() else { continue };
        let stopped = text.trim_end().ends_with(['.', ';']);
        split[usize::from(!stopped)].push((i, last.span()));
    }
    if split.iter().any(Vec::is_empty) { Vec::new() } else { odd_ones(split) }
}

fn bullet_capital(scope: &Scope<'_, '_>) -> Vec<Hit> {
    let mut split: [Vec<Place>; 2] = Default::default();
    for (i, text) in scope.bullets() {
        let Some(first) = words(text).into_iter().next() else { continue };
        let mut letters = first.text.chars();
        let (Some(initial), second) = (letters.next(), letters.next()) else { continue };
        // "iOS" and "eBay" are spelled like that on purpose.
        if !initial.is_alphabetic() || second.is_some_and(char::is_uppercase) && initial.is_lowercase() {
            continue;
        }
        split[usize::from(initial.is_lowercase())].push((i, first.span()));
    }
    if split.iter().any(Vec::is_empty) { Vec::new() } else { odd_ones(split) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run one example and say whether the rule reported anything.
    fn fires(rule: &Rule, lang: Lang, example: &Example) -> bool {
        let (texts, groups, forbidden) = match example {
            Example::One(text) => (vec![text.clone()], Vec::new(), Vec::new()),
            Example::Resume { text, groups, forbidden, .. } => {
                (text.clone(), groups.clone(), forbidden.clone())
            }
        };
        let passages: Vec<Passage<'_>> = texts
            .iter()
            .enumerate()
            .map(|(i, text)| Passage {
                id: "p",
                role: rule.roles.iter().copied().find(|r| *r == Role::Bullet).unwrap_or(rule.roles[0]),
                group: groups.get(i).map_or("g", String::as_str),
                text,
            })
            .collect();
        let config = Config { forbidden, ..Config::default() };
        lint(&passages, lang, &config).iter().any(|f| f.rule == rule.id)
    }

    #[test]
    fn every_example_matches_and_no_counterexample_does() {
        let mut wrong = Vec::new();
        for rule in rules() {
            assert!(
                rule.examples.len() >= 2 && rule.counterexamples.len() >= 2,
                "{}: too few examples",
                rule.id
            );
            for (examples, expected) in [(&rule.examples, true), (&rule.counterexamples, false)] {
                for example in examples {
                    let own = match example {
                        Example::Resume { lang, .. } => *lang,
                        Example::One(_) => None,
                    };
                    let lang = rule.lang.or(own).unwrap_or_default();
                    if fires(rule, lang, example) != expected {
                        wrong.push(format!("{} {:?} should be {expected}: {example:?}", rule.id, rule.lang));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn identifiers_are_stable_and_sources_exist() {
        let sources = include_str!("../../../docs/research/sources.json");
        let mut seen = HashSet::new();
        for rule in rules() {
            assert!(seen.insert((&rule.id, rule.lang)), "{} is repeated", rule.id);
            assert!(rule.id.chars().all(|c| c.is_ascii_lowercase() || c == '-'), "{}", rule.id);
            assert!(
                rule.source == "editorial" || sources.contains(&format!("\"{}\"", rule.source)),
                "{}",
                rule.source
            );
            let error = ["forbidden-word", "assistant-leftover", "placeholder", "hidden-character"];
            assert_eq!(rule.severity == Severity::Error, error.contains(&rule.id.as_str()), "{}", rule.id);
        }
    }

    fn bullet(text: &str) -> Passage<'_> {
        Passage { id: "b1", role: Role::Bullet, group: "g", text }
    }

    #[test]
    fn allowed_and_disabled_silence_a_rule() {
        let passages = [bullet("A results-driven team player.")];
        let mut config = Config::default();
        assert_eq!(lint(&passages, Lang::En, &config)[0].excerpt, "results-driven");
        config.allowed = vec!["Results-Driven".into()];
        assert_eq!(lint(&passages, Lang::En, &config)[0].excerpt, "team player");
        config.disabled.insert("cliche".into());
        assert!(lint(&passages, Lang::En, &config).iter().all(|f| f.rule != "cliche"));
    }

    #[test]
    fn matching_ignores_case_and_apostrophe_form() {
        for text in ["LAVORO ALL’AVANGUARDIA", "lavoro all'avanguardia"] {
            let found = lint(&[bullet(text)], Lang::It, &Config::default());
            assert!(found.iter().any(|f| f.rule == "intensifier" && text.contains(&f.excerpt)), "{found:?}");
        }
        let config = Config { forbidden: vec!["dell'arte".into()], ..Config::default() };
        let found = lint(&[bullet("Stato dell’arte")], Lang::It, &config);
        assert_eq!((found[0].severity, found[0].excerpt.as_str()), (Severity::Error, "dell’arte"));
    }

    #[test]
    fn technical_vocabulary_stays_quiet() {
        for text in [
            "Fitted a robust regression and used dynamic programming",
            "Tracked the leverage ratio and the lead time of each supplier",
            "Welded seamless pipe in an Agile team with a new driver",
            "Added passion fruit to the driver rota",
        ] {
            let loud: Vec<Finding> = lint(&[bullet(text)], Lang::En, &Config::default())
                .into_iter()
                .filter(|f| f.severity > Severity::Note)
                .collect();
            assert!(loud.is_empty(), "{text}: {loud:?}");
        }
    }

    #[test]
    fn one_finding_per_rule_and_passage() {
        let found = lint(&[bullet("Team player, team player, self-starter.")], Lang::En, &Config::default());
        assert_eq!(found.iter().filter(|f| f.rule == "cliche").count(), 1);
    }

    proptest::proptest! {
        #[test]
        fn lint_never_panics_and_quotes_the_passage(
            texts in proptest::collection::vec("\\PC{0,60}|[a-zA-Zàè'’\"«»!(),.—\\[\\] 0-9%\u{200B}\n-]{0,120}", 0..6),
            italian in proptest::bool::ANY,
        ) {
            let roles = [Role::Headline, Role::Summary, Role::Bullet, Role::Skill, Role::Other];
            let ids: Vec<String> = (0..texts.len()).map(|i| i.to_string()).collect();
            let passages: Vec<Passage<'_>> = texts
                .iter()
                .enumerate()
                .map(|(i, text)| Passage { id: &ids[i], role: roles[(i + text.len()) % 5], group: "g", text })
                .collect();
            let config = Config { forbidden: vec!["a".into(), "(".into()], allowed: vec!["é".into()], ..Config::default() };
            for finding in lint(&passages, if italian { Lang::It } else { Lang::En }, &config) {
                let at: usize = finding.passages[0].parse().unwrap();
                proptest::prop_assert!(texts[at].contains(&finding.excerpt), "{finding:?}");
            }
        }
    }
}
