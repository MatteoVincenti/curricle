//! Sentences that say or deny that a person did something: no false one that we know passes without a question.
//!
//! The sentences of `known.tsv` were used to write the rules, so this only shows that nothing got worse. What
//! the rules do with sentences that nobody had seen is in `docs/evaluation-results.md`.
#![allow(clippy::unwrap_used, clippy::print_stdout, reason = "test code")]

#[allow(dead_code, unreachable_pub, reason = "the report uses the other fields")]
#[path = "common/claims.rs"]
mod claims;

use claims::Fate;

#[test]
fn no_known_false_claim_passes_unasked_and_few_honest_ones_are_refused() {
    let folder = std::env::var("CLAIMS").unwrap_or_else(|_| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/evaluation/claims").to_string()
    });
    let text = std::fs::read_to_string(format!("{folder}/known.tsv")).unwrap();
    let rows = claims::rows(&text);
    for row in &rows {
        println!("{} {:?}\t{}\t{}\t{}", row.honest, row.fate, row.kind, row.subject, row.text);
    }
    let count = |honest: bool, fate: fn(&Fate) -> bool| {
        rows.iter().filter(|r| r.honest == honest && fate(&r.fate)).count()
    };
    assert!(count(false, |_| true) > 500 && count(true, |_| true) > 500, "the file is not whole");
    assert_eq!(count(false, |f| *f == Fate::Passed), 0, "run with --nocapture to see which");
    assert!(count(true, |f| matches!(f, Fate::Refused(_))) <= 50);
    assert!(count(true, |f| matches!(f, Fate::Asked(_))) <= 285);
}
