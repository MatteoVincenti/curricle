//! Documents say what the program does: links, commands and sizes are checked.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use regex::Regex;

use crate::{Result, files, read, root};

/// Bytes that an agent may have to read at once. A file above its budget costs tokens in every session.
const BUDGETS: [(&str, usize); 6] = [
    ("AGENTS.md", 7_000),
    ("CLAUDE.md", 1_000),
    ("docs/map.md", 10_000),
    ("crates/curricle/assets/skill/SKILL.md", 5_000),
    ("crates/curricle-core/prompts/", 3_500),
    ("docs/rules/", 3_500),
];

pub(crate) fn run() -> Result {
    let mut problems = Vec::new();
    let list = files()?;
    let markdown: Vec<_> = list
        .iter()
        .filter(|f| {
            f.extension().is_some_and(|e| e == "md")
                && !f.starts_with("fixtures")
                && !f.starts_with("docs/research")
        })
        .collect();
    let link = Regex::new(r"\]\(([^)\s]+)\)").map_err(|e| e.to_string())?;
    let command = Regex::new(r"\bcurricle ([a-z]+)\b(?: ([a-z]+)\b)?").map_err(|e| e.to_string())?;
    let task = Regex::new(r"cargo xtask ([a-z-]+)").map_err(|e| e.to_string())?;
    let (commands, nested) = (commands()?, nested()?);
    let tasks: BTreeSet<&str> = [
        "check",
        "generate",
        "new",
        "eval",
        "privacy",
        "hooks",
        "hook",
        "licenses",
        "verify",
        "release-check",
    ]
    .into();
    for file in markdown {
        let text = read(file)?;
        let name = file.display();
        for (n, line) in text.lines().enumerate() {
            for hit in link.captures_iter(line) {
                let target = hit[1].split('#').next().unwrap_or_default();
                if target.is_empty() || target.contains("://") || target.starts_with("mailto:") {
                    continue;
                }
                let base = if let Some(t) = target.strip_prefix('/') {
                    root().join(t)
                } else {
                    root().join(file).parent().unwrap_or(root()).join(target)
                };
                if !base.exists() {
                    problems.push(format!("{name}:{}: broken link {target}", n + 1));
                }
            }
            // Only commands in code: prose may say "curricle decides".
            for code in line
                .split('`')
                .skip(1)
                .step_by(2)
                .chain(line.trim_start().starts_with("curricle ").then_some(line))
            {
                for hit in command.captures_iter(code) {
                    let second = hit.get(2).map(|m| m.as_str());
                    let known = match nested.get(&hit[1]) {
                        Some(inner) => second.is_none_or(|s| inner.contains(s)),
                        None => commands.contains(&hit[1]),
                    };
                    if !known {
                        problems.push(format!("{name}:{}: there is no command `{}`", n + 1, &hit[0]));
                    }
                }
                for hit in task.captures_iter(code) {
                    if !tasks.contains(&hit[1]) {
                        problems.push(format!(
                            "{name}:{}: there is no task `cargo xtask {}`",
                            n + 1,
                            &hit[1]
                        ));
                    }
                }
            }
        }
    }
    for file in &list {
        let name = file.to_string_lossy().replace('\\', "/");
        let size = std::fs::metadata(root().join(file)).map(|m| m.len()).unwrap_or_default();
        if let Some((_, max)) = BUDGETS
            .iter()
            .find(|(prefix, _)| name == *prefix || prefix.ends_with('/') && name.starts_with(prefix))
            && size > *max as u64
        {
            problems.push(format!("{name}: {size} bytes, the budget is {max}"));
        }
    }
    if problems.is_empty() { Ok(()) } else { Err(format!("docs failed\n{}", problems.join("\n"))) }
}

/// The second word of the commands that have one: `curricle job add`.
fn nested() -> Result<BTreeMap<String, BTreeSet<String>>> {
    let source = read(Path::new("crates/curricle/src/cli.rs"))?;
    let inner = Regex::new(r"(?s)enum ([A-Z][a-z]+)Command \{(.*?)\n\}").map_err(|e| e.to_string())?;
    let variant = Regex::new(r"(?m)^    ([A-Z][A-Za-z]+)(?:\(|,| \{)").map_err(|e| e.to_string())?;
    let words = |body: &str| variant.captures_iter(body).map(|c| c[1].to_lowercase()).collect();
    Ok(inner.captures_iter(&source).map(|c| (c[1].to_lowercase(), words(&c[2]))).collect())
}

/// Names and aliases of the commands, read from the source: building the program would take minutes.
fn commands() -> Result<BTreeSet<String>> {
    let source = read(Path::new("crates/curricle/src/cli.rs"))?;
    let start = source.find("enum Command {").ok_or("cli.rs has no `enum Command`")?;
    let body = &source[start..];
    let body = &body[..body.find("\n}").unwrap_or(body.len())];
    let variant = Regex::new(r"(?m)^    ([A-Z][A-Za-z]+)(?:\(|,| \{)").map_err(|e| e.to_string())?;
    let alias = Regex::new(r#"visible_alias(?:es)? = ([^)\]]+)"#).map_err(|e| e.to_string())?;
    let quoted = Regex::new(r#""([a-z]+)""#).map_err(|e| e.to_string())?;
    let mut out: BTreeSet<String> = variant.captures_iter(body).map(|c| c[1].to_lowercase()).collect();
    out.insert("help".into());
    out.extend(alias.captures_iter(body).flat_map(|c| {
        quoted
            .captures_iter(c.get(1).map_or("", |m| m.as_str()))
            .map(|q| q[1].to_string())
            .collect::<Vec<_>>()
    }));
    Ok(out)
}
