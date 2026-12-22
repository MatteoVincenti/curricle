//! No input may panic a reader or get past its limits.

#![allow(clippy::unwrap_used, clippy::panic)]

mod fixtures;

use curricle_ingest::{Limits, detect, read, second_reader};
use proptest::prelude::*;

const NAMES: &[&str] =
    &["a.pdf", "a.docx", "a.html", "a.md", "a.txt", "a.json", "a.yaml", "a.toml", "Skills.csv", "a"];

fn limits() -> Limits {
    Limits {
        max_bytes: 1 << 16,
        max_unpacked: 1 << 18,
        max_entries: 20,
        max_ratio: 200,
        max_pages: 4,
        max_text: 4096,
    }
}

fn samples() -> Vec<(&'static str, Vec<u8>)> {
    let page = fixtures::show(50, 700, 12, "Ada Example");
    let paragraph = "<w:p><w:r><w:t>Ada Example</w:t></w:r></w:p>";
    vec![
        ("a.pdf", fixtures::pdf(&[&page])),
        ("a.docx", fixtures::docx(paragraph)),
        (
            "a.html",
            b"<html><body><h1>Ada</h1><p hidden>a b c d</p><ul><li>x</li></ul></body></html>".to_vec(),
        ),
        ("a.md", b"# Ada <!-- note -->\n```\ncode\n```\n".to_vec()),
        ("a.json", br#"{"basics":{"name":"Ada"},"work":[{"position":"x"}]}"#.to_vec()),
        ("a.yaml", b"a: &x [1, 2]\nb: *x\n".to_vec()),
        ("a.toml", b"[t]\nd = 2020-01-01\n".to_vec()),
        ("Positions.csv", b"Company Name,Title,Started On\nx,y,z\n".to_vec()),
    ]
}

fn check(name: &str, bytes: &[u8]) {
    let limits = limits();
    let _ = detect(name, bytes);
    if let Ok(out) = read(name, bytes, &limits) {
        assert!(out.text.len() <= limits.max_text);
        assert!(out.pages.len() <= limits.max_pages);
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 256, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn random_bytes(name in prop::sample::select(NAMES), bytes in prop::collection::vec(any::<u8>(), 0..2048)) {
        check(name, &bytes);
    }

    #[test]
    fn random_bytes_behind_a_header(
        head in prop::sample::select(&["%PDF-1.7\n", "PK\u{3}\u{4}", "<html>", "{", "\u{FEFF}"][..]),
        tail in prop::collection::vec(any::<u8>(), 0..2048),
    ) {
        let bytes = [head.as_bytes(), &tail].concat();
        check("a.docx", &bytes);
        check("a.pdf", &bytes);
    }

    #[test]
    fn mutated_files(
        which in 0..8usize,
        edits in prop::collection::vec((any::<prop::sample::Index>(), any::<u8>()), 1..8),
        cut in any::<prop::sample::Index>(),
        truncate in any::<bool>(),
    ) {
        let (name, mut bytes) = samples().swap_remove(which);
        for (at, value) in edits {
            let at = at.index(bytes.len());
            bytes[at] = value;
        }
        if truncate {
            bytes.truncate(cut.index(bytes.len()));
        }
        check(name, &bytes);
        if which == 0 {
            let _ = second_reader(&bytes, &limits());
        }
    }
}
