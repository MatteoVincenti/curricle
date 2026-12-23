//! Read figures from English and Italian prose so that they can be compared by value and unit.
//!
//! `1.200.000 €`, `€1.2M` and `1,2 milioni di euro` are the same figure; `30%` and `30 people` are not.

use std::fmt;
use std::ops::Range;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::Lang;

/// What a figure measures. Figures with different units never support each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Unit {
    /// A bare count or an identifier such as a year.
    None,
    Percent,
    Eur,
    Usd,
    Gbp,
    /// "3x", "tre volte", "doubled".
    Times,
    /// Months; years are converted.
    Months,
    Weeks,
    Days,
    Hours,
    Minutes,
    Seconds,
    Milliseconds,
}

/// An exact decimal value: `mantissa * 10^exponent`, with no trailing zeros in the mantissa.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Decimal {
    mantissa: i128,
    exponent: i32,
}

impl Decimal {
    /// Build a value and bring it to its canonical form.
    pub fn new(mut mantissa: i128, mut exponent: i32) -> Self {
        if mantissa == 0 {
            return Self { mantissa: 0, exponent: 0 };
        }
        while mantissa % 10 == 0 {
            mantissa /= 10;
            exponent += 1;
        }
        Self { mantissa, exponent }
    }

    fn times(self, factor: i128, power: i32) -> Self {
        self.mantissa.checked_mul(factor).map_or(self, |m| Self::new(m, self.exponent + power))
    }
}

impl fmt::Display for Decimal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let digits = self.mantissa.abs().to_string();
        let sign = if self.mantissa < 0 { "-" } else { "" };
        if self.exponent >= 0 {
            return write!(f, "{sign}{digits}{}", "0".repeat(self.exponent.unsigned_abs() as usize));
        }
        let scale = self.exponent.unsigned_abs() as usize;
        let padded = format!("{digits:0>width$}", width = scale + 1);
        let (whole, fraction) = padded.split_at(padded.len() - scale);
        write!(f, "{sign}{whole}.{fraction}")
    }
}

/// A figure found in a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Figure {
    pub value: Decimal,
    pub unit: Unit,
    /// Byte range of the figure with its unit.
    pub span: Range<usize>,
}

impl Figure {
    /// True when `self` states exactly what `other` states.
    pub fn same_as(&self, other: &Figure) -> bool {
        self.value == other.value && self.unit == other.unit
    }

    /// True for a bare number that reads as a calendar year.
    pub fn is_year(&self) -> bool {
        self.unit == Unit::None && self.value.exponent >= 0 && (1950..=2100).contains(&self.as_int())
    }

    fn as_int(&self) -> i128 {
        10i128
            .checked_pow(self.value.exponent.max(0).unsigned_abs())
            .and_then(|p| self.value.mantissa.checked_mul(p))
            .unwrap_or(0)
    }
}

/// Words that state a figure. "One" is left out: it is mostly an article or a pronoun.
const WORDS: &[(&str, i128, Unit)] = &[
    ("two", 2, Unit::None),
    ("three", 3, Unit::None),
    ("four", 4, Unit::None),
    ("five", 5, Unit::None),
    ("six", 6, Unit::None),
    ("seven", 7, Unit::None),
    ("eight", 8, Unit::None),
    ("nine", 9, Unit::None),
    ("ten", 10, Unit::None),
    ("eleven", 11, Unit::None),
    ("twelve", 12, Unit::None),
    ("fifteen", 15, Unit::None),
    ("twenty", 20, Unit::None),
    ("thirty", 30, Unit::None),
    ("forty", 40, Unit::None),
    ("fifty", 50, Unit::None),
    ("hundred", 100, Unit::None),
    ("dozen", 12, Unit::None),
    ("due", 2, Unit::None),
    ("tre", 3, Unit::None),
    ("quattro", 4, Unit::None),
    ("cinque", 5, Unit::None),
    ("sei", 6, Unit::None),
    ("sette", 7, Unit::None),
    ("otto", 8, Unit::None),
    ("nove", 9, Unit::None),
    ("dieci", 10, Unit::None),
    ("undici", 11, Unit::None),
    ("dodici", 12, Unit::None),
    ("quindici", 15, Unit::None),
    ("venti", 20, Unit::None),
    ("trenta", 30, Unit::None),
    ("quaranta", 40, Unit::None),
    ("cinquanta", 50, Unit::None),
    ("cento", 100, Unit::None),
    ("half", 50, Unit::Percent),
    ("halved", 50, Unit::Percent),
    ("halving", 50, Unit::Percent),
    ("metà", 50, Unit::Percent),
    ("dimezzato", 50, Unit::Percent),
    ("dimezzata", 50, Unit::Percent),
    ("dimezzati", 50, Unit::Percent),
    ("dimezzate", 50, Unit::Percent),
    ("dimezzando", 50, Unit::Percent),
    ("dimezzare", 50, Unit::Percent),
    ("doubled", 2, Unit::Times),
    ("doubling", 2, Unit::Times),
    ("twice", 2, Unit::Times),
    ("tripled", 3, Unit::Times),
    ("tripling", 3, Unit::Times),
    ("quadrupled", 4, Unit::Times),
    ("raddoppiato", 2, Unit::Times),
    ("raddoppiata", 2, Unit::Times),
    ("raddoppiati", 2, Unit::Times),
    ("raddoppiando", 2, Unit::Times),
    ("raddoppiare", 2, Unit::Times),
    ("triplicato", 3, Unit::Times),
    ("triplicata", 3, Unit::Times),
    ("triplicando", 3, Unit::Times),
    ("quadruplicato", 4, Unit::Times),
];

/// Every figure in the text, in order.
pub fn figures(text: &str, lang: Lang) -> Vec<Figure> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < text.len() {
        let rest = &text[at..];
        let Some(c) = rest.chars().next() else { break };
        let previous = text[..at].chars().next_back();
        if c.is_ascii_digit() {
            let length = digits_length(rest);
            let glued = previous.is_some_and(|p| p.is_alphabetic() || p == '_');
            if !glued && let Some(figure) = read(text, at, length, lang) {
                at = figure.span.end.max(at + length);
                out.push(figure);
                continue;
            }
            at += length;
            continue;
        }
        if c.is_alphabetic() {
            let word: String = rest.chars().take_while(|c| c.is_alphabetic()).collect();
            let hyphenated = rest[word.len()..].starts_with('-') && lang == Lang::En;
            let folded = word.to_lowercase();
            // "sei" is also "you are"; in a resume source the number is far more common, but a false figure
            // only makes a claim easier to question, never easier to accept, when it appears in the output.
            if !previous.is_some_and(char::is_alphanumeric)
                && !(hyphenated && matches!(folded.as_str(), "half" | "two"))
                && let Some((_, value, unit)) = WORDS.iter().find(|w| w.0 == folded)
            {
                let mut value = Decimal::new(*value, 0);
                let mut end = at + word.len();
                let mut unit = *unit;
                if unit == Unit::None {
                    (value, unit, end) = suffix(text, end, value, true);
                }
                out.push(Figure { value, unit, span: at..end });
                at = end;
                continue;
            }
            at += word.len();
            continue;
        }
        at += c.len_utf8();
    }
    out
}

/// Figures of `needle` that `hay` does not contain with the same value and unit.
pub fn unsupported<'a>(needle: &'a [Figure], hay: &[Figure]) -> Vec<&'a Figure> {
    needle.iter().filter(|n| !hay.iter().any(|h| n.same_as(h))).collect()
}

/// Length of a run of digits with separators between them.
fn digits_length(rest: &str) -> usize {
    let bytes = rest.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let digits_after = |from: usize| bytes[from..].iter().take_while(|b| b.is_ascii_digit()).count();
        let ok = match bytes[i] {
            b'.' | b',' => digits_after(i + 1) > 0,
            b'\'' => digits_after(i + 1) == 3,
            // "10 000" is one figure when every group has three digits and the first at most three.
            b' ' => {
                digits_after(i + 1) == 3 && !rest[..i].contains(['.', ',']) && first_group(&rest[..i]) <= 3
            }
            _ => false,
        };
        if !ok {
            break;
        }
        i += 1;
    }
    i
}

fn first_group(text: &str) -> usize {
    text.bytes().take_while(u8::is_ascii_digit).count()
}

fn read(text: &str, at: usize, length: usize, lang: Lang) -> Option<Figure> {
    let raw = &text[at..at + length];
    let value = parse(raw, lang)?;
    let mut start = at;
    let mut prefix = None;
    let before = text[..at].trim_end_matches(' ');
    for (symbol, unit) in [
        ("€", Unit::Eur),
        ("$", Unit::Usd),
        ("£", Unit::Gbp),
        ("EUR", Unit::Eur),
        ("USD", Unit::Usd),
        ("GBP", Unit::Gbp),
    ] {
        if before.ends_with(symbol) && at - before.len() <= 1 {
            start = before.len() - symbol.len();
            prefix = Some(unit);
        }
    }
    // "5+ years" states at least five.
    let end = at
        + length
        + usize::from(text[at + length..].starts_with("+ ") || text[at + length..].starts_with("+\u{a0}"));
    // "5G", "3D" and "2FA" are names, not figures.
    let glued: String = text[end..].chars().take_while(|c| c.is_alphanumeric()).collect();
    if !glued.is_empty() && !GLUED.contains(&glued.to_lowercase().as_str()) {
        return None;
    }
    let (value, unit, end) = suffix(text, end, value, false);
    let unit = match (prefix, unit) {
        (Some(p), Unit::None) => p,
        (_, u) => u,
    };
    Some(Figure { value, unit, span: start..end })
}

/// Suffixes accepted directly after the digits.
const GLUED: &[&str] = &[
    "k", "m", "mln", "mio", "bn", "b", "mld", "x", "h", "s", "ms", "min", "st", "nd", "rd", "th", "eur",
    "usd", "gbp",
];

/// Interpret separators. A lone separator follows the language; two kinds settle the question by themselves.
fn parse(raw: &str, lang: Lang) -> Option<Decimal> {
    let plain: String = raw.chars().filter(|c| !matches!(c, ' ' | '\'')).collect();
    let (dots, commas) = (plain.matches('.').count(), plain.matches(',').count());
    let decimal = match (dots, commas) {
        (0, 0) => None,
        (d, c) if d > 0 && c > 0 => Some(if plain.rfind('.') > plain.rfind(',') { '.' } else { ',' }),
        (d, c) if d + c > 1 => {
            let groups_of_three = plain.split(['.', ',']).skip(1).all(|g| g.len() == 3);
            // Neither a grouped number nor a decimal: a version ("1.2.3") or a date ("12.05.2021").
            if !groups_of_three {
                return None;
            }
            None
        }
        _ => {
            let separator = if dots == 1 { '.' } else { ',' };
            let (whole, fraction) = plain.split_once(separator)?;
            let thousands = match lang {
                Lang::En => ',',
                Lang::It => '.',
            };
            let grouped =
                separator == thousands && fraction.len() == 3 && whole.len() <= 3 && !whole.starts_with('0');
            if grouped { None } else { Some(separator) }
        }
    };
    let mut mantissa = String::new();
    let mut fraction = None;
    for c in plain.chars() {
        if Some(c) == decimal {
            fraction = Some(0);
        } else if c.is_ascii_digit() {
            mantissa.push(c);
            fraction = fraction.map(|f: i32| f + 1);
        }
    }
    if mantissa.len() > 30 {
        return None;
    }
    Some(Decimal::new(mantissa.parse().ok()?, -fraction.unwrap_or(0)))
}

/// Read the multiplier and unit that follow a figure.
fn suffix(text: &str, mut end: usize, mut value: Decimal, from_word: bool) -> (Decimal, Unit, usize) {
    let word_at = |from: usize| {
        let gap = text[from..].len() - text[from..].trim_start_matches([' ', '-']).len();
        let start = from + gap;
        let word: String = text[start..]
            .chars()
            .take_while(|c| c.is_alphabetic() || matches!(c, '%' | '€' | '$' | '£' | '×'))
            .collect();
        (gap <= 1 && !word.is_empty()).then_some((start + word.len(), word))
    };
    if let Some((next, word)) = word_at(end) {
        let glued = next - word.len() == end;
        let factor = match word.as_str() {
            "k" | "K" if !from_word => Some((1, 3)),
            "M" if !from_word => Some((1, 6)),
            "m" | "B" | "b" if glued && !from_word => Some((1, if word == "m" { 6 } else { 9 })),
            _ => match word.to_lowercase().as_str() {
                "thousand" | "mila" => Some((1, 3)),
                "million" | "millions" | "milione" | "milioni" | "mln" | "mio" => Some((1, 6)),
                "billion" | "billions" | "miliardo" | "miliardi" | "mld" | "bn" => Some((1, 9)),
                "hundred" => Some((1, 2)),
                _ => None,
            },
        };
        if let Some((multiple, power)) = factor {
            value = value.times(multiple, power);
            end = next;
            for joiner in [" di ", " of "] {
                if text[end..].starts_with(joiner) && unit_at(&text[end + joiner.len()..]).is_some() {
                    end += joiner.len() - 1;
                }
            }
        }
    }
    let gap = usize::from(text[end..].starts_with([' ', '-']));
    match unit_at(&text[end + gap..]) {
        Some((Unit::Months, length, years)) => {
            (value.times(if years { 12 } else { 1 }, 0), Unit::Months, end + gap + length)
        }
        Some((unit, length, _)) => (value, unit, end + gap + length),
        None => (value, Unit::None, end),
    }
}

/// The unit at the start of a text, its length, and whether it counts years.
fn unit_at(text: &str) -> Option<(Unit, usize, bool)> {
    const PHRASES: &[(&str, Unit)] = &[("per cento", Unit::Percent), ("per cent", Unit::Percent)];
    let folded: String = text.chars().take(16).collect::<String>().to_lowercase();
    for (phrase, unit) in PHRASES {
        if folded.starts_with(phrase) && !folded[phrase.len()..].starts_with(char::is_alphanumeric) {
            return Some((*unit, phrase.len(), false));
        }
    }
    for (symbol, unit) in
        [("%", Unit::Percent), ("€", Unit::Eur), ("$", Unit::Usd), ("£", Unit::Gbp), ("×", Unit::Times)]
    {
        if text.starts_with(symbol) {
            return Some((unit, symbol.len(), false));
        }
    }
    let word: String = text.chars().take_while(|c| c.is_alphabetic()).collect();
    // "Three second-year classes" have no seconds.
    let after = &text[word.len()..];
    if word.eq_ignore_ascii_case("second") && (after.starts_with('-') || after.starts_with(" year")) {
        return None;
    }
    let unit = match word.to_lowercase().as_str() {
        "percent" | "percento" | "pct" => Unit::Percent,
        "eur" | "euro" | "euros" => Unit::Eur,
        "usd" | "dollar" | "dollars" | "dollari" => Unit::Usd,
        "gbp" | "pounds" | "sterline" => Unit::Gbp,
        "x" | "times" | "volte" => Unit::Times,
        "year" | "years" | "yr" | "yrs" | "anno" | "anni" => return Some((Unit::Months, word.len(), true)),
        "month" | "months" | "mese" | "mesi" => Unit::Months,
        "week" | "weeks" | "settimana" | "settimane" => Unit::Weeks,
        "day" | "days" | "giorno" | "giorni" => Unit::Days,
        "hour" | "hours" | "h" | "ora" | "ore" => Unit::Hours,
        "minute" | "minutes" | "min" | "minuto" | "minuti" => Unit::Minutes,
        "second" | "seconds" | "s" | "secondo" | "secondi" => Unit::Seconds,
        "ms" | "millisecond" | "milliseconds" | "millisecondi" => Unit::Milliseconds,
        _ => return None,
    };
    Some((unit, word.len(), false))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_all(text: &str, lang: Lang) -> Vec<(String, Unit)> {
        figures(text, lang).into_iter().map(|f| (f.value.to_string(), f.unit)).collect()
    }

    fn same(a: &str, la: Lang, b: &str, lb: Lang) -> bool {
        let (a, b) = (figures(a, la), figures(b, lb));
        a.len() == 1 && b.len() == 1 && a[0].same_as(&b[0])
    }

    #[test]
    fn the_same_amount_in_two_languages() {
        for italian in ["1.200.000 €", "1,2 milioni di euro", "€ 1.200.000", "1200000 euro", "1,2 mln €"]
        {
            assert!(
                same(italian, Lang::It, "€1.2M", Lang::En),
                "{italian}: {:?}",
                figures(italian, Lang::It)
            );
        }
        assert!(same("99,95%", Lang::It, "99.95 percent", Lang::En));
        assert!(same("due anni", Lang::It, "24 months", Lang::En));
        assert!(same("10 000 utenti", Lang::It, "10,000 users", Lang::En));
    }

    #[test]
    fn units_are_not_interchangeable() {
        assert!(!same("30%", Lang::En, "30 people", Lang::En));
        assert!(!same("2 weeks", Lang::En, "2 days", Lang::En));
        assert!(!same("$5M", Lang::En, "€5M", Lang::En));
    }

    #[test]
    fn a_lone_separator_follows_the_language() {
        assert_eq!(read_all("1.200", Lang::It), [("1200".into(), Unit::None)]);
        assert_eq!(read_all("1.200", Lang::En), [("1.2".into(), Unit::None)]);
        assert_eq!(read_all("1,200", Lang::En), [("1200".into(), Unit::None)]);
        assert_eq!(read_all("3.5", Lang::It), [("3.5".into(), Unit::None)]);
    }

    #[test]
    fn names_are_not_figures() {
        assert!(read_all("K8s, EC2, S3, B2B, 5G, 3D, 2FA, HTTP2", Lang::En).is_empty());
        assert!(read_all("release 1.2.3", Lang::En).is_empty());
    }

    #[test]
    fn a_plus_sign_does_not_hide_the_unit() {
        assert_eq!(read_all("5+ years of experience", Lang::En), [("60".into(), Unit::Months)]);
        assert_eq!(read_all("3+ anni", Lang::It), [("36".into(), Unit::Months)]);
    }

    #[test]
    fn words_count_too() {
        assert_eq!(read_all("un team di cinque persone", Lang::It), [("5".into(), Unit::None)]);
        assert_eq!(read_all("dimezzato i tempi", Lang::It), read_all("halved the time", Lang::En));
        assert_eq!(read_all("doubled revenue", Lang::En), [("2".into(), Unit::Times)]);
    }

    #[test]
    fn unsupported_names_what_was_invented() {
        let source = figures("Ho guidato 5 persone e ridotto i costi del 30%", Lang::It);
        let resume = figures("Led 12 people and cut costs by 30%", Lang::En);
        let bad = unsupported(&resume, &source);
        assert_eq!(bad.len(), 1);
        assert_eq!(bad[0].value.to_string(), "12");
    }

    proptest::proptest! {
        #[test]
        fn never_panics_and_spans_are_valid(text in "[0-9.,' kKmMx%€$a-zàè-]{0,60}") {
            for lang in [Lang::En, Lang::It] {
                for f in figures(&text, lang) {
                    proptest::prop_assert!(text.get(f.span.clone()).is_some());
                }
            }
        }

        #[test]
        fn plain_integers_survive(n in 0u32..10_000_000) {
            let found = figures(&n.to_string(), Lang::En);
            proptest::prop_assert_eq!(found[0].value.to_string(), n.to_string());
        }
    }
}
