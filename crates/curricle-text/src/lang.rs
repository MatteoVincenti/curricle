//! The two supported languages and a small detector based on function words.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A language whose numbers, sentences and wording Curricle understands.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, JsonSchema, PartialOrd, Ord,
)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    En,
    It,
}

impl Lang {
    /// Two-letter code, as written in files and commands.
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::It => "it",
        }
    }

    /// Parse `en`, `it` or a longer tag such as `it-IT`.
    pub fn parse(tag: &str) -> Option<Self> {
        match tag.split(['-', '_']).next().unwrap_or("").to_ascii_lowercase().as_str() {
            "en" => Some(Lang::En),
            "it" => Some(Lang::It),
            _ => None,
        }
    }

    /// Whether a text is mostly in a language that the rules do not know. Only small words that neither English nor
    /// Italian has are counted. Portuguese and Italian share "e", so it counts for neither.
    pub fn foreign(text: &str) -> bool {
        const OTHERS: &[&str] = &[
            "los", "las", "el", "y", "para", "por", "desde", "hasta", "muy", "años", "les", "des", "et",
            "du", "aux", "avec", "pour", "dans", "chez", "depuis", "und", "der", "das", "mit", "für", "von",
            "im", "bei", "zur", "zum", "als", "seit", "os", "dos", "pelo", "em", "uma", "anos", "het", "een",
            "voor", "bij", "naar", "w", "na", "się", "oraz", "och", "med", "til", "og", "på", "și", "cu",
            "din", "ve", "ao", "aos", "pela", "até", "não",
        ];
        const OURS: &[&str] = &[
            "the", "and", "of", "to", "for", "with", "at", "from", "by", "was", "il", "gli", "di", "della",
            "dei", "delle", "per", "con", "nel", "nella", "presso", "sono", "ho", "ai", "dal",
        ];
        let (mut theirs, mut ours) = (0usize, 0usize);
        for word in text.split(|c: char| !c.is_alphabetic()).filter(|w| !w.is_empty()) {
            let word = word.to_lowercase();
            theirs += usize::from(OTHERS.contains(&word.as_str()));
            ours += usize::from(OURS.contains(&word.as_str()));
        }
        theirs >= 3 && theirs > ours
    }

    /// Guess the language of a text from its function words. `None` when the text gives no clear answer.
    pub fn detect(text: &str) -> Option<Self> {
        const EN: &[&str] = &[
            "the", "and", "of", "to", "in", "for", "with", "on", "by", "from", "at", "as", "is", "was",
            "were", "my", "that", "this", "our", "we", "an", "are", "you", "your", "their", "which",
        ];
        const IT: &[&str] = &[
            "il", "lo", "la", "gli", "le", "di", "del", "della", "dei", "delle", "e", "ed", "è", "per",
            "con", "su", "da", "dal", "dalla", "nel", "nella", "che", "un", "una", "sono", "ho", "come",
            "al", "alla", "ai", "presso", "si", "non", "i",
        ];
        let (mut en, mut it) = (0usize, 0usize);
        for word in text.split(|c: char| !c.is_alphabetic()).filter(|w| !w.is_empty()) {
            let word = word.to_lowercase();
            en += usize::from(EN.contains(&word.as_str()));
            it += usize::from(IT.contains(&word.as_str()));
        }
        // "in" and "a" exist in both, so a small lead is not evidence.
        if en.max(it) < 2 || en.abs_diff(it) * 3 < en.max(it) {
            return None;
        }
        Some(if it > en { Lang::It } else { Lang::En })
    }
}

#[cfg(test)]
mod tests {
    use super::Lang;

    #[test]
    fn detects_both_languages_and_admits_doubt() {
        assert_eq!(Lang::detect("Led the migration of the platform to Kubernetes"), Some(Lang::En));
        assert_eq!(Lang::detect("Ho guidato la migrazione della piattaforma per il cliente"), Some(Lang::It));
        assert_eq!(Lang::detect("Rust, Kubernetes, PostgreSQL"), None);
    }

    #[test]
    fn a_language_without_rules_is_noticed() {
        for text in [
            "Gestión de los pedidos y del almacén para el restaurante desde 2019",
            "Gestion des commandes et du stock pour les restaurants",
            "Planung der Schichten und Bestellungen für das Lager",
            "Preparação de pratos e sobremesas, limpeza e caixa, e compras para o bar e para as mesas, desde 2019",
        ] {
            assert!(Lang::foreign(text), "{text}");
        }
        for text in [
            "Los Angeles, Las Vegas: managed the shops and the orders of the group",
            "Gestione degli ordini del ristorante e dei fornitori, con report per il titolare",
            "Rust, Kubernetes, PostgreSQL",
            "Opened the branches of Los Angeles, Las Vegas and El Paso, and trained the staff of the group",
        ] {
            assert!(!Lang::foreign(text), "{text}");
        }
    }

    #[test]
    fn parses_longer_tags() {
        assert_eq!(Lang::parse("it-IT"), Some(Lang::It));
        assert_eq!(Lang::parse("EN_us"), Some(Lang::En));
        assert_eq!(Lang::parse("fr"), None);
    }
}
