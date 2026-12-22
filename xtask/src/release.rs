//! What must hold before a version is published.

use crate::generate::{exists, version};
use crate::{Result, read, text};

const REQUIRED: [&str; 22] = [
    "README.md",
    "LICENSE-MIT",
    "LICENSE-APACHE",
    "THIRD-PARTY.md",
    "CONTRIBUTING.md",
    "SECURITY.md",
    "CODE_OF_CONDUCT.md",
    "CHANGELOG.md",
    "GOVERNANCE.md",
    "SUPPORT.md",
    "ROADMAP.md",
    "PRIVACY.md",
    "ARCHITECTURE.md",
    "AGENTS.md",
    "Cargo.lock",
    "rust-toolchain.toml",
    "deny.toml",
    ".github/CODEOWNERS",
    ".github/PULL_REQUEST_TEMPLATE.md",
    ".github/dependabot.yml",
    ".github/workflows/ci.yml",
    ".github/workflows/release.yml",
];

pub(crate) fn run() -> Result {
    let version = version()?;
    let mut problems: Vec<String> =
        REQUIRED.iter().filter(|f| !exists(f)).map(|f| format!("{f} is missing")).collect();
    if !read("CHANGELOG.md").unwrap_or_default().contains(&format!("## [{version}]")) {
        problems.push(format!("CHANGELOG.md has no section [{version}]"));
    }
    let manifest = read("Cargo.toml")?;
    for name in ["text", "core", "ingest", "render"] {
        if !manifest.contains(&format!(
            "curricle-{name} = {{ path = \"crates/curricle-{name}\", version = \"={version}\" }}"
        )) {
            problems.push(format!("Cargo.toml does not pin curricle-{name} to ={version}"));
        }
    }
    // The licence travels with every package, and so do prompts, rules, fonts and templates.
    for name in ["curricle-text", "curricle-core", "curricle-ingest", "curricle-render", "curricle"] {
        let list =
            text(env!("CARGO"), &["package", "--list", "--allow-dirty", "-p", name]).unwrap_or_else(|e| {
                problems.push(format!("{name}: {e}"));
                String::new()
            });
        for file in ["LICENSE-MIT", "LICENSE-APACHE", "README.md"] {
            if !list.lines().any(|l| l == file) {
                problems.push(format!("{name}: {file} is not in the package"));
            }
        }
        if let Some(stray) = list.lines().find(|l| l.contains(".career") || l.ends_with(".log")) {
            problems.push(format!("{name}: {stray} must not be published"));
        }
    }
    if problems.is_empty() {
        println!("release-check ok: {version}");
        Ok(())
    } else {
        Err(format!("release-check failed\n{}", problems.join("\n")))
    }
}
