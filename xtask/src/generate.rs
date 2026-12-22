//! Files written from other files. `check` fails when one of them is behind.

use std::fmt::Write as _;

use regex::Regex;
use serde_json::{Value, json};

use crate::{Result, files, output, read, root, text, write};

const SKILL: &str = "crates/curricle/assets/skill/SKILL.md";
const PLUGIN: &str = "plugin/skills/curricle-resume/SKILL.md";

pub(crate) fn run(only_check: bool) -> Result {
    let mut wanted = vec![("docs/map.md".to_string(), map()?), (PLUGIN.to_string(), read(SKILL)?)];
    for name in ["curricle-text", "curricle-core", "curricle-ingest", "curricle-render", "curricle"] {
        for licence in ["LICENSE-MIT", "LICENSE-APACHE"] {
            wanted.push((format!("crates/{name}/{licence}"), read(licence)?));
        }
    }
    wanted.extend(manifests()?);
    wanted.extend(schemas()?);
    let mut behind = Vec::new();
    for (path, content) in wanted {
        if read(&path).is_ok_and(|c| c == content) {
            continue;
        }
        if only_check {
            behind.push(path);
        } else {
            write(&path, &content)?;
            println!("wrote {path}");
        }
    }
    if behind.is_empty() {
        Ok(())
    } else {
        Err(format!("behind their source, run `cargo xtask generate`:\n{}", behind.join("\n")))
    }
}

pub(crate) fn version() -> Result<String> {
    let cargo = read("Cargo.toml")?;
    let line =
        cargo.lines().find_map(|l| l.strip_prefix("version = \"")).ok_or("Cargo.toml has no version")?;
    Ok(line.trim_end_matches('"').to_string())
}

/// One line for each source file: what it is for, taken from its own first sentence.
fn map() -> Result<String> {
    let mut out = String::from(
        "# Map of the code\n\nWritten by `cargo xtask generate` from the first sentence of each file. Read it before you open files.\n",
    );
    let mut folder = String::new();
    for file in files()? {
        let name = file.to_string_lossy().replace('\\', "/");
        let source = name.starts_with("crates/") || name.starts_with("xtask/");
        if !source || !name.ends_with(".rs") || name.contains("/fixtures/") {
            continue;
        }
        let (parent, short) = name.rsplit_once('/').unwrap_or(("", &name));
        if parent != folder {
            folder = parent.to_string();
            let _ = write!(out, "\n**{folder}/**\n");
        }
        let text = read(&file)?;
        let doc: String = text
            .lines()
            .take_while(|l| l.starts_with("//!"))
            .map(|l| l.trim_start_matches("//!").trim())
            .collect::<Vec<_>>()
            .join(" ");
        let first = doc.split_inclusive(". ").next().unwrap_or_default().trim().trim_end_matches('.');
        // A line count would be behind after every change; the warning is enough to read in parts.
        let long = if text.lines().count() > 700 { " (long)" } else { "" };
        let _ = writeln!(out, "- `{short}`{long}: {first}");
    }
    Ok(out)
}

fn manifests() -> Result<Vec<(String, String)>> {
    let version = version()?;
    let about = "Guides you from scattered career documents to a resume whose every sentence has a source. Needs the curricle command.";
    let repository = "https://github.com/MatteoVincenti/curricle";
    let plugin = json!({
        "name": "curricle",
        "version": version,
        "description": about,
        "author": { "name": "Curricle contributors" },
        "homepage": repository,
        "repository": repository,
        "license": "MIT OR Apache-2.0",
        "keywords": ["resume", "cv", "career"],
    });
    let marketplace = json!({
        "name": "curricle",
        "owner": { "name": "Curricle contributors" },
        "metadata": { "description": "The Curricle plugin." },
        "plugins": [{ "name": "curricle", "source": "./plugin", "description": about }],
    });
    let pretty = |v: &Value| serde_json::to_string_pretty(v).map(|s| s + "\n").map_err(|e| e.to_string());
    Ok(vec![
        ("plugin/.claude-plugin/plugin.json".into(), pretty(&plugin)?),
        (".claude-plugin/marketplace.json".into(), pretty(&marketplace)?),
    ])
}

fn schemas() -> Result<Vec<(String, String)>> {
    let run = |args: &[&str]| -> Result<String> {
        text(env!("CARGO"), &[&["run", "--quiet", "-p", "curricle", "--"], args].concat())
    };
    let names = run(&["schema"])?;
    // Built once above: from here the program answers at once.
    names.lines().map(|name| Ok((format!("docs/schemas/{name}.json"), run(&["schema", name])?))).collect()
}

pub(crate) fn new(kind: &str, name: &str) -> Result {
    if !Regex::new("^[a-z][a-z0-9-]{2,40}$").map_err(|e| e.to_string())?.is_match(name) {
        return Err("the name uses small letters, digits and hyphens".into());
    }
    match kind {
        "rule" => {
            let path = "crates/curricle-text/rules/en.toml";
            let mut rules = read(path)?;
            if rules.contains(&format!("id = \"{name}\"")) {
                return Err(format!("{name} exists already"));
            }
            let _ = write!(
                rules,
                "\n[[rule]]\nid = \"{name}\"\nseverity = \"warning\"\nsource = \"\"\nhint = \"\"\nphrases = []\nmatches = []\npasses = []\n"
            );
            write(path, &rules)?;
            println!(
                "added to {path}. Fill in every field: the tests fail while an example is missing. The same rule for Italian goes in it.toml"
            );
        }
        "adr" => {
            let number = files()?
                .iter()
                .filter(|f| {
                    f.starts_with("docs/adr")
                        && f.file_name().is_some_and(|n| n.to_string_lossy().starts_with('0'))
                })
                .count()
                + 1;
            let path = format!("docs/adr/{number:04}-{name}.md");
            write(
                &path,
                &format!(
                    "# {number}. {}\n\nStatus: proposed\n\n## Context\n\n## Decision\n\n## Consequences\n",
                    name.replace('-', " ")
                ),
            )?;
            println!("wrote {path}");
        }
        _ => return Err(
            "the kinds are rule and adr. Templates, readers and tasks have their checklist in .claude/skills"
                .into(),
        ),
    }
    Ok(())
}

/// Run the evaluation test in release mode and keep its report.
pub(crate) fn eval() -> Result {
    let out = output(
        env!("CARGO"),
        &[
            "test",
            "--release",
            "--quiet",
            "-p",
            "curricle",
            "--test",
            "evaluation",
            "--",
            "--ignored",
            "--nocapture",
        ],
    )?;
    let log = String::from_utf8_lossy(&out.stdout).into_owned();
    let report = log.split_once("<<<report\n").and_then(|(_, r)| r.split_once("report>>>")).map(|(r, _)| r);
    match report {
        Some(report) if out.status.success() => {
            write("docs/evaluation-results.md", report)?;
            println!("wrote docs/evaluation-results.md");
            Ok(())
        }
        _ => Err(format!("eval failed\n{}{}", log, String::from_utf8_lossy(&out.stderr))),
    }
}

/// The notices of every library linked into the program, for the archives.
pub(crate) fn licenses() -> Result {
    let tree = text(
        env!("CARGO"),
        &[
            "tree",
            "--locked",
            "-p",
            "curricle",
            "-e",
            "normal,build",
            "--target",
            "all",
            "--prefix",
            "none",
            "--format",
            "{p}\t{l}",
        ],
    )?;
    let metadata: Value =
        serde_json::from_str(&text(env!("CARGO"), &["metadata", "--locked", "--format-version", "1"])?)
            .map_err(|e| e.to_string())?;
    let mut linked: Vec<(String, String, String)> = tree
        .lines()
        .filter_map(|l| {
            let (package, licence) = l.trim_end_matches(" (*)").split_once('\t')?;
            let mut words = package.split_whitespace();
            Some((
                words.next()?.to_string(),
                words.next()?.trim_start_matches('v').to_string(),
                licence.trim_end_matches(" (*)").to_string(),
            ))
        })
        .filter(|(name, ..)| !name.starts_with("curricle"))
        .collect();
    linked.sort();
    linked.dedup();
    let mut out = String::from("Curricle contains the libraries below. Each keeps its own licence.\n");
    let mut without = Vec::new();
    for (name, version, licence) in &linked {
        let _ = write!(out, "\n{}\n{name} {version}: {licence}\n", "=".repeat(100));
        let manifest = metadata["packages"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|p| p["name"] == **name && p["version"] == **version)
            .and_then(|p| p["manifest_path"].as_str());
        let folder = manifest
            .and_then(|m| std::path::Path::new(m).parent())
            .ok_or_else(|| format!("{name} has no folder"))?;
        let mut notices: Vec<_> = std::fs::read_dir(folder)
            .map_err(|e| e.to_string())?
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                let n = p.file_name().unwrap_or_default().to_string_lossy().to_uppercase();
                p.is_file()
                    && ["LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT", "UNLICENSE"]
                        .iter()
                        .any(|w| n.starts_with(w))
            })
            .collect();
        notices.sort();
        if notices.is_empty() {
            without.push(name.as_str());
        }
        for notice in notices {
            let _ = write!(
                out,
                "\n{}\n",
                String::from_utf8_lossy(&std::fs::read(&notice).map_err(|e| e.to_string())?).trim_end()
            );
        }
    }
    write("dist/THIRD-PARTY-LICENSES.txt", &out)?;
    println!(
        "wrote dist/THIRD-PARTY-LICENSES.txt: {} libraries, {} without a notice in their package: {}",
        linked.len(),
        without.len(),
        without.join(" ")
    );
    Ok(())
}

/// Used by the release check.
pub(crate) fn exists(path: &str) -> bool {
    root().join(path).is_file()
}
