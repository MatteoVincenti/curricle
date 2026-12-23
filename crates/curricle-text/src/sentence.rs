//! Split text into the units that a quote is widened to: sentences and list items.

use std::ops::Range;

/// Words whose final dot does not end a sentence.
const ABBREVIATIONS: &[&str] = &[
    "s.r.l", "s.p.a", "s.n.c", "s.a.s", "dott", "dr", "ing", "prof", "avv", "sig", "mr", "mrs", "ms", "inc",
    "ltd", "co", "corp", "e.g", "i.e", "es", "ecc", "etc", "approx", "avg", "incl", "excl", "dept", "scad",
    "sez", "ca", "no", "nr", "vs", "gen", "feb", "mar", "apr", "mag", "giu", "lug", "ago", "set", "ott",
    "nov", "dic", "jan", "jun", "jul", "aug", "sep", "sept", "oct", "dec", "art", "pag", "tel", "rif", "ref",
    "ph.d", "m.sc", "b.sc", "st",
];

/// Byte ranges of the sentences and list items of a text, without surrounding whitespace.
pub fn units(text: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut offset = 0;
    let mut paragraph: Option<Range<usize>> = None;
    for line in text.split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        let body = line.trim();
        if body.is_empty() {
            flush(text, &mut paragraph, &mut out);
            continue;
        }
        if starts_item(body) || !continues(text, paragraph.as_ref(), body) {
            flush(text, &mut paragraph, &mut out);
        }
        let from = paragraph.as_ref().map_or(start, |p| p.start);
        paragraph = Some(from..offset);
    }
    flush(text, &mut paragraph, &mut out);
    out
}

/// The smallest range of whole units that covers `span`.
pub fn widen(text: &str, span: Range<usize>) -> Range<usize> {
    let mut wide = span.clone();
    for unit in units(text) {
        if unit.start < span.end && unit.end > span.start {
            wide.start = wide.start.min(unit.start);
            wide.end = wide.end.max(unit.end);
        }
    }
    wide
}

fn starts_item(line: &str) -> bool {
    let first = line.chars().next().unwrap_or(' ');
    if matches!(first, '•' | '●' | '▪' | '◦' | '‣' | '·' | '#' | '|') {
        return true;
    }
    if matches!(first, '-' | '*' | '+' | '–' | '—') {
        return line.chars().nth(1).is_some_and(char::is_whitespace);
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    (1..=2).contains(&digits)
        && matches!(line.chars().nth(digits), Some('.' | ')'))
        && line.chars().nth(digits + 1).is_some_and(char::is_whitespace)
}

/// A line belongs to the paragraph above only when it looks like wrapped prose.
fn continues(text: &str, paragraph: Option<&Range<usize>>, line: &str) -> bool {
    let Some(p) = paragraph else { return true };
    let above = text[p.clone()].trim_end();
    if above.lines().next().is_some_and(|l| l.trim_start().starts_with('#')) {
        return false;
    }
    let last = above.lines().last().unwrap_or("").chars().count();
    let starts_lower = line
        .chars()
        .next()
        .is_some_and(|c| c.is_lowercase() || c.is_ascii_digit() || matches!(c, '(' | '%' | '€'));
    let open = !above.ends_with(['.', '!', '?', ':', ';']);
    (open && starts_lower) || last >= 60
}

fn flush(text: &str, paragraph: &mut Option<Range<usize>>, out: &mut Vec<Range<usize>>) {
    let Some(p) = paragraph.take() else { return };
    let body = &text[p.clone()];
    let mut from = 0;
    let bytes: Vec<(usize, char)> = body.char_indices().collect();
    for (i, &(at, c)) in bytes.iter().enumerate() {
        if !matches!(c, '.' | '!' | '?') {
            continue;
        }
        let next = bytes.get(i + 1).map(|x| x.1);
        let after = bytes[i + 1..].iter().map(|x| x.1).find(|c| !c.is_whitespace());
        let boundary = next.is_none_or(char::is_whitespace)
            && after.is_none_or(|a| !a.is_lowercase())
            && !(c == '.' && ends_with_abbreviation(&body[from..at]));
        if boundary {
            push(text, p.start + from..p.start + at + c.len_utf8(), out);
            from = at + c.len_utf8();
        }
    }
    push(text, p.start + from..p.end, out);
}

fn push(text: &str, range: Range<usize>, out: &mut Vec<Range<usize>>) {
    let part = &text[range.clone()];
    let trimmed = part.trim();
    if trimmed.is_empty() {
        return;
    }
    let start = range.start + (part.len() - part.trim_start().len());
    out.push(start..start + trimmed.len());
}

fn ends_with_abbreviation(before: &str) -> bool {
    let word = before
        .rsplit(char::is_whitespace)
        .next()
        .unwrap_or("")
        .trim_start_matches(['(', '«', '"'])
        .to_lowercase();
    // A list number ("1.") is not the end of a sentence.
    ABBREVIATIONS.contains(&word.as_str())
        || word.chars().count() == 1
        || (before.trim().len() == word.len() && !word.is_empty() && word.chars().all(|c| c.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn split(text: &str) -> Vec<&str> {
        units(text).into_iter().map(|r| &text[r]).collect()
    }

    #[test]
    fn splits_sentences_but_not_company_forms() {
        assert_eq!(
            split("Lavoro in Esempio S.r.l. dal 2021. Ho guidato 5 persone. No: ho aiutato."),
            ["Lavoro in Esempio S.r.l. dal 2021.", "Ho guidato 5 persone.", "No: ho aiutato."]
        );
    }

    #[test]
    fn list_items_stand_alone_and_wrapped_lines_join() {
        let text = "Acme\nLead Engineer\n- Led the move to Kubernetes for\n  14 services\n- Did not manage budgets\n";
        assert_eq!(
            split(text),
            [
                "Acme",
                "Lead Engineer",
                "- Led the move to Kubernetes for\n  14 services",
                "- Did not manage budgets"
            ]
        );
    }

    #[test]
    fn widening_reveals_a_negation_left_out_of_the_quote() {
        let text = "I did not manage the budget of 2 million. I wrote code.";
        let at = text.find("manage the budget").unwrap();
        assert_eq!(&text[widen(text, at..at + 17)], "I did not manage the budget of 2 million.");
    }

    proptest::proptest! {
        #[test]
        fn ranges_are_valid_and_ordered(text in "[a-zA-Z0-9àè.!?•\\- \n]{0,200}") {
            let mut last = 0;
            for r in units(&text) {
                proptest::prop_assert!(r.start >= last && r.end <= text.len());
                proptest::prop_assert!(text.get(r.clone()).is_some());
                last = r.end;
            }
        }
    }
}
