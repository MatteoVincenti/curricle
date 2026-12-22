//! Measures of a person's writing, used to describe their voice with numbers instead of adjectives.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use regex::Regex;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::lint::{self, Word};
use crate::{Lang, sentence};

/// Counts and ratios over one or more samples.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct Style {
    pub words: u32,
    pub sentences: u32,
    /// Mean and standard deviation of words per sentence.
    pub mean_sentence: f32,
    pub sentence_spread: f32,
    /// Share of sentences written in the first person, from 0 to 1.
    pub first_person: f32,
    /// Share of sentences with a contraction ("don't"); always 0 in Italian.
    pub contractions: f32,
    pub commas_per_sentence: f32,
    pub exclamations: u32,
    pub em_dashes: u32,
    /// Verbs the person returns to, most frequent first.
    pub frequent_verbs: Vec<String>,
}

const FIRST_EN: &[&str] =
    &["i", "i'm", "i've", "i'd", "i'll", "my", "me", "mine", "myself", "we", "we're", "we've", "our", "us"];

/// Italian verb endings do not tell the person reliably, so only these forms count.
const FIRST_IT: &[&str] = &[
    "io",
    "ho",
    "mi",
    "mio",
    "mia",
    "miei",
    "mie",
    "sono",
    "noi",
    "abbiamo",
    "siamo",
    "nostro",
    "nostra",
    "nostri",
    "nostre",
    "lavoro",
    "gestisco",
    "coordino",
    "seguo",
    "svolgo",
    "insegno",
    "collaboro",
    "sviluppo",
    "curo",
];

/// Forms of [`FIRST_IT`] that are nouns after one of an article or preposition ("il lavoro", "di sviluppo").
const NOUN_LIKE: &[&str] = &["lavoro", "sviluppo"];

/// After one of these, a word that could be a verb is a noun.
const DETERMINERS_EN: &[&str] = &["a", "an", "the", "of"];
const DETERMINERS_IT: &[&str] = &[
    "il", "lo", "la", "i", "gli", "le", "un", "uno", "una", "di", "del", "della", "dei", "delle", "al",
    "alla", "nel", "nella", "sul", "sulla", "da", "dal", "in", "per",
];

const MOST_VERBS: usize = 5;

/// Measure samples written by the same person.
pub fn measure(samples: &[&str], lang: Lang) -> Style {
    let mut lengths: Vec<f32> = Vec::new();
    let (mut first_person, mut contracted, mut commas) = (0u32, 0u32, 0u32);
    let mut verbs: BTreeMap<&str, u32> = BTreeMap::new();
    let mut style = Style::default();
    for sample in samples {
        style.exclamations += count(sample.matches('!').count());
        style.em_dashes += count(sample.matches('\u{2014}').count());
        for unit in sentence::units(sample) {
            let text = &sample[unit];
            let all = lint::words(text);
            if all.is_empty() {
                continue;
            }
            style.words += count(all.len());
            lengths.push(count(all.len()) as f32);
            first_person += u32::from(in_first_person(&all, lang));
            contracted += u32::from(lang == Lang::En && contraction(text));
            commas += count(prose_commas(text));
            for verb in verbs_in(&all, lang) {
                *verbs.entry(verb).or_default() += 1;
            }
        }
    }
    style.sentences = count(lengths.len());
    if style.sentences > 0 {
        let n = style.sentences as f32;
        style.mean_sentence = style.words as f32 / n;
        style.sentence_spread =
            (lengths.iter().map(|l| (l - style.mean_sentence).powi(2)).sum::<f32>() / n).sqrt();
        style.first_person = first_person as f32 / n;
        style.contractions = contracted as f32 / n;
        style.commas_per_sentence = commas as f32 / n;
    }
    let mut repeated: Vec<(&str, u32)> = verbs.into_iter().filter(|(_, n)| *n > 1).collect();
    repeated.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    style.frequent_verbs = repeated.into_iter().take(MOST_VERBS).map(|(v, _)| v.to_string()).collect();
    style
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

fn after_determiner(all: &[Word<'_>], at: usize, lang: Lang) -> bool {
    let list = if lang == Lang::It { DETERMINERS_IT } else { DETERMINERS_EN };
    at > 0 && list.contains(&all[at - 1].low.as_str())
}

fn in_first_person(all: &[Word<'_>], lang: Lang) -> bool {
    let list = if lang == Lang::It { FIRST_IT } else { FIRST_EN };
    all.iter().enumerate().any(|(at, w)| {
        let noun = NOUN_LIKE.contains(&w.low.as_str()) && after_determiner(all, at, lang);
        // "US" is a country.
        list.contains(&w.low.as_str()) && !noun && w.text != "US"
    })
}

fn contraction(text: &str) -> bool {
    static CONTRACTION: LazyLock<Option<Regex>> = LazyLock::new(|| {
        Regex::new(r"(?iu)(n['\u{2019}]t\b|['\u{2019}](m|re|ve|ll|d)\b|\b(it|that|there|here|what|let|he|she)['\u{2019}]s\b)")
            .ok()
    });
    CONTRACTION.as_ref().is_some_and(|c| c.is_match(text))
}

/// Commas that separate words, not the decimals or thousands of a number.
fn prose_commas(text: &str) -> usize {
    text.match_indices(',')
        .filter(|(at, _)| {
            let digit = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit());
            !(digit(text[..*at].chars().next_back()) && digit(text[at + 1..].chars().next()))
        })
        .count()
}

fn verbs_in(all: &[Word<'_>], lang: Lang) -> Vec<&'static str> {
    let known = lint::verbs(lang);
    all.iter()
        .enumerate()
        .filter(|(at, _)| !after_determiner(all, *at, lang))
        .filter_map(|(_, w)| known.get(&w.low).map(|v| v.base.as_str()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_an_english_sample() {
        let style = measure(
            &[
                "I don't guess. I check the figures, twice, and I check them again!",
                "We checked 1,200 rows — all of them.",
            ],
            Lang::En,
        );
        assert_eq!((style.words, style.sentences), (21, 3));
        assert!((style.mean_sentence - 7.0).abs() < 1e-6);
        assert!(style.sentence_spread > 0.0);
        assert!((style.first_person - 1.0).abs() < 1e-6);
        assert!((style.contractions - 1.0 / 3.0).abs() < 1e-6);
        assert!((style.commas_per_sentence - 2.0 / 3.0).abs() < 1e-6);
        assert_eq!((style.exclamations, style.em_dashes), (1, 1));
        assert_eq!(style.frequent_verbs, ["check"]);
    }

    #[test]
    fn italian_first_person_comes_from_a_list() {
        let style = measure(
            &["Lavoro al banco. Il lavoro di sviluppo continua.", "Ho gestito la cassa e gestisco i turni."],
            Lang::It,
        );
        assert!((style.first_person - 2.0 / 3.0).abs() < 1e-6, "{style:?}");
        assert!(style.contractions.abs() < f32::EPSILON);
        assert_eq!(style.frequent_verbs, ["gestire"]);
    }

    #[test]
    fn empty_input_gives_zeros() {
        assert_eq!(measure(&["", "  "], Lang::En), Style::default());
    }
}
