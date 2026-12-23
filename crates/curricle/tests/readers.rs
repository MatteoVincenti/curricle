//! Programs written by other people read the files: `pdftotext` in CI on Linux, `textutil` on macOS.
#![allow(clippy::unwrap_used, clippy::print_stderr, reason = "test code")]

mod common;

use common::Place;
use std::path::Path;
use std::process::Command;

/// What the program says that it read, without spaces: readers break lines in different places.
fn letters(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric() || "€@%+".contains(*c)).collect::<String>().to_lowercase()
}

fn read_with(program: &str, args: &[&str], file: &Path) -> Option<String> {
    let last: &[&str] = if program == "pdftotext" { &["-"] } else { &[] };
    let output = Command::new(program).args(args).arg(file).args(last).output().ok()?;
    assert!(output.status.success(), "{program}: {}", String::from_utf8_lossy(&output.stderr));
    Some(String::from_utf8(output.stdout).unwrap())
}

#[test]
fn other_programs_read_the_same_resume() {
    let pdf_required = std::env::var("CURRICLE_REQUIRE_PDFTOTEXT").is_ok_and(|v| !v.is_empty());
    if !pdf_required && !cfg!(target_os = "macos") {
        eprintln!("skipped: no other reader is expected here");
        return;
    }
    let place = Place::started();
    place.import();
    place.replay(|_| false);
    // A `.gitignore` stands beside the package, and the order of a folder is not the same everywhere.
    let mut entries =
        std::fs::read_dir(place.work().join("applications")).unwrap().map(|e| e.unwrap().path());
    let folder = entries.find(|p| p.is_dir()).unwrap();
    let resume = std::fs::read_to_string(folder.join("private/resume.md")).unwrap();
    let check = |name: &str, text: Option<String>| {
        let text = letters(&text.unwrap_or_else(|| panic!("the reader of the {name} is missing")));
        for line in resume.lines().filter(|l| !l.trim().is_empty()) {
            // Links and separators of Markdown are not in the page.
            for part in
                line.split(['|', '·', '[', ']', '(', ')', ',', '–']).map(letters).filter(|p| !p.is_empty())
            {
                assert!(text.contains(&part), "{name}: {part:?} of {line:?} was not read in {text}");
            }
        }
    };
    if pdf_required {
        check("PDF", read_with("pdftotext", &["-layout"], &folder.join("Giulia-Esempio-CV.pdf")));
    }
    if cfg!(target_os = "macos") {
        let args = ["-convert", "txt", "-stdout"];
        check("DOCX", read_with("textutil", &args, &folder.join("Giulia-Esempio-CV.docx")));
    }
}
