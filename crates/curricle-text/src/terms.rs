//! Names in prose: known technologies with their aliases, and tokens that look like proper names.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::ops::Range;
use std::sync::LazyLock;

use serde::Deserialize;

use crate::sentence;

#[derive(Debug, Deserialize)]
struct Group {
    names: Vec<Vec<String>>,
}

#[derive(Debug, Deserialize)]
struct Strict {
    names: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct File {
    strict: Strict,
    #[serde(flatten)]
    groups: BTreeMap<String, Group>,
}

/// The dictionary of technologies and methods.
#[derive(Debug)]
pub struct Terms {
    /// Every spelling, longest first, with its canonical name.
    spellings: Vec<(String, String)>,
    category: BTreeMap<String, String>,
    strict: HashSet<String>,
}

/// A known term found in a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub canonical: String,
    pub span: Range<usize>,
}

static TERMS: LazyLock<Terms> = LazyLock::new(|| {
    #[allow(clippy::expect_used, reason = "the embedded dictionary is parsed by the tests of this module")]
    let file: File = toml::from_str(include_str!("../data/terms.toml")).expect("embedded dictionary");
    let mut spellings = Vec::new();
    let mut category = BTreeMap::new();
    for (group, names) in file.groups {
        for aliases in names.names {
            let Some(canonical) = aliases.first().cloned() else { continue };
            category.insert(canonical.clone(), group.clone());
            spellings.extend(aliases.into_iter().map(|a| (a, canonical.clone())));
        }
    }
    spellings.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then_with(|| a.0.cmp(&b.0)));
    Terms { spellings, category, strict: file.strict.names.into_iter().collect() }
});

/// The built-in dictionary.
pub fn dictionary() -> &'static Terms {
    &TERMS
}

impl Terms {
    /// Known terms in the text, without overlaps, in order.
    pub fn find(&self, text: &str) -> Vec<Found> {
        let lower = text.to_lowercase();
        // Lower-casing can change byte lengths (İ); fall back to exact matching when it does.
        let folded = if lower.len() == text.len() { lower.as_str() } else { text };
        let mut out: Vec<Found> = Vec::new();
        for (spelling, canonical) in &self.spellings {
            let strict = self.strict.contains(spelling) || spelling.len() <= 2;
            let needle = if strict { spelling.clone() } else { spelling.to_lowercase() };
            let hay = if strict { text } else { folded };
            for (at, _) in hay.match_indices(&needle) {
                let span = at..at + needle.len();
                if boundary(text, &span)
                    && !out.iter().any(|f| f.span.start < span.end && span.start < f.span.end)
                {
                    out.push(Found { canonical: canonical.clone(), span });
                }
            }
        }
        out.sort_by_key(|f| f.span.start);
        out
    }

    /// The canonical spelling of a term, or `None` when it is not in the dictionary.
    pub fn canonical(&self, term: &str) -> Option<&str> {
        let folded = term.trim().to_lowercase();
        self.spellings.iter().find(|(s, _)| s.to_lowercase() == folded).map(|(_, c)| c.as_str())
    }

    /// The group that a canonical term belongs to.
    pub fn category(&self, canonical: &str) -> Option<&str> {
        self.category.get(canonical).map(String::as_str)
    }
}

fn boundary(text: &str, span: &Range<usize>) -> bool {
    let before = text[..span.start].chars().next_back();
    let mut after = text[span.end..].chars();
    let next = after.next();
    let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    let first = text[span.start..].chars().next();
    let glued_before = word(before)
        || (before == Some('.') && first != Some('.') && word(text[..span.start - 1].chars().next_back()));
    // "C" must not match inside "C++", nor "Node" inside "Node.js".
    let glued_after = word(next)
        || matches!(next, Some('+' | '#'))
        || (next == Some('.') && after.next().is_some_and(char::is_lowercase));
    !glued_before && !glued_after
}

/// English writes the days with a capital, and they name nothing that a fact must hold.
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];

/// Tokens that a reader takes for names: capitalised inside a sentence, mixed case, or letters with digits.
///
/// The first word of a sentence is skipped unless its shape already marks it as a name.
pub fn proper_names(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for unit in sentence::units(text) {
        let (mut first, mut before) = (true, String::new());
        for token in text[unit].split(|c: char| {
            c.is_whitespace() || matches!(c, ',' | ';' | ':' | '(' | ')' | '"' | '«' | '»' | '“' | '”' | '/')
        }) {
            let token =
                token.trim_matches(|c: char| !c.is_alphanumeric() && c != '+' && c != '#' && c != '.');
            let token = token.trim_end_matches('.');
            // "l'Azienda" and "Acme’s" carry the name on one side of the apostrophe.
            let token = token.split(['\'', '’']).max_by_key(|p| p.chars().count()).unwrap_or(token);
            if !token.chars().any(char::is_alphabetic) {
                continue;
            }
            let starts = std::mem::take(&mut first);
            let upper = token.chars().filter(|c| c.is_uppercase()).count();
            let mixed = token.chars().skip(1).any(char::is_uppercase)
                || (token.chars().any(|c| c.is_ascii_digit()) && upper > 0)
                || token.contains(['+', '#']);
            let capital = token.chars().next().is_some_and(char::is_uppercase);
            // "In Monday" and "with Monday" are about the program.
            let before = std::mem::replace(&mut before, token.to_lowercase());
            let day = DAYS.contains(&token.trim_end_matches('s'))
                && !["in", "with", "using", "via", "through", "su", "con"].contains(&before.as_str());
            if mixed || (capital && !starts && !day && token.chars().count() > 1) {
                out.insert(token.to_string());
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(text: &str) -> Vec<String> {
        dictionary().find(text).into_iter().map(|f| f.canonical).collect()
    }

    #[test]
    fn a_day_of_the_week_is_no_name() {
        let found = proper_names("Counted stock with Fourth on Fridays and every Monday in Leeds");
        assert_eq!(found.into_iter().collect::<Vec<_>>(), ["Fourth", "Leeds"]);
        assert!(proper_names("Ran the sprint board in Monday for the team").contains("Monday"));
    }

    #[test]
    fn aliases_reach_the_canonical_name() {
        assert_eq!(names("k8s, Postgres and JS"), ["Kubernetes", "PostgreSQL", "JavaScript"]);
        assert_eq!(names("Node.js, C++, C#, .NET, CI/CD"), ["Node.js", "C++", "C#", ".NET", "CI/CD"]);
    }

    #[test]
    fn ordinary_words_are_not_technologies() {
        assert!(names("I go to spring events and express ideas in an agile way").is_empty());
        assert_eq!(names("Wrote services in Go and Spring"), ["Go", "Spring"]);
    }

    #[test]
    fn longer_names_win() {
        assert_eq!(names("React Native apps"), ["React Native"]);
        assert_eq!(names("GitHub Actions"), ["GitHub Actions"]);
    }

    #[test]
    fn every_strict_name_exists() {
        for name in &dictionary().strict {
            assert!(dictionary().spellings.iter().any(|(s, _)| s == name), "{name} is not in any group");
        }
    }

    #[test]
    fn proper_names_skip_sentence_starts() {
        let found =
            proper_names("Built the billing system for Contoso with iText and K8s. Shipped it in Milan.");
        assert_eq!(found.into_iter().collect::<Vec<_>>(), ["Contoso", "K8s", "Milan", "iText"]);
    }
}
