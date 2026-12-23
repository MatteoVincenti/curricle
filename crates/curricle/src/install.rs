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

/// What an agent may do without asking. Approvals travel through `submit`, so these rules let Claude Code
/// record them without a question: only `curricle config --strict true` keeps approvals in the terminal of
/// the person. They do not cover deletions, the import of files, or `export --replace`, `--to` and the like.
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

/// Said whenever the rules are written, because the person would expect approvals to stay theirs.
const UNASKED: &str = "These rules include `curricle submit`, and approvals travel through it: Claude Code \
                       can record them in your name without asking you. Only `curricle config --strict true` \
                       keeps approvals in your terminal.";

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

#[derive(Debug, Default, Serialize, Deserialize)]
struct Manifest {
    engine: String,
    protocol: u32,
    /// SHA-256 of each file that was written.
    files: BTreeMap<String, String>,
    /// Permission rules added to `.claude/settings.local.json`.
    #[serde(default)]
    rules: Vec<String>,
    /// What `install` had to create in the settings, so that `uninstall` can take it away again.
    #[serde(default)]
    made: Vec<String>,
    /// How many of the skill folder, `skills` and the agent's folder did not exist before.
    #[serde(default)]
    folders: usize,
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

/// Write the skill, keeping what `old` remembers about the first installation.
fn put(folder: &Path, old: Manifest) -> Result {
    for (name, text) in FILES {
        write(&folder.join(name), text.as_bytes())?;
    }
    let files = FILES.iter().map(|(n, t)| ((*n).to_string(), sha256(t.as_bytes()))).collect();
    let mut json = serde_json::to_vec_pretty(&Manifest {
        engine: env!("CARGO_PKG_VERSION").into(),
        protocol: PROTOCOL,
        files,
        rules: old.rules,
        made: old.made,
        folders: old.folders,
    })?;
    json.push(b'\n');
    write(&folder.join(MANIFEST), &json)
}

/// A link anywhere on the way would take the writes and the removals somewhere else.
fn linked(folder: &Path) -> bool {
    let files = FILES.iter().map(|(name, _)| *name).chain([MANIFEST]).map(|name| folder.join(name));
    files.chain(folder.ancestors().take(3).map(Path::to_path_buf)).any(|p| is_link(&p))
}

fn is_link(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_symlink())
}

fn settings_of(base: &Path) -> PathBuf {
    base.join(".claude").join("settings.local.json")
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
        if let Some(file) = folder.ancestors().take(3).find(|p| p.exists() && !p.is_dir()) {
            return Err(Failure::new(
                Exit::Refused,
                "not_a_folder",
                format!("{} is a file, and the skill needs a folder there. Nothing was written", shown(file)),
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
    let settings = settings_of(&base);
    let grant = allow && folders.iter().any(|f| f.starts_with(base.join(".claude")));
    let wanted = RULES.map(String::from);
    if grant {
        // Read now, so that settings that cannot be changed stop everything before the first write.
        edit_rules(&settings, &wanted, Change::Check)?;
        lines.push(format!("{} (permission for: {})", shown(&settings), RULES.join(", ")));
        lines.push(UNASKED.into());
    } else if allow {
        lines.push("No permission added: --allow applies to Claude Code, which was not chosen.".into());
    }
    let value = json!({ "folders": folders.iter().map(|f| shown(f)).collect::<Vec<_>>(), "rules": if grant { RULES.to_vec() } else { vec![] }, "warning": grant.then_some(UNASKED), "dry_run": dry });
    if dry {
        return out.result(format!("Would write:\n{}", lines.join("\n")), &value);
    }
    for folder in &folders {
        let claude = folder.starts_with(base.join(".claude"));
        let mut memory = manifest(folder).unwrap_or_default();
        let new = folder.ancestors().take(3).take_while(|p| !p.exists()).count();
        memory.folders = memory.folders.max(new);
        if claude && grant {
            let done = edit_rules(&settings, &wanted, Change::Add)?;
            memory.rules.extend(done.rules);
            memory.made.extend(done.made);
        }
        put(folder, memory)?;
    }
    out.result(
        format!(
            "Installed:\n{}\nOpen your agent in this folder and ask for a resume. In Codex: $curricle-resume",
            lines.join("\n")
        ),
        &value,
    )
}

#[derive(Clone, Copy)]
enum Change<'a> {
    /// Only find out whether the file can be changed.
    Check,
    Add,
    /// With the parts that `install` created, which go too if nothing else is in them.
    Remove(&'a [String]),
}

#[derive(Default)]
struct Edited {
    rules: Vec<String>,
    made: Vec<String>,
}

/// Add or remove permission rules and return what changed. Everything else in the file stays as it is.
fn edit_rules(path: &Path, rules: &[String], change: Change<'_>) -> Result<Edited> {
    let refuse = |why: &str| {
        Failure::new(
            Exit::Refused,
            "settings_unreadable",
            format!("{}: {why}. Nothing was changed", shown(path)),
        )
    };
    if is_link(path) || path.parent().is_some_and(is_link) {
        return Err(refuse("it goes through a symbolic link"));
    }
    let mut done = Edited::default();
    let (mut settings, mode): (Value, _) = match fs::read(path) {
        Ok(bytes) => (
            serde_json::from_slice(&bytes).map_err(|e| refuse(&e.to_string()))?,
            Some(fs::metadata(path)?.permissions()),
        ),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            if matches!(change, Change::Remove(_)) {
                return Ok(done);
            }
            done.made.push("file".into());
            (json!({}), None)
        }
        Err(e) => return Err(e.into()),
    };
    let root = settings.as_object_mut().ok_or_else(|| refuse("it is not an object"))?;
    if !root.contains_key("permissions") {
        done.made.push("permissions".into());
    }
    let permissions = root
        .entry("permissions")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or_else(|| refuse("`permissions` is not an object"))?;
    if !permissions.contains_key("allow") {
        done.made.push("allow".into());
    }
    let allow = permissions
        .entry("allow")
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .ok_or_else(|| refuse("`permissions.allow` is not a list"))?;
    for rule in rules {
        let present = allow.iter().any(|v| v == rule);
        match change {
            Change::Add if !present => allow.push(rule.clone().into()),
            Change::Remove(_) if present => allow.retain(|v| v != rule),
            _ => continue,
        }
        done.rules.push(rule.clone());
    }
    if matches!(change, Change::Check) || done.rules.is_empty() {
        return Ok(Edited::default());
    }
    if let Change::Remove(made) = change {
        let made = |part: &str| made.iter().any(|m| m == part);
        if made("allow") && allow.is_empty() {
            permissions.shift_remove("allow");
        }
        if made("permissions") && permissions.is_empty() {
            root.shift_remove("permissions");
        }
        if made("file") && root.is_empty() {
            fs::remove_file(path)?;
            return Ok(done);
        }
    }
    let mut json = serde_json::to_vec_pretty(&settings)?;
    json.push(b'\n');
    write(path, &json)?;
    // `write` makes files private; a file that was here before keeps the permissions that it had.
    if let Some(mode) = mode {
        fs::set_permissions(path, mode)?;
    }
    Ok(done)
}

/// Every place where Curricle may have installed the skill, from this folder.
fn installed() -> Result<Vec<(PathBuf, Manifest)>> {
    let bases = [std::env::current_dir()?, home()?];
    let all = bases.iter().flat_map(|b| folders(b, &[Agent::All]));
    let mut found: Vec<(PathBuf, Manifest)> = Vec::new();
    for folder in all {
        if let Some(m) = manifest(&folder)
            && !found.iter().any(|(f, _)| same(f, &folder))
        {
            found.push((folder, m));
        }
    }
    Ok(found)
}

fn same(a: &Path, b: &Path) -> bool {
    a == b || matches!((fs::canonicalize(a), fs::canonicalize(b)), (Ok(a), Ok(b)) if a == b)
}

/// `curricle update`: bring the installed skills to the version of this engine.
pub(crate) fn update(dry: bool, out: Out) -> Result {
    let mut lines = Vec::new();
    for (folder, m) in installed()? {
        if linked(&folder) {
            lines.push(format!("{}: left as it is, because it goes through a symbolic link", shown(&folder)));
            continue;
        }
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
            put(&folder, m)?;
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
    let settings = settings_of(&base);
    let mut lines = Vec::new();
    let mut found = Vec::new();
    for folder in folders(&base, &[Agent::All]) {
        let Some(mut m) = manifest(&folder) else { continue };
        if linked(&folder) {
            lines.push(format!("left {}, which goes through a symbolic link", shown(&folder)));
            continue;
        }
        // The manifest is a file that anyone can edit: only the rules that Curricle adds are its own.
        m.rules.retain(|rule| RULES.contains(&rule.as_str()));
        if !m.rules.is_empty() {
            // As in `install`: settings that cannot be changed stop everything before the first removal.
            edit_rules(&settings, &m.rules, Change::Check)?;
        }
        found.push((folder, m));
    }
    for (folder, m) in found {
        for (name, hash) in &m.files {
            // Likewise for names: nothing but the files of the skill, so that none leads out of the folder.
            if !FILES.iter().any(|(own, _)| own == name) {
                continue;
            }
            let path = folder.join(name);
            match fs::read(&path) {
                Ok(bytes) if sha256(&bytes) == *hash => {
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
                let done = edit_rules(&settings, &m.rules, Change::Remove(&m.made))?;
                lines.push(format!("removed {} permission rules", done.rules.len()));
            }
            fs::remove_file(folder.join(MANIFEST))?;
            // Only folders that `install` made, and only empty ones: `remove_dir` refuses the others.
            for f in folder.ancestors().take(m.folders.min(3)) {
                let _ = fs::remove_dir(f);
            }
        }
    }
    let mut text = if lines.is_empty() { "Nothing installed here.".into() } else { lines.join("\n") };
    if dry && !lines.is_empty() {
        text = format!("Nothing was changed. Without --dry-run:\n{text}");
    }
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
        let missing = FILES.iter().any(|(name, _)| !folder.join(name).is_file());
        let fresh = m.engine == env!("CARGO_PKG_VERSION") && foreign(folder).is_empty();
        let (ok, detail) = if missing {
            (false, "a file of the skill is missing: `curricle update`")
        } else if fresh {
            (true, "up to date")
        } else {
            (m.protocol == PROTOCOL, "older, or changed by hand: `curricle update`")
        };
        out.push(("skill", ok, format!("{}: {detail}", shown(folder))));
    }
    for agent in [".claude", ".agents"] {
        let of_agent = |f: &Path| f.ancestors().nth(2).and_then(Path::file_name).is_some_and(|n| n == agent);
        if found.iter().filter(|(f, _)| of_agent(f)).count() > 1 {
            out.push((
                "duplicate",
                false,
                format!("the skill is in {agent} of this folder and of the home folder: keep one"),
            ));
        }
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
