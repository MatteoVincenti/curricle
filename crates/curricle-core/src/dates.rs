//! Months and periods: read them from prose, print them, count them without counting overlaps twice.

use std::fmt;
use std::sync::LazyLock;

use curricle_text::Lang;
use regex::Regex;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A year, or a month of a year. Written as `2021` or `2021-03`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct YearMonth {
    pub year: i16,
    pub month: Option<i8>,
}

impl JsonSchema for YearMonth {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "YearMonth".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": "string",
            "pattern": "^(19|20)[0-9]{2}(-(0[1-9]|1[0-2]))?$",
            "description": "2021 or 2021-03, exactly as precise as the source"
        })
    }
}

impl fmt::Display for YearMonth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.month {
            Some(month) => write!(f, "{:04}-{month:02}", self.year),
            None => write!(f, "{:04}", self.year),
        }
    }
}

impl From<YearMonth> for String {
    fn from(value: YearMonth) -> Self {
        value.to_string()
    }
}

impl TryFrom<String> for YearMonth {
    type Error = String;

    fn try_from(value: String) -> Result<Self, String> {
        let wrong = || format!("{value:?} is not a date: use 2021 or 2021-03");
        let (year, month) = match value.split_once('-') {
            Some((year, month)) if month.len() == 2 => {
                (year, Some(month.parse::<i8>().map_err(|_| wrong())?))
            }
            Some(_) => return Err(wrong()),
            None => (value.as_str(), None),
        };
        let year: i16 = year.parse().map_err(|_| wrong())?;
        if !(1900..=2100).contains(&year) || month.is_some_and(|m| !(1..=12).contains(&m)) {
            return Err(wrong());
        }
        Ok(Self { year, month })
    }
}

/// The end of a period.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum End {
    /// Still going on.
    Present,
    On(YearMonth),
}

const EN: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const IT: [&str; 12] = ["gen", "feb", "mar", "apr", "mag", "giu", "lug", "ago", "set", "ott", "nov", "dic"];

impl YearMonth {
    /// `Mar 2021` or `mar 2021`; the year alone when the month is unknown.
    pub fn print(self, lang: Lang) -> String {
        let names = match lang {
            Lang::En => EN,
            Lang::It => IT,
        };
        match self.month.and_then(|m| names.get(usize::try_from(m - 1).unwrap_or(12))) {
            Some(name) => format!("{name} {}", self.year),
            None => self.year.to_string(),
        }
    }

    fn index(self, default_month: i8) -> i32 {
        i32::from(self.year) * 12 + i32::from(self.month.unwrap_or(default_month)) - 1
    }
}

/// `Mar 2021 – Present`.
pub fn print_period(start: Option<YearMonth>, end: Option<End>, lang: Lang) -> Option<String> {
    let end = end.map(|e| match (e, lang) {
        (End::Present, Lang::En) => "Present".to_string(),
        (End::Present, Lang::It) => "Presente".to_string(),
        (End::On(date), _) => date.print(lang),
    });
    let start = start.map(|s| s.print(lang));
    match (start, end) {
        (Some(s), Some(e)) if s == e => Some(s),
        (Some(s), Some(e)) => Some(format!("{s} – {e}")),
        (one, other) => one.or(other),
    }
}

/// Months covered by at least one period. A period with only years counts from its shortest reading.
pub fn months_covered(periods: &[(YearMonth, End)], today: YearMonth) -> u32 {
    let mut ranges: Vec<(i32, i32)> = periods
        .iter()
        .filter_map(|(start, end)| {
            // "2019 – 2021" may be as short as December 2019 to January 2021: never claim more than that.
            let from = start.index(12);
            let to = match end {
                End::Present => today.index(1),
                End::On(date) => date.index(1),
            };
            (to >= from).then_some((from, to + 1))
        })
        .collect();
    ranges.sort_unstable();
    let mut total = 0;
    let mut reached = i32::MIN;
    for (from, to) in ranges {
        total += (to - from.max(reached)).max(0);
        reached = reached.max(to);
    }
    total.unsigned_abs()
}

/// Dates and "present" words found in a text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mentions {
    pub dates: Vec<YearMonth>,
    pub present: bool,
}

impl Mentions {
    /// True when the text states this date with at least the same precision.
    pub fn supports(&self, date: YearMonth) -> bool {
        self.dates.iter().any(|d| d.year == date.year && (date.month.is_none() || d.month == date.month))
    }
}

#[allow(clippy::expect_used, reason = "constant patterns covered by the tests of this module")]
fn rx(pattern: &str) -> Regex {
    Regex::new(pattern).expect("constant pattern")
}

static NAMED: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"(?iu)\b(jan(?:uary)?|feb(?:ruary|braio|br)?|mar(?:ch|zo)?|apr(?:il|ile)?|may|mag(?:gio)?|june?|giu(?:gno)?|july?|lug(?:lio)?|aug(?:ust)?|ago(?:sto)?|sept?(?:ember)?|set(?:t|tembre)?|oct(?:ober)?|ott(?:obre)?|nov(?:ember|embre)?|dec(?:ember)?|dic(?:embre)?|gen(?:naio)?)\.?,?(?:\s+(?:del|of))?\s*[’']?((?:19|20)?\d{2})\b",
    )
});
static NUMERIC: LazyLock<Regex> =
    LazyLock::new(|| rx(r"\b(?:\d{1,2}[/.])?(0?[1-9]|1[0-2])[/.]((?:19|20)\d{2})\b"));
static ISO: LazyLock<Regex> = LazyLock::new(|| rx(r"\b((?:19|20)\d{2})[-/.](0[1-9]|1[0-2])\b"));
static YEAR: LazyLock<Regex> = LazyLock::new(|| rx(r"\b((?:19|20)\d{2})\b"));
/// "2019-21" and "2019/21".
static SHORT_END: LazyLock<Regex> = LazyLock::new(|| rx(r"\b((?:19|20))(\d{2})\s*[-–/]\s*(\d{2})\b"));
/// Words with which people say that they are still studying.
static STUDYING: LazyLock<Regex> = LazyLock::new(|| {
    #[allow(clippy::expect_used, reason = "constant pattern covered by the tests of this module")]
    Regex::new(
        r"(?iu)\b(in progress|expected|due|studying|enrolled|candidate|undergraduate|working towards?|year \d of|(?:first|second|third|final)[- ]year (?:student|of)|frequento|frequentando|frequentante|sto ancora studiando|(?:primo|secondo|terzo|quarto|quinto|ultimo) anno|sto (?:studiando|seguendo|facendo)|seguo|iscritt[oa]|al momento|i['’]m doing|modules? left|previst[oa]|laureand[oa]|studente|studentessa|mi manca(?:no)?)\b",
    )
    .expect("constant pattern")
});

/// Whether a text says that a study is not over.
pub fn studying(text: &str) -> bool {
    STUDYING.is_match(text)
}

static PRESENT: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"(?iu)\b(present|current(?:ly)?|now|today|to date|ongoing|presente|oggi|in corso|attual(?:e|mente)|ad ora|tuttora)\b|[-–—]\s*$",
    )
});

/// Find the dates in a text, in English or Italian.
pub fn mentions(text: &str) -> Mentions {
    let mut dates = Vec::new();
    let mut push = |year: &str, month: Option<i8>| {
        let Ok(mut value) = year.parse::<i16>() else { return };
        if value < 100 {
            value += if value > 60 { 1900 } else { 2000 };
        }
        let date = YearMonth { year: value, month };
        if !dates.contains(&date) {
            dates.push(date);
        }
    };
    for c in NAMED.captures_iter(text) {
        push(&c[2], month_number(&c[1]));
    }
    for c in NUMERIC.captures_iter(text) {
        push(&c[2], c[1].parse().ok());
    }
    for c in ISO.captures_iter(text) {
        push(&c[1], c[2].parse().ok());
    }
    for c in SHORT_END.captures_iter(text) {
        // "2021-03" is a month; "2019-21" can only be a year.
        if c[3].parse::<i8>().is_ok_and(|n| n > 12) && c[3] > c[2] {
            push(&format!("{}{}", &c[1], &c[3]), None);
        }
    }
    for c in YEAR.captures_iter(text) {
        push(&c[1], None);
    }
    Mentions { dates, present: PRESENT.is_match(text) }
}

fn month_number(name: &str) -> Option<i8> {
    let prefix: String = name.to_lowercase().chars().take(3).collect();
    let find = |names: [&str; 12]| names.iter().position(|n| n.to_lowercase() == prefix);
    find(EN).or_else(|| find(IT)).and_then(|i| i8::try_from(i + 1).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ym(text: &str) -> YearMonth {
        YearMonth::try_from(text.to_string()).unwrap()
    }

    #[test]
    fn reads_the_usual_ways_to_write_a_period() {
        for (text, start, end) in [
            ("gen 2021 – dic 2023", "2021-01", "2023-12"),
            ("Gennaio 2021 - Dicembre 2023", "2021-01", "2023-12"),
            ("Jan. 2021 to December 2023", "2021-01", "2023-12"),
            ("01/2021 - 12/2023", "2021-01", "2023-12"),
            ("2021-01 / 2023-12", "2021-01", "2023-12"),
            ("Sett. 2019 - Ott ’20", "2019-09", "2020-10"),
            ("2019-21", "2019", "2021"),
        ] {
            let found = mentions(text);
            assert!(found.supports(ym(start)) && found.supports(ym(end)), "{text}: {found:?}");
        }
    }

    #[test]
    fn a_year_does_not_support_a_month() {
        let found = mentions("2021 – oggi");
        assert!(found.supports(ym("2021")));
        assert!(!found.supports(ym("2021-03")));
        assert!(found.present);
    }

    #[test]
    fn a_study_that_goes_on_is_said_in_many_ways() {
        for text in ["BA History, I'm doing it part-time", "Two modules left", "Laurea, mi mancano due esami"]
        {
            assert!(studying(text), "{text}");
        }
        assert!(!studying("BA History, 2012"));
    }

    #[test]
    fn overlapping_jobs_count_once() {
        let today = ym("2026-12");
        let a = (ym("2020-01"), End::On(ym("2021-12")));
        let b = (ym("2021-01"), End::On(ym("2022-12")));
        assert_eq!(months_covered(&[a], today), 24);
        assert_eq!(months_covered(&[a, b], today), 36);
        assert_eq!(months_covered(&[(ym("2019"), End::On(ym("2021")))], today), 14);
        assert_eq!(months_covered(&[(ym("2026-12"), End::Present)], today), 1);
    }

    #[test]
    fn prints_in_the_language_of_the_resume() {
        let period = (Some(ym("2021-01")), Some(End::Present));
        assert_eq!(print_period(period.0, period.1, Lang::En).unwrap(), "Jan 2021 – Present");
        assert_eq!(print_period(period.0, period.1, Lang::It).unwrap(), "gen 2021 – Presente");
        assert_eq!(print_period(Some(ym("2020")), Some(End::On(ym("2020"))), Lang::En).unwrap(), "2020");
    }

    #[test]
    fn rejects_impossible_dates() {
        for bad in ["2021-13", "21", "2021-1", "abc", "1800"] {
            assert!(YearMonth::try_from(bad.to_string()).is_err(), "{bad}");
        }
    }
}
