//! Classify every character that a reader cannot see or that a parser may misread.
//!
//! The policy follows `docs/research/unicode-provenance.md`: characters with a legitimate linguistic use are
//! kept in context, and nothing here claims to detect or remove a statistical watermark.

use schemars::JsonSchema;
use serde::Serialize;

/// Why a character deserves attention.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CharClass {
    /// Unicode tag characters: invisible, but readable by a model as instructions.
    Tag,
    /// Bidirectional embeddings, overrides, isolates and marks.
    Bidi,
    /// Zero-width space, word joiner and invisible operators.
    ZeroWidth,
    /// Joiners, legitimate inside emoji and in several scripts.
    Joiner,
    /// Byte order mark.
    Bom,
    /// Discretionary hyphen.
    SoftHyphen,
    /// Variation selectors; long runs can carry hidden data or a C2PA manifest.
    VariationSelector,
    /// Other characters that Unicode tells renderers to ignore.
    OtherIgnorable,
    /// No-break and narrow no-break spaces.
    NoBreakSpace,
    /// Other typographic spaces.
    OtherSpace,
    /// Latin ligature code points, usually left by PDF extraction.
    Ligature,
    /// Control characters other than tab and newline.
    Control,
    /// Line and paragraph separators.
    LineSeparator,
    /// Private-use characters: meaningful only with one particular font.
    PrivateUse,
    /// U+FFFD: some text was already lost.
    Replacement,
}

/// What normalisation does with a class.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Keep,
    Remove,
    Space,
    Newline,
    Expand,
}

/// The class of a character, or `None` for ordinary text.
pub fn classify(c: char) -> Option<CharClass> {
    use CharClass::*;
    Some(match c {
        '\t' | '\n' => return None,
        '\u{E0000}'..='\u{E007F}' => Tag,
        '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{200E}' | '\u{200F}' | '\u{061C}' => Bidi,
        '\u{200B}' | '\u{2060}'..='\u{2064}' => ZeroWidth,
        '\u{200C}' | '\u{200D}' => Joiner,
        '\u{FEFF}' => Bom,
        '\u{00AD}' => SoftHyphen,
        '\u{FE00}'..='\u{FE0F}' | '\u{E0100}'..='\u{E01EF}' | '\u{180B}'..='\u{180D}' | '\u{180F}' => {
            VariationSelector
        }
        '\u{034F}'
        | '\u{115F}'
        | '\u{1160}'
        | '\u{17B4}'
        | '\u{17B5}'
        | '\u{180E}'
        | '\u{2065}'
        | '\u{206A}'..='\u{206F}'
        | '\u{3164}'
        | '\u{FFA0}'
        | '\u{FFF0}'..='\u{FFF8}'
        | '\u{1BCA0}'..='\u{1BCA3}'
        | '\u{1D173}'..='\u{1D17A}'
        | '\u{E0080}'..='\u{E00FF}'
        | '\u{E01F0}'..='\u{E0FFF}' => OtherIgnorable,
        '\u{00A0}' | '\u{202F}' => NoBreakSpace,
        '\u{2000}'..='\u{200A}' | '\u{205F}' | '\u{3000}' | '\u{1680}' => OtherSpace,
        '\u{FB00}'..='\u{FB06}' => Ligature,
        '\u{2028}' | '\u{2029}' | '\u{0085}' => LineSeparator,
        '\u{E000}'..='\u{F8FF}' | '\u{F0000}'..='\u{10FFFF}' => PrivateUse,
        '\u{FFFD}' => Replacement,
        c if c.is_control() => Control,
        _ => return None,
    })
}

/// What a private-use character stands for when it comes from the Symbol or Wingdings bullets of Word.
pub fn symbol_bullet(c: char) -> bool {
    matches!(
        c,
        '\u{F0B7}' | '\u{F0A7}' | '\u{F0D8}' | '\u{F0FC}' | '\u{F076}' | '\u{F06E}' | '\u{F071}' | '\u{F0A8}'
    )
}

/// Decide what to do with a classified character, given its neighbours.
pub fn action(c: char, class: CharClass, previous: Option<char>, next: Option<char>) -> Action {
    use CharClass::*;
    match class {
        Tag | Bidi | ZeroWidth | Bom | SoftHyphen | OtherIgnorable | Control => Action::Remove,
        Joiner => {
            let legitimate = |x: Option<char>| x.is_some_and(|x| is_emoji_like(x) || is_joining_script(x));
            if legitimate(previous) && (legitimate(next) || c == '\u{200C}') {
                Action::Keep
            } else {
                Action::Remove
            }
        }
        VariationSelector => {
            // One selector after a visible base is a glyph choice; a run is a hidden payload.
            let after_selector = previous.is_some_and(|p| classify(p) == Some(VariationSelector));
            let base = previous
                .is_some_and(|p| !p.is_ascii_alphanumeric() && classify(p).is_none() && !p.is_whitespace());
            let before_selector = next.is_some_and(|n| classify(n) == Some(VariationSelector));
            if base && !after_selector && !before_selector { Action::Keep } else { Action::Remove }
        }
        NoBreakSpace | OtherSpace => Action::Space,
        Ligature => Action::Expand,
        LineSeparator => Action::Newline,
        PrivateUse | Replacement => Action::Keep,
    }
}

fn is_emoji_like(c: char) -> bool {
    matches!(c, '\u{2190}'..='\u{2BFF}' | '\u{1F000}'..='\u{1FAFF}' | '\u{FE0F}')
}

fn is_joining_script(c: char) -> bool {
    // Arabic, Syriac, N'Ko, Indic scripts, Khmer and Mongolian use joiners in ordinary spelling.
    matches!(c, '\u{0600}'..='\u{08FF}' | '\u{0900}'..='\u{0DFF}' | '\u{1780}'..='\u{18AF}' | '\u{FB50}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFE}')
}

/// The letters behind a Latin ligature code point.
pub fn expand_ligature(c: char) -> Option<&'static str> {
    Some(match c {
        '\u{FB00}' => "ff",
        '\u{FB01}' => "fi",
        '\u{FB02}' => "fl",
        '\u{FB03}' => "ffi",
        '\u{FB04}' => "ffl",
        '\u{FB05}' | '\u{FB06}' => "st",
        _ => return None,
    })
}

/// Escape everything that could move the cursor, recolour or reorder a terminal.
///
/// Every string that comes from a document, a web page or an agent goes through this before it is printed.
pub fn for_terminal(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match classify(c) {
            None
            | Some(
                CharClass::NoBreakSpace | CharClass::OtherSpace | CharClass::Ligature | CharClass::Joiner,
            ) => out.push(c),
            Some(CharClass::Replacement | CharClass::PrivateUse) => out.push('\u{FFFD}'),
            Some(_) => out.push_str(&format!("\\u{{{:X}}}", u32::from(c))),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_escapes_cannot_survive() {
        let hostile = "ok\u{1b}[2J\u{202E}evil\u{7}\u{9b}31m";
        let safe = for_terminal(hostile);
        assert!(!safe.chars().any(|c| c.is_control() || c == '\u{202E}'), "{safe:?}");
        assert!(safe.starts_with("ok\\u{1B}[2J"));
    }

    #[test]
    fn joiners_stay_only_where_they_belong() {
        assert_eq!(action('\u{200D}', CharClass::Joiner, Some('👩'), Some('💻')), Action::Keep);
        assert_eq!(action('\u{200D}', CharClass::Joiner, Some('a'), Some('b')), Action::Remove);
        assert_eq!(action('\u{200C}', CharClass::Joiner, Some('ی'), Some('ک')), Action::Keep);
    }

    #[test]
    fn a_single_variation_selector_after_a_symbol_is_kept() {
        assert_eq!(action('\u{FE0F}', CharClass::VariationSelector, Some('❤'), Some(' ')), Action::Keep);
        assert_eq!(
            action('\u{FE01}', CharClass::VariationSelector, Some('a'), Some('\u{FE02}')),
            Action::Remove
        );
    }
}
