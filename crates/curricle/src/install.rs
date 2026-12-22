//! Puts the skill where AI agents look for it, remembers what it wrote, and takes back only that.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use clap::ValueEnum;
use curricle_core::model::sha256;
use curricle_core::tasks::PROTOCOL;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::out::{Exit, Failure, Out, Result};
use crate::workspace::{shown, write};

const NAME: &str = "curricle-resume";
const MANIFEST: &str = ".curricle-install.json";
const FILES: [(&str, &str); 1] = [("SKILL.md", include_str!("../assets/skill/SKILL.md"))];

/// What an agent may do without asking. It never covers approvals, deletions or the import of files.
#[cfg(not(windows))]
const RULES: [&str; 7] = [
    "Bash(curricle next)",
    "Bash(curricle next *)",
    "Bash(curricle submit *)",
    "Bash(curricle status)",
    "Bash(curricle render)",
    "Bash(curricle export)",
    "Edit(/.career/state/tasks/**)",
];
#[cfg(windows)]
const RULES: [&str; 7] = [
    "PowerShell(curricle next)",
    "PowerShell(curricle next *)",
    "PowerShell(curricle submit *)",
    "PowerShell(curricle status)",
    "PowerShell(curricle render)",
    "PowerShell(curricle export)",
    "Edit(/.career/state/tasks/**)",
];

/// Agents that read the skill. Only Claude Code uses a folder of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Agent {
    Claude,
    Codex,
    Copilot,
    Opencode,
    Antigravity,
    /// Grok Build, formerly Cursor.
    Grok,
    All,
}

#[derive(Debug, Serialize, Deserialize)]
struct Manifest {
    engine: String,
    protocol: u32,
    /// SHA-256 of each file that was written.
    files: BTreeMap<String, String>,
    /// Permission rules added to `.claude/settings.local.json`.
    #[serde(default)]
    rules: Vec<String>,
}

fn home() -> Result<PathBuf> {
    std::env::home_dir().ok_or_else(|| Failure::new(Exit::Internal, "no_home", "there is no home folder"))
}

fn on_path(program: &str) -> bool {
    let names = if cfg!(windows) {
        vec![format!("{program}.exe"), format!("{program}.cmd")]
    } else {
        vec![program.to_string()]
    };
    std::env::var_os("PATH")
        .is_some_and(|p| std::env::split_paths(&p).any(|d| names.iter().any(|n| d.join(n).is_file())))
}

/// Skill folders for the chosen agents, or for those found on this computer.
fn folders(base: &Path, agents: &[Agent]) -> Vec<PathBuf> {
    let (mut claude, mut shared) = (false, false);
    for agent in agents {
        claude |= matches!(agent, Agent::Claude | Agent::All);
        shared |= *agent != Agent::Claude;
    }
    if agents.is_empty() {
        claude = on_path("claude") || base.join(".claude").is_dir();
        shared = ["codex", "copilot", "opencode", "agy", "grok"].iter().any(|p| on_path(p))
            || base.join(".agents").is_dir();
        if !claude && !shared {
            (claude, shared) = (true, true);
        }
    }
    let mut out = Vec::new();
    if shared {
        out.push(base.join(".agents").join("skills").join(NAME));
    }
    if claude {
        out.push(base.join(".claude").join("skills").join(NAME));
    }
    out
}

fn manifest(folder: &Path) -> Option<Manifest> {
    serde_json::from_slice(&fs::read(folder.join(MANIFEST)).ok()?).ok()
}

/// Files that exist and that Curricle did not write as they are now.
fn foreign(folder: &Path) -> Vec<String> {
    let owned = manifest(folder).map(|m| m.files).unwrap_or_default();
    let changed = |(name, text): &(&str, &str)| {
        let bytes = fs::read(folder.join(name)).ok()?;
        let hash = sha256(&bytes);
        (bytes != text.as_bytes() && owned.get(*name) != Some(&hash)).then(|| (*name).to_string())
    };
    FILES.iter().filter_map(changed).collect()
}

fn put(folder: &Path, rules: Vec<String>) -> Result {
    for (name, text) in FILES {
        write(&folder.join(name), text.as_bytes())?;
    }
    let files = FILES.iter().map(|(n, t)| ((*n).to_string(), sha256(t.as_bytes()))).collect();
    let mut json = serde_json::to_vec_pretty(&Manifest {
        engine: env!("CARGO_PKG_VERSION").into(),
        protocol: PROTOCOL,
        files,
        rules,
    })?;
    json.push(b'\n');
    write(&folder.join(MANIFEST), &json)
}

fn linked(folder: &Path) -> bool {
    folder.ancestors().take(3).any(|p| fs::symlink_metadata(p).is_ok_and(|m| m.is_symlink()))
}

/// `curricle install`.
pub(crate) fn install(
    agents: &[Agent],
    global: bool,
    allow: bool,
    force: bool,
    dry: bool,
    out: Out,
) -> Result {
    if allow && global {
        return Err(Failure::usage(
            "--allow works on one project: run it in the folder of the workspace, without --global",
        ));
    }
    let base = if global { home()? } else { std::env::current_dir()? };
    let folders = folders(&base, agents);
    let mut lines = Vec::new();
    // Every conflict is found before the first file is written.
    for folder in &folders {
        if linked(folder) {
            return Err(Failure::new(
                Exit::Refused,
                "linked_folder",
                format!("{} goes through a symbolic link: install where the real folder is", shown(folder)),
            ));
        }
        let foreign = foreign(folder);
        if !foreign.is_empty() && !force {
            return Err(Failure::new(
                Exit::Refused,
                "changed_by_hand",
                format!(
                    "{} in {} was changed by hand or belongs to something else. --force replaces it",
                    foreign.join(", "),
                    shown(folder)
                ),
            ));
        }
        lines.push(shown(folder));
    }
    let settings = base.join(".claude").join("settings.local.json");
    let grant = allow && folders.iter().any(|f| f.starts_with(base.join(".claude")));
    if grant {
        lines.push(format!("{} (permission for: {})", shown(&settings), RULES.join(", ")));
    }
    let value = json!({ "folders": folders.iter().map(|f| shown(f)).collect::<Vec<_>>(), "rules": if grant { RULES.to_vec() } else { vec![] }, "dry_run": dry });
    if dry {
        return out.result(format!("Would write:\n{}", lines.join("\n")), &value);
    }
    for folder in &folders {
        let claude = folder.starts_with(base.join(".claude"));
        let mut rules = manifest(folder).map(|m| m.rules).unwrap_or_default();
        if claude && grant {
            rules.extend(edit_rules(&settings, &RULES.map(String::from), true)?);
        }
        put(folder, rules)?;
    }
    out.result(
        format!(
            "Installed:\n{}\nOpen your agent in this folder and ask for a resume. In Codex: $curricle-resume",
            lines.join("\n")
        ),
        &value,
    )
}

/// Add or remove permission rules and return those that changed. Everything else in the file stays as it is.
fn edit_rules(path: &Path, rules: &[String], add: bool) -> Result<Vec<String>> {
    let refuse = |why: &str| {
        Failure::new(
            Exit::Refused,
            "settings_unreadable",
            format!("{}: {why}. Nothing was changed there", shown(path)),
        )
    };
    let mut settings: Value = match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| refuse(&e.to_string()))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && add => json!({}),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.into()),
    };
    let root = settings.as_object_mut().ok_or_else(|| refuse("it is not an object"))?;
    let permissions = root.entry("permissions").or_insert_with(|| json!({}));
    let allow = permissions
        .as_object_mut()
        .ok_or_else(|| refuse("`permissions` is not an object"))?
        .entry("allow")
        .or_insert_with(|| json!([]));
    let allow = allow.as_array_mut().ok_or_else(|| refuse("`permissions.allow` is not a list"))?;
    let mut changed = Vec::new();
    for rule in rules {
        let present = allow.iter().any(|v| v == rule);
        if add && !present {
            allow.push(rule.clone().into());
            changed.push(rule.clone());
        } else if !add && present {
            allow.retain(|v| v != rule);
            changed.push(rule.clone());
        }
    }
    if !changed.is_empty() {
        let mut json = serde_json::to_vec_pretty(&settings)?;
        json.push(b'\n');
        write(path, &json)?;
    }
    Ok(changed)
}

/// Every place where Curricle may have installed the skill, from this folder.
fn installed() -> Result<Vec<(PathBuf, Manifest)>> {
    let bases = [std::env::current_dir()?, home()?];
    let all = bases.iter().flat_map(|b| folders(b, &[Agent::All]));
    let mut found: Vec<(PathBuf, Manifest)> = Vec::new();
    for folder in all {
        if let Some(m) = manifest(&folder)
            && !found.iter().any(|(f, _)| *f == folder)
        {
            found.push((folder, m));
        }
    }
    Ok(found)
}

/// `curricle update`: bring the installed skills to the version of this engine.
pub(crate) fn update(dry: bool, out: Out) -> Result {
    let mut lines = Vec::new();
    for (folder, m) in installed()? {
        let edited = foreign(&folder);
        if !edited.is_empty() {
            lines.push(format!(
                "{}: left as it is, because {} was changed by hand",
                shown(&folder),
                edited.join(", ")
            ));
            continue;
        }
        lines.push(format!("{}: {} → {}", shown(&folder), m.engine, env!("CARGO_PKG_VERSION")));
        if !dry {
            put(&folder, m.rules)?;
        }
    }
    if lines.is_empty() {
        lines.push("No installed skill here or in the home folder.".into());
    }
    lines.push(format!(
        "The engine is {}. It is updated the way it was installed: npm, cargo or the release page.",
        env!("CARGO_PKG_VERSION")
    ));
    out.result(lines.join("\n"), &json!({ "dry_run": dry, "skills": lines }))
}

/// `curricle uninstall`: remove what `install` wrote and nothing else.
pub(crate) fn uninstall(global: bool, dry: bool, out: Out) -> Result {
    let base = if global { home()? } else { std::env::current_dir()? };
    let mut lines = Vec::new();
    for folder in folders(&base, &[Agent::All]) {
        let Some(m) = manifest(&folder) else { continue };
        for (name, hash) in &m.files {
            // The manifest is a file that anyone can edit: a name in it must not lead out of the folder.
            let plain = Path::new(name).components().all(|c| matches!(c, std::path::Component::Normal(_)));
            let path = folder.join(name);
            match fs::read(&path) {
                Ok(bytes) if plain && sha256(&bytes) == *hash => {
                    lines.push(format!("removed {}", shown(&path)));
                    if !dry {
                        fs::remove_file(&path)?;
                    }
                }
                Ok(_) => lines.push(format!("kept {}, changed by hand", shown(&path))),
                Err(_) => {}
            }
        }
        if !dry {
            if !m.rules.is_empty() {
                let rules = edit_rules(&base.join(".claude").join("settings.local.json"), &m.rules, false)?;
                lines.push(format!("removed {} permission rules", rules.len()));
            }
            fs::remove_file(folder.join(MANIFEST))?;
            // Only empty folders go: `remove_dir` refuses the others.
            for f in folder.ancestors().take(3) {
                let _ = fs::remove_dir(f);
            }
        }
    }
    let text = if lines.is_empty() { "Nothing installed here.".into() } else { lines.join("\n") };
    out.result(
        format!("{text}\nWorkspaces are not touched: `curricle delete` removes one."),
        &json!({ "dry_run": dry, "changes": lines }),
    )
}

/// Checks for `doctor`.
pub(crate) fn diagnose() -> Result<Vec<(&'static str, bool, String)>> {
    let found = installed()?;
    let mut out = Vec::new();
    for (folder, m) in &found {
        let fresh = m.engine == env!("CARGO_PKG_VERSION") && foreign(folder).is_empty();
        let detail = if fresh { "up to date" } else { "older, or changed by hand: `curricle update`" };
        out.push(("skill", fresh || m.protocol == PROTOCOL, format!("{}: {detail}", shown(folder))));
    }
    if found.is_empty() {
        out.push(("skill", true, "not installed: `curricle install`".into()));
    }
    let plugin = fs::read(home()?.join(".claude").join("settings.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok());
    let plugin = plugin
        .as_ref()
        .and_then(|v| v["enabledPlugins"].as_object())
        .is_some_and(|p| p.iter().any(|(k, v)| k.starts_with("curricle@") && v == true));
    if plugin && found.iter().any(|(f, _)| f.components().any(|c| c.as_os_str() == ".claude")) {
        out.push(("duplicate", false, "Claude Code has both the plugin and the installed skill: `curricle uninstall`, or disable the plugin".into()));
    }
    if !on_path("curricle") {
        out.push(("path", false, "`curricle` is not on the PATH: agents will not find it".into()));
    }
    Ok(out)
}
