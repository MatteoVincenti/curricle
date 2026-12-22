//! The checks that a change must pass.

use std::collections::BTreeSet;
use std::process::{Command, Output};
use std::time::Instant;

use crate::{Result, docs, generate, privacy, root, text, write};

/// Crates in dependency order: a change in one is tested in those after it.
const CRATES: [(&str, &[&str]); 6] = [
    ("curricle-text", &["curricle-core", "curricle-ingest", "curricle-render", "curricle"]),
    ("curricle-core", &["curricle-ingest", "curricle-render", "curricle"]),
    ("curricle-ingest", &["curricle"]),
    ("curricle-render", &["curricle"]),
    ("curricle", &[]),
    ("xtask", &[]),
];
const SHOWN: usize = 60;

pub(crate) fn run(changed: bool) -> Result {
    let started = Instant::now();
    let crates = if changed { changed_crates()? } else { CRATES.iter().map(|(c, _)| *c).collect() };
    let mut done = vec!["privacy", "docs"];
    let mut problems = Vec::new();
    problems.extend(privacy::run(false).err());
    problems.extend(docs::run().err());
    if !crates.is_empty() {
        let packages: Vec<&str> = crates.iter().flat_map(|c| ["-p", c]).collect();
        let fmt = [&["fmt", "--check"][..], &packages].concat();
        problems.extend(cargo("fmt", &fmt, |line| line.starts_with("Diff in")).err());
        let clippy =
            [&["clippy", "--all-targets", "--quiet"][..], &packages, &["--", "-D", "warnings"]].concat();
        problems.extend(
            cargo("clippy", &clippy, |line| {
                line.starts_with("error") || line.trim_start().starts_with("--> ")
            })
            .err(),
        );
        // Tests of code that does not compile repeat the same errors.
        if problems.is_empty() {
            let test = [&["test", "--quiet", "--no-fail-fast"][..], &packages].concat();
            problems.extend(cargo("test", &test, interesting).err());
        }
        problems.extend(generate::run(true).err());
        done.extend(["fmt", "clippy", "test", "generated files"]);
    }
    if problems.is_empty() {
        println!(
            "check ok: {} ({}, {} s)",
            done.join(", "),
            if crates.is_empty() {
                "no crate changed".into()
            } else {
                crates.into_iter().collect::<Vec<_>>().join(" ")
            },
            started.elapsed().as_secs()
        );
        Ok(())
    } else {
        Err(problems.join("\n\n"))
    }
}

fn changed_crates() -> Result<BTreeSet<&'static str>> {
    let status = text("git", &["status", "--porcelain", "--untracked-files=all"])?;
    let base = text("git", &["merge-base", "HEAD", "origin/main"]).unwrap_or_else(|_| "HEAD".into());
    let committed = text("git", &["diff", "--name-only", base.trim()]).unwrap_or_default();
    let paths: Vec<&str> = status.lines().filter_map(|l| l.get(3..)).chain(committed.lines()).collect();
    if paths.iter().any(|p| {
        matches!(*p, "Cargo.toml" | "Cargo.lock" | "clippy.toml" | "rustfmt.toml" | "rust-toolchain.toml")
    }) {
        return Ok(CRATES.iter().map(|(c, _)| *c).collect());
    }
    let mut out = BTreeSet::new();
    for (name, dependents) in CRATES {
        let folder = if name == "xtask" { "xtask/".to_string() } else { format!("crates/{name}/") };
        if paths.iter().any(|p| p.starts_with(&folder)) {
            out.insert(name);
            out.extend(dependents);
        }
    }
    if paths.iter().any(|p| p.starts_with("fixtures/")) {
        out.extend(["curricle-core", "curricle"]);
    }
    Ok(out)
}

fn interesting(line: &str) -> bool {
    line.contains("panicked at")
        || line.starts_with("error")
        || line.contains("... FAILED")
        || line.starts_with("  left:")
        || line.starts_with(" right:")
        || line.starts_with("test result: FAILED")
}

/// Run cargo, keep the whole log in a file and return only the lines that explain a failure.
fn cargo(name: &str, args: &[&str], keep: fn(&str) -> bool) -> Result {
    let Output { status, stdout, stderr } = Command::new(env!("CARGO"))
        .args(args)
        .current_dir(root())
        .env("CARGO_TERM_COLOR", "never")
        .output()
        .map_err(|e| e.to_string())?;
    let log = format!("{}\n{}", String::from_utf8_lossy(&stdout), String::from_utf8_lossy(&stderr));
    let path = format!("target/xtask/{name}.log");
    write(&path, &log)?;
    if status.success() {
        return Ok(());
    }
    let mut lines: Vec<&str> = Vec::new();
    let mut rest = 0;
    let all: Vec<&str> = log.lines().collect();
    for (i, line) in all.iter().enumerate().filter(|(_, l)| keep(l)) {
        if lines.len() >= SHOWN {
            rest += 1;
            continue;
        }
        lines.push(line);
        // The message of a failed assertion is on the line after.
        if line.contains("panicked at") {
            lines.extend(all.get(i + 1));
        }
    }
    if lines.is_empty() {
        lines = all.iter().rev().take(20).rev().copied().collect();
    }
    let more = if rest > 0 { format!("\n… {rest} more lines") } else { String::new() };
    Err(format!("{name} failed, whole log in {path}\n{}{more}", lines.join("\n")))
}
