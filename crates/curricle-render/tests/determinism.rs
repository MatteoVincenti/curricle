//! The same document gives the same bytes, also in another process.

// Helpers outside `#[test]` functions fail a test the same way.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::*;
use curricle_core::print::{Paper, PrintDoc, Template};
use sha2::{Digest, Sha256};

const CHILD: &str = "CURRICLE_HASHES";

fn hashes() -> String {
    let mut out = String::new();
    for template in Template::ALL {
        let doc = italian(template, Paper::A4);
        for bytes in [curricle_render::pdf(&doc).unwrap().bytes, curricle_render::docx(&doc).unwrap()] {
            out += &Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect::<String>();
            out.push('\n');
        }
    }
    out
}

#[test]
fn same_bytes_twice_and_in_another_process() {
    let here = hashes();
    if let Ok(path) = std::env::var(CHILD) {
        std::fs::write(path, here).unwrap();
        return;
    }
    assert_eq!(hashes(), here);
    let path =
        std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("hashes-{}", std::process::id()));
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "same_bytes_twice_and_in_another_process"])
        .env(CHILD, &path)
        .status()
        .unwrap();
    assert!(status.success());
    let there = std::fs::read_to_string(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    assert_eq!(there, here);
}

/// The second entry of the trailer's `/ID` identifies the content.
fn identifier(bytes: &[u8]) -> String {
    let raw = String::from_utf8_lossy(bytes);
    let at = raw.rfind("/ID").unwrap();
    raw[at..].split(']').next().unwrap().to_owned()
}

#[test]
fn other_content_gets_another_identifier() {
    let doc = english(Template::Classic, Paper::A4);
    let mut other = doc.clone();
    // Same title and author: only the content differs.
    other.headline = Some("Engineer".into());
    let id = |d: &PrintDoc| identifier(&curricle_render::pdf(d).unwrap().bytes);
    assert_eq!(id(&doc), id(&doc.clone()));
    assert_ne!(id(&doc), id(&other));
}
