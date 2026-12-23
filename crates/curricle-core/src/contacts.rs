//! Contacts and personal identifiers: found by the engine, hidden from the agent, inserted by the engine.

use std::collections::HashSet;
use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use crate::model::ContactField;

/// A contact found in a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub field: ContactField,
    pub value: String,
    pub span: Range<usize>,
}

#[allow(clippy::expect_used, reason = "constant patterns covered by the tests of this module")]
fn rx(pattern: &str) -> Regex {
    Regex::new(pattern).expect("constant pattern")
}

static EMAIL: LazyLock<Regex> =
    LazyLock::new(|| rx(r"(?i)\b[a-z0-9._%+-]+@[a-z0-9-]+(?:\.[a-z0-9-]+)*\.[a-z]{2,24}\b"));
static PHONE: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"(?:(?:\+|\b00)\d{1,3}[ ./-]?(?:\(\d{1,4}\)[ ./-]?)?\d{2,4}(?:[ ./-]?\d{2,4}){1,4}\b|\b(?:0\d{1,3}|3\d{2})[ ./-]\d{3,4}[ ./-]?\d{3,4}\b|\b3\d{9}\b|(?:\(\d{3}\) ?|\b\d{3}[-.])\d{3}[-.]\d{4}\b)",
    )
});
static LINK: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r#"(?i)\b(?:https?://[^\s<>()"'«»]+|(?:www\.|(?:[a-z]{2,3}\.)?linkedin\.com/|github\.com/|gitlab\.com/)[^\s<>()"'«»|,;]+)"#,
    )
});
/// Italian tax code.
static TAX_CODE: LazyLock<Regex> =
    LazyLock::new(|| rx(r"(?i)\b[a-z]{6}\d{2}[a-ehlmprst]\d{2}[a-z]\d{3}[a-z]\b"));
static IBAN: LazyLock<Regex> =
    LazyLock::new(|| rx(r"\b[A-Z]{2}\d{2}(?: ?[A-Z0-9]{4}){3,7}(?: ?[A-Z0-9]{1,3})?\b"));

/// Find emails, phone numbers and links, in order.
pub fn find(text: &str) -> Vec<Hit> {
    let mut out: Vec<Hit> = Vec::new();
    for (field, pattern) in
        [(ContactField::Email, &EMAIL), (ContactField::Link, &LINK), (ContactField::Phone, &PHONE)]
    {
        let found = pattern.find_iter(text).filter_map(|m| {
            let value = m.as_str().trim_end_matches(['.', ',', ';', ':', ')']);
            let span = m.start()..m.start() + value.len();
            let fine = field != ContactField::Phone || plausible_phone(value);
            fine.then(|| Hit { field, value: value.to_string(), span })
        });
        out = merge(out, found);
    }
    out
}

/// Join two lists that are in the order of the text; a new hit that overlaps a kept one is left out.
///
/// Both lists are walked once: a hostile document can hold a hundred thousand numbers.
fn merge(kept: Vec<Hit>, new: impl Iterator<Item = Hit>) -> Vec<Hit> {
    let mut out = Vec::with_capacity(kept.len());
    let mut kept = kept.into_iter().peekable();
    for hit in new {
        while let Some(before) = kept.next_if(|k| k.span.end <= hit.span.start) {
            out.push(before);
        }
        if kept.peek().is_none_or(|k| k.span.start >= hit.span.end) {
            out.push(hit);
        }
    }
    out.extend(kept);
    out
}

/// Most contacts kept from one document: a list of thousands is not the contacts of one person.
pub const MAX_PER_DOCUMENT: usize = 200;

/// The first contacts of a text, each value once, and how many other values were left out.
pub fn distinct(text: &str) -> (Vec<Hit>, usize) {
    let mut seen = HashSet::new();
    let mut hits: Vec<Hit> = find(text).into_iter().filter(|h| seen.insert(h.value.clone())).collect();
    let left_out = hits.len().saturating_sub(MAX_PER_DOCUMENT);
    hits.truncate(MAX_PER_DOCUMENT);
    (hits, left_out)
}

fn plausible_phone(value: &str) -> bool {
    let digits = value.chars().filter(char::is_ascii_digit).count();
    // "01.2021 - 12.2023" style dates have years in them.
    (8..=15).contains(&digits) && !crate::dates::mentions(value).dates.iter().any(|d| d.month.is_some())
}

/// Replace contacts and identifiers, so that the agent never needs to read them.
pub fn mask(text: &str) -> String {
    let mut spans: Vec<(Range<usize>, &str)> = find(text)
        .into_iter()
        .map(|h| {
            (
                h.span,
                match h.field {
                    ContactField::Email => "[email]",
                    ContactField::Phone => "[phone]",
                    _ => "[link]",
                },
            )
        })
        .collect();
    for (pattern, label) in [(&TAX_CODE, "[tax code]"), (&IBAN, "[iban]")] {
        spans.extend(pattern.find_iter(text).map(|m| (m.range(), label)));
    }
    spans.sort_by_key(|(s, _)| s.start);
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for (span, label) in spans {
        if span.start < at {
            continue;
        }
        out.push_str(&text[at..span.start]);
        out.push_str(label);
        at = span.end;
    }
    out.push_str(&text[at..]);
    out
}

/// Enough of a contact for its owner to recognise it: `gi…@example.com`, `…4567`.
pub fn hint(field: ContactField, value: &str) -> String {
    match field {
        ContactField::Email => match value.split_once('@') {
            Some((user, host)) => format!("{}…@{host}", user.chars().take(2).collect::<String>()),
            None => "…".to_string(),
        },
        ContactField::Phone => {
            let digits: Vec<char> = value.chars().filter(char::is_ascii_digit).collect();
            format!("…{}", digits[digits.len().saturating_sub(4)..].iter().collect::<String>())
        }
        _ => value.to_string(),
    }
}

/// Bring a link to the only form that a resume may carry: https, a host, no credentials, no tracking.
pub fn link(value: &str) -> Option<String> {
    let rest = value.trim().trim_start_matches("https://").trim_start_matches("http://");
    let rest = rest.split(['?', '#']).next()?.trim_end_matches('/');
    let host = rest.split('/').next()?;
    let fine = host.contains('.')
        && !host.contains('@')
        && !host.contains(':')
        && !rest.contains(char::is_whitespace)
        && rest.chars().all(|c| c.is_alphanumeric() || "-._~/%+=&,!$'*;".contains(c));
    fine.then(|| format!("https://{rest}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_and_hides_contacts() {
        let text = "Giulia, giulia@example.com, +39 02 0000 0000 | 333 000 0000 | linkedin.com/in/giulia-esempio, CF XMPGLI85A41F205X";
        let kinds: Vec<_> = find(text).into_iter().map(|h| h.field).collect();
        assert_eq!(
            kinds,
            [ContactField::Email, ContactField::Phone, ContactField::Phone, ContactField::Link]
        );
        assert_eq!(mask(text), "Giulia, [email], [phone] | [phone] | [link], CF [tax code]");
    }

    #[test]
    fn periods_and_amounts_are_not_phones() {
        for text in [
            "2019 - 2021",
            "01/2020 - 12/2023",
            "1.200.000 €",
            "from 10 000 to 20 000 users",
            "2018-2020-2022",
        ] {
            assert!(find(text).is_empty(), "{text}: {:?}", find(text));
        }
    }

    #[test]
    fn a_hundred_thousand_numbers_are_read_once_and_capped() {
        let text: String = (0..100_000).map(|i| format!("+39 333 {i:07}\n")).collect();
        let started = std::time::Instant::now();
        let (hits, left_out) = distinct(&text);
        assert!(started.elapsed().as_secs() < 30, "{:?}", started.elapsed());
        assert_eq!((hits.len(), left_out), (MAX_PER_DOCUMENT, 100_000 - MAX_PER_DOCUMENT));
        assert_eq!(distinct("333 000 0000, 333 000 0000").0.len(), 1);
    }

    #[test]
    fn an_email_inside_a_link_is_reported_once() {
        let text = "https://example.com/?to=giulia@example.com and 333 000 0000";
        let spans: Vec<_> = find(text).into_iter().map(|h| h.field).collect();
        assert_eq!(spans, [ContactField::Email, ContactField::Phone]);
    }

    #[test]
    fn hints_do_not_give_the_value_away() {
        assert_eq!(hint(ContactField::Email, "giulia@example.com"), "gi…@example.com");
        assert_eq!(hint(ContactField::Phone, "+39 02 0000 1234"), "…1234");
    }

    #[test]
    fn links_are_cleaned_or_refused() {
        assert_eq!(link("http://example.com/me/?utm_source=x").unwrap(), "https://example.com/me");
        for bad in [
            "javascript:alert(1)",
            "https://user:pw@example.com",
            "file:///etc/passwd",
            "localhost",
            "https://example.com:8080/",
        ] {
            assert!(link(bad).is_none(), "{bad}");
        }
    }
}
