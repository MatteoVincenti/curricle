//! Nothing personal enters the repository: no private paths, no real contacts, no unknown documents.

use std::path::Path;

use regex::Regex;

use crate::{Result, files, output, root, text};

/// Folders of invented people. Every document outside them is refused.
const SYNTHETIC: [&str; 2] = ["fixtures/", "docs/examples/"];
const DOCUMENTS: [&str; 8] = ["pdf", "docx", "doc", "odt", "rtf", "pages", "xlsx", "zip"];
/// Domains that nobody can own, or that belong to projects this repository names.
const DOMAINS: [&str; 9] = [
    "example.com",
    "example.org",
    "example.net",
    "example.it",
    "example",
    "test",
    "invalid",
    "users.noreply.github.com",
    "anthropic.com",
];

pub(crate) fn run(staged: bool) -> Result {
    let list = if staged {
        text("git", &["diff", "--cached", "--name-only", "--diff-filter=ACMR", "-z"])?
            .split('\0')
            .filter(|f| !f.is_empty())
            .map(Into::into)
            .collect()
    } else {
        files()?
    };
    let rules = [
        ("path of a home folder", r"(?:/Users/|/home/|C:\\Users\\)[A-Za-z0-9._-]+"),
        ("reference to a private journal", r"\b(?:JRN|AGT|TST|DSG|SEC|OPS)-[0-9]{2,}\b"),
        (
            "private key or token",
            r"-----BEGIN [A-Z ]*PRIVATE KEY-----|\bgh[pousr]_[A-Za-z0-9]{30,}\b|\bsk-[A-Za-z0-9_-]{24,}\b|\bnpm_[A-Za-z0-9]{30,}\b",
        ),
    ];
    let rules: Vec<(&str, Regex)> = rules
        .iter()
        .map(|(n, r)| Regex::new(r).map(|r| (*n, r)))
        .collect::<std::result::Result<_, _>>()
        .map_err(|e| e.to_string())?;
    let email =
        Regex::new(r"[A-Za-z0-9._%+-]+@([A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)+)").map_err(|e| e.to_string())?;
    let mut problems = Vec::new();
    for path in list {
        let name = path.to_string_lossy().replace('\\', "/");
        let extension = path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_lowercase();
        if DOCUMENTS.contains(&extension.as_str()) && !SYNTHETIC.iter().any(|s| name.starts_with(s)) {
            problems.push(format!("{name}: a document outside the synthetic fixtures"));
        }
        if name.split('/').any(|p| p == ".career") {
            problems.push(format!("{name}: part of a workspace"));
        }
        let Some(content) = content(&path, staged)? else { continue };
        for (i, line) in content.lines().enumerate() {
            for (what, rule) in &rules {
                if let Some(hit) = rule.find(line).filter(|h| !allowed(h.as_str())) {
                    problems.push(format!("{name}:{}: {what}: {}", i + 1, hit.as_str()));
                }
            }
            for hit in email.captures_iter(line) {
                let domain = hit[1].to_lowercase();
                if !DOMAINS.iter().any(|d| domain == *d || domain.ends_with(&format!(".{d}"))) {
                    problems.push(format!("{name}:{}: email address: {}", i + 1, &hit[0]));
                }
            }
        }
    }
    if problems.is_empty() { Ok(()) } else { Err(format!("privacy failed\n{}", problems.join("\n"))) }
}

/// Invented home folders that tests and documents use.
fn allowed(hit: &str) -> bool {
    ["/Users/example", "/home/example", "/home/runner", "/Users/runner"].iter().any(|a| hit.starts_with(a))
}

/// The text of a file, from the index when the commit is about to take it. Binary files have none.
fn content(path: &Path, staged: bool) -> Result<Option<String>> {
    let bytes = if staged {
        output("git", &["show", &format!(":{}", path.to_string_lossy().replace('\\', "/"))])?.stdout
    } else {
        std::fs::read(root().join(path)).map_err(|e| e.to_string())?
    };
    Ok(String::from_utf8(bytes).ok())
}
