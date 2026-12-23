//! Compare wording by stems, to show which words a sentence adds to the facts behind it.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::LazyLock;

use rust_stemmers::{Algorithm, Stemmer};

use crate::Lang;

static STOP_EN: LazyLock<HashSet<&str>> = LazyLock::new(|| {
    "a an the and or but of in on at to for from by with into over under as is are was were be been being it its this that these those \
     which who whom whose what when where while how than then so such not no nor only own same too very can will just also each other \
     both all any more most some about across after against along among around before behind between during through until up down out \
     off per via within without i me my we our you your he she they them their his her have has had do does did using used use"
        .split_whitespace()
        .collect()
});
static STOP_IT: LazyLock<HashSet<&str>> = LazyLock::new(|| {
    "il lo la i gli le un uno una e ed o od ma di a ad da in con su per tra fra del dello della dei degli delle al allo alla ai agli alle \
     dal dallo dalla dai dagli dalle nel nello nella nei negli nelle col sul sullo sulla sui sugli sulle che chi cui non né come dove \
     quando mentre anche più meno molto poco ogni tutto tutti tutta tutte altro altri altra altre questo questa questi queste quello \
     quella quelli quelle è sono era erano essere stato stata stati state ho hai ha abbiamo avete hanno avere avuto mi ti si ci vi mio \
     mia miei mie suo sua suoi sue nostro nostra loro se così poi già solo tramite presso durante dopo prima verso senza sotto sopra \
     attraverso usando l d un all dell nell sull dall c quest"
        .split_whitespace()
        .collect()
});

/// Content words with their stems, in order. Figures and single letters are left to other checks.
fn content(text: &str, lang: Lang) -> Vec<(String, String)> {
    let (stop, stemmer) = match lang {
        Lang::En => (&*STOP_EN, Stemmer::create(Algorithm::English)),
        Lang::It => (&*STOP_IT, Stemmer::create(Algorithm::Italian)),
    };
    text.split(|c: char| !c.is_alphanumeric())
        .map(str::to_lowercase)
        .filter(|w| {
            w.chars().count() > 1 && !stop.contains(w.as_str()) && !w.chars().all(|c| c.is_ascii_digit())
        })
        .map(|w| {
            let stem = stemmer.stem(&w).into_owned();
            (w, stem)
        })
        .collect()
}

/// Words of `text` whose stem is not in any of the sources, with the share of content words they make up.
pub fn new_words(text: &str, sources: &[&str], lang: Lang) -> (Vec<String>, f32) {
    let known: BTreeSet<String> =
        sources.iter().flat_map(|s| content(s, lang)).map(|(_, stem)| stem).collect();
    let words = content(text, lang);
    let mut fresh = Vec::new();
    let mut count = 0u16;
    for (word, stem) in &words {
        if !known.contains(stem) {
            count += 1;
            if !fresh.contains(word) {
                fresh.push(word.clone());
            }
        }
    }
    let total = u16::try_from(words.len()).unwrap_or(u16::MAX).max(1);
    (fresh, f32::from(count) / f32::from(total))
}

/// How many content words a text has.
pub fn count(text: &str, lang: Lang) -> usize {
    content(text, lang).len()
}

/// The most frequent stems of a text, each shown through its first word.
pub fn frequent(text: &str, lang: Lang, at_least: usize) -> Vec<(String, usize)> {
    let mut counts: BTreeMap<String, (String, usize)> = BTreeMap::new();
    for (word, stem) in content(text, lang) {
        counts.entry(stem).or_insert((word, 0)).1 += 1;
    }
    let mut out: Vec<_> = counts.into_values().filter(|(_, n)| *n >= at_least).collect();
    out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inflection_is_not_new() {
        let (fresh, share) = new_words(
            "Migrated services to Kubernetes",
            &["We were migrating a service to kubernetes"],
            Lang::En,
        );
        assert!(fresh.is_empty(), "{fresh:?}");
        assert!(share.abs() < f32::EPSILON);
        let (fresh, _) = new_words("Ridotti i costi del cloud", &["ho ridotto il costo cloud"], Lang::It);
        assert!(fresh.is_empty(), "{fresh:?}");
    }

    #[test]
    fn embellishment_is_new() {
        let (fresh, share) =
            new_words("Orchestrated a flawless enterprise migration", &["Did the migration"], Lang::En);
        assert_eq!(fresh, ["orchestrated", "flawless", "enterprise"]);
        assert!(share > 0.5);
    }
}
