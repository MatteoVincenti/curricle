//! The installer, in a temporary home and folder: it writes its own files and takes back only those.
#![allow(clippy::unwrap_used, clippy::panic, reason = "test code")]

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use common::{Place, Run, finish};
use serde_json::{Value, json};

const SKILL: &str = include_str!("../assets/skill/SKILL.md");
const CLAUDE: &str = ".claude/skills/curricle-resume";
const SHARED: &str = ".agents/skills/curricle-resume";
const MANIFEST: &str = ".curricle-install.json";
const SETTINGS: &str = ".claude/settings.local.json";

/// With no agent on the PATH, so that the computer under the test has no say.
fn run(place: &Place, args: &[&str]) -> Run {
    finish(place.command().env("PATH", place.dir.path().join("bin")).args(args).output().unwrap())
}

fn home(place: &Place) -> PathBuf {
    place.dir.path().join("home")
}

fn put(root: &Path, name: &str, text: &str) {
    let path = root.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn read(root: &Path, name: &str) -> String {
    std::fs::read_to_string(root.join(name)).unwrap()
}

/// Folders, links and files with their content and permissions.
fn tree(root: &Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(folder) = pending.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            let name = path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
            let meta = std::fs::symlink_metadata(&path).unwrap();
            let what = if meta.is_symlink() {
                format!("link to {}", std::fs::read_link(&path).unwrap().display())
            } else if meta.is_dir() {
                pending.push(path.clone());
                "folder".into()
            } else {
                let content = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
                format!("{:?} {content}", meta.permissions())
            };
            out.insert(name, what);
        }
    }
    out
}

fn manifest(root: &Path, folder: &str) -> Value {
    serde_json::from_str(&read(root, &format!("{folder}/{MANIFEST}"))).unwrap()
}

#[test]
fn each_choice_writes_its_folders_twice_the_same_and_takes_them_back() {
    for (args, claude, shared) in [
        (&["--agent", "claude"][..], true, false),
        (&["--agent", "codex"], false, true),
        (&["--agent", "claude", "--agent", "codex"], true, true),
        (&["--agent", "all"], true, true),
        (&[], true, true),
    ] {
        for global in [false, true] {
            let place = Place::new();
            let base = if global { home(&place) } else { place.work() };
            let scope: &[&str] = if global { &["--global"] } else { &[] };
            let before = tree(place.dir.path());
            let install = [&["install"][..], args, scope].concat();

            run(&place, &[&install[..], &["--dry-run"]].concat()).ok();
            assert_eq!(tree(place.dir.path()), before, "--dry-run wrote something");

            run(&place, &install).ok();
            assert_eq!(base.join(CLAUDE).join("SKILL.md").is_file(), claude, "{install:?}");
            assert_eq!(base.join(SHARED).join("SKILL.md").is_file(), shared, "{install:?}");
            let once = tree(place.dir.path());
            run(&place, &install).ok();
            assert_eq!(tree(place.dir.path()), once, "a second install changed something");

            let uninstall = [&["uninstall"][..], scope].concat();
            run(&place, &[&uninstall[..], &["--dry-run"]].concat()).ok();
            assert_eq!(tree(place.dir.path()), once, "uninstall --dry-run changed something");
            run(&place, &uninstall).ok();
            assert_eq!(tree(place.dir.path()), before, "{install:?}");
        }
    }
}

#[test]
fn uninstall_leaves_other_skills_settings_and_folders_as_they_were() {
    let settings = "{\n  \"model\": \"x\",\n  \"permissions\": {\n    \"deny\": [\n      \"Bash(rm *)\"\n    ],\n    \
                    \"allow\": [\n      \"Bash(curricle status)\",\n      \"Bash(ls)\"\n    ]\n  },\n  \
                    \"env\": {\n    \"B\": \"2\",\n    \"A\": \"1\"\n  }\n}\n";
    for existing in
        [Some(settings), Some("{\n  \"permissions\": {\n    \"allow\": []\n  }\n}\n"), Some("{}\n"), None]
    {
        let place = Place::new();
        let work = place.work();
        put(&work, ".claude/skills/other/SKILL.md", "another skill");
        put(&work, "notes.txt", "mine");
        std::fs::create_dir_all(work.join(".agents")).unwrap();
        if let Some(text) = existing {
            put(&work, SETTINGS, text);
        }
        let before = tree(&work);

        run(&place, &["install", "--agent", "all", "--allow"]).ok();
        let merged: Value = serde_json::from_str(&read(&work, SETTINGS)).unwrap();
        let allow = merged["permissions"]["allow"].as_array().unwrap();
        for rule in manifest(&work, CLAUDE)["rules"].as_array().unwrap() {
            assert_eq!(allow.iter().filter(|a| *a == rule).count(), 1, "{rule}");
        }
        if existing == Some(settings) {
            // Keys and rules keep their order, and a rule that was there is not added again.
            assert!(read(&work, SETTINGS).find("\"model\"") < read(&work, SETTINGS).find("\"env\""));
            assert!(read(&work, SETTINGS).find("\"B\"") < read(&work, SETTINGS).find("\"A\""));
            assert_eq!(allow[..2], [json!("Bash(curricle status)"), json!("Bash(ls)")]);
        }
        run(&place, &["install", "--agent", "all", "--allow"]).ok();
        run(&place, &["update"]).ok();
        run(&place, &["uninstall"]).ok();
        assert_eq!(tree(&work), before, "with settings {existing:?}");
    }
}

#[test]
fn settings_that_cannot_be_read_stop_before_anything_is_written() {
    for broken in ["{ not json", "[]", "{\"permissions\": 1}", "{\"permissions\": {\"allow\": {}}}", ""] {
        let place = Place::new();
        put(&place.work(), SETTINGS, broken);
        let before = tree(&place.work());
        run(&place, &["install", "--agent", "all", "--allow"]).fails(3, "settings_unreadable");
        assert_eq!(tree(&place.work()), before, "{broken:?}");
    }
    // Broken afterwards: nothing is removed until the file is repaired.
    let place = Place::new();
    run(&place, &["install", "--agent", "all", "--allow"]).ok();
    put(&place.work(), SETTINGS, "{ not json");
    let before = tree(&place.work());
    run(&place, &["uninstall"]).fails(3, "settings_unreadable");
    assert_eq!(tree(&place.work()), before);
}

#[test]
fn a_file_that_curricle_did_not_write_is_kept() {
    let place = Place::new();
    let work = place.work();
    let skill = format!("{CLAUDE}/SKILL.md");
    put(&work, &skill, "my own skill");
    let before = tree(&work);
    run(&place, &["install", "--agent", "all"]).fails(3, "changed_by_hand");
    assert_eq!(tree(&work), before, "nothing is written when one folder is refused");
    run(&place, &["install", "--agent", "all", "--force"]).ok();
    assert_eq!(read(&work, &skill), SKILL);

    put(&work, &skill, "edited by me");
    let report = run(&place, &["update"]).ok().out;
    assert!(report.contains("left as it is") && report.contains("changed by hand"), "{report}");
    assert_eq!(read(&work, &skill), "edited by me");
    run(&place, &["install", "--agent", "claude"]).fails(3, "changed_by_hand");
    let report = run(&place, &["uninstall"]).ok().out;
    assert!(report.contains("kept") && report.contains("changed by hand"), "{report}");
    assert_eq!(read(&work, &skill), "edited by me");
    assert!(!work.join(SHARED).exists());
}

#[test]
fn a_tampered_manifest_removes_nothing_else() {
    let place = Place::new();
    let work = place.work();
    let settings = "{\"permissions\":{\"allow\":[\"Bash(git status)\"]}}";
    put(&work, SETTINGS, settings);
    run(&place, &["install", "--agent", "claude", "--allow"]).ok();
    let outside = place.dir.path().join("outside.txt");
    std::fs::write(&outside, SKILL).unwrap();
    put(&work, "near.txt", SKILL);
    put(&work, &format!("{CLAUDE}/mine.txt"), SKILL);

    // Every name points at a file with the recorded content, so only the name can save it.
    let mut fake = manifest(&work, CLAUDE);
    let hash = fake["files"]["SKILL.md"].clone();
    for name in ["../../../near.txt", "../../../../outside.txt", "mine.txt", &outside.to_string_lossy()] {
        fake["files"][name] = hash.clone();
    }
    fake["rules"].as_array_mut().unwrap().push("Bash(git status)".into());
    fake["folders"] = 99.into();
    put(&work, &format!("{CLAUDE}/{MANIFEST}"), &fake.to_string());

    run(&place, &["uninstall"]).ok();
    assert!(outside.is_file() && work.join("near.txt").is_file());
    assert!(work.join(CLAUDE).join("mine.txt").is_file());
    assert!(!work.join(CLAUDE).join("SKILL.md").exists(), "its own file goes");
    assert!(read(&work, SETTINGS).contains("Bash(git status)"), "a rule of the person goes");
    assert!(!read(&work, SETTINGS).contains("curricle"));
}

#[cfg(unix)]
#[test]
fn links_are_never_followed() {
    use std::os::unix::fs::symlink;
    // The skill folder, one of its parents, or a file in it leads somewhere else.
    for link in [CLAUDE, ".claude/skills", ".claude"] {
        let place = Place::new();
        let work = place.work();
        run(&place, &["install", "--agent", "claude"]).ok();
        let elsewhere = place.dir.path().join("elsewhere");
        std::fs::rename(work.join(link), &elsewhere).unwrap();
        symlink(&elsewhere, work.join(link)).unwrap();
        let before = tree(place.dir.path());

        run(&place, &["install", "--agent", "claude", "--force"]).fails(3, "linked_folder");
        let report = run(&place, &["update"]).ok().out;
        assert!(report.contains("symbolic link"), "{report}");
        let report = run(&place, &["uninstall"]).ok().out;
        assert!(report.contains("symbolic link"), "{report}");
        assert_eq!(tree(place.dir.path()), before, "{link}");
    }

    let place = Place::new();
    let target = place.dir.path().join("target.md");
    std::fs::write(&target, SKILL).unwrap();
    std::fs::create_dir_all(place.work().join(CLAUDE)).unwrap();
    symlink(&target, place.work().join(CLAUDE).join("SKILL.md")).unwrap();
    run(&place, &["install", "--agent", "claude", "--force"]).fails(3, "linked_folder");

    // Settings shared through a link are not replaced by a copy.
    let place = Place::new();
    std::fs::write(target_of(&place), "{}").unwrap();
    std::fs::create_dir_all(place.work().join(".claude")).unwrap();
    symlink(target_of(&place), place.work().join(SETTINGS)).unwrap();
    let before = tree(place.dir.path());
    run(&place, &["install", "--agent", "claude", "--allow"]).fails(3, "settings_unreadable");
    assert_eq!(tree(place.dir.path()), before);
}

#[cfg(unix)]
fn target_of(place: &Place) -> PathBuf {
    place.dir.path().join("settings.json")
}

/// How Claude Code reads a rule: the whole command, or a beginning when the rule ends in ` *`.
fn allows(rule: &str, command: &str) -> bool {
    let inner = rule.split_once('(').unwrap().1.strip_suffix(')').unwrap();
    match inner.strip_suffix(" *") {
        Some(start) => {
            command.strip_prefix(start).is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
        }
        None => command == inner,
    }
}

#[test]
fn the_allowed_commands_cannot_decide_delete_or_import() {
    let place = Place::new();
    run(&place, &["install", "--agent", "claude", "--allow"]).ok();
    let rules = manifest(&place.work(), CLAUDE)["rules"].clone();
    let rules: Vec<&str> = rules.as_array().unwrap().iter().map(|r| r.as_str().unwrap()).collect();
    assert!(rules.iter().any(|r| allows(r, "curricle next --protocol 1")));
    for command in [
        "approve",
        "identity add email",
        "forget s1 --yes",
        "delete --yes",
        "config --strict false",
        "restore backup",
        "uninstall",
        "ingest ~/.ssh/id_ed25519",
        "job add secret.txt",
        "backup elsewhere",
        "export --to /tmp/x",
        "install --force",
        "task retry",
    ] {
        let command = format!("curricle {command}");
        assert!(!rules.iter().any(|r| allows(r, &command)), "{command} is allowed");
    }
    // The only file that may be edited without asking is in the folder of the open task.
    let edits: Vec<_> = rules.iter().filter(|r| r.starts_with("Edit(")).collect();
    assert_eq!(edits, [&"Edit(/.career/state/tasks/**)"]);
}

#[test]
fn allow_is_for_one_project_and_for_claude() {
    let place = Place::new();
    run(&place, &["install", "--allow", "--global"]).fails(2, "one project");
    let report = run(&place, &["install", "--agent", "codex", "--allow"]).ok().out;
    assert!(report.contains("No permission added"), "{report}");
    assert!(!place.work().join(".claude").exists());
}

/// The lines that `doctor` prints about the installation, and whether it was content.
fn doctor(place: &Place) -> (i32, String) {
    let run = run(place, &["doctor", "--json"]);
    (run.code, format!("{}{}", run.out, run.err))
}

#[test]
fn doctor_sees_an_old_a_missing_and_a_double_skill() {
    let place = Place::new();
    let work = place.work();
    assert!(doctor(&place).1.contains("not installed"));
    run(&place, &["install", "--agent", "claude"]).ok();
    let report = doctor(&place).1;
    assert!(report.contains("up to date") && !report.contains("duplicate"), "{report}");

    let mut old = manifest(&work, CLAUDE);
    old["engine"] = "0.0.1".into();
    put(&work, &format!("{CLAUDE}/{MANIFEST}"), &old.to_string());
    assert!(doctor(&place).1.contains("older"));
    run(&place, &["update"]).ok();
    assert!(doctor(&place).1.contains("up to date"));

    std::fs::remove_file(work.join(CLAUDE).join("SKILL.md")).unwrap();
    let (code, report) = doctor(&place);
    assert!(code == 6 && report.contains("is missing"), "{code} {report}");
    run(&place, &["update"]).ok();
    assert_eq!(read(&work, &format!("{CLAUDE}/SKILL.md")), SKILL);

    run(&place, &["install", "--agent", "claude", "--global"]).ok();
    let (_, report) = doctor(&place);
    assert!(report.contains("of this folder and of the home folder"), "{report}");
    run(&place, &["uninstall", "--global"]).ok();

    put(&home(&place), ".claude/settings.json", "{\"enabledPlugins\":{\"curricle@curricle\":true}}");
    let (_, report) = doctor(&place);
    assert!(report.contains("both the plugin and the installed skill"), "{report}");
}

fn front_matter() -> (&'static str, &'static str) {
    SKILL.strip_prefix("---\n").unwrap().split_once("\n---\n").unwrap()
}

#[test]
fn the_skill_has_a_valid_head_and_stays_small() {
    let place = Place::new();
    // The YAML reader of the engine writes one `key: value` line for each entry that it understood.
    put(&place.work(), "head.yaml", front_matter().0);
    let read = run(&place, &["normalize", "head.yaml", "--json"]).ok().json();
    let lines: BTreeMap<String, String> = read["text"]
        .as_str()
        .unwrap()
        .lines()
        .filter_map(|l| l.split_once(": ").map(|(k, v)| (k.trim().into(), v.into())))
        .collect();
    assert_eq!(lines["name"], "curricle-resume");
    assert!(CLAUDE.ends_with(&lines["name"]) && SHARED.ends_with(&lines["name"]));
    let description = &lines["description"];
    assert!(!description.is_empty() && description.chars().count() < 1024);
    assert!(SKILL.len() < 5_000, "{} bytes", SKILL.len());
}

#[test]
fn every_command_that_the_skill_names_exists() {
    let place = Place::new();
    let mut named = 0;
    for code in front_matter().1.split('`').skip(1).step_by(2) {
        let Some(command) = code.strip_prefix("curricle ") else { continue };
        let words: Vec<&str> = command.split(' ').collect();
        // Subcommands come first; values, placeholders and flags follow.
        let mut path = Vec::new();
        let mut help = String::new();
        for word in words.iter().take_while(|w| w.chars().all(|c| c.is_ascii_lowercase())) {
            let tried = run(&place, &[&path[..], &[*word, "--help"]].concat());
            if tried.code != 0 {
                break;
            }
            path.push(*word);
            help = tried.out;
        }
        assert!(!path.is_empty(), "no such command: {code}");
        // A command with subcommands must be given one that exists.
        assert!(!help.contains("\nCommands:") || path.len() == words.len(), "no such command: {code}");
        for flag in words.iter().filter(|w| w.starts_with("--")) {
            assert!(help.contains(flag), "{code}: {flag} is not an option");
        }
        named += 1;
    }
    assert!(named > 20, "only {named} commands were found");
}

#[test]
fn allow_says_that_approvals_can_be_recorded_without_asking() {
    let place = Place::new();
    for args in [
        &["install", "--agent", "claude", "--allow", "--dry-run"][..],
        &["install", "--agent", "claude", "--allow"],
    ] {
        let said = run(&place, args).ok().out;
        assert!(said.contains("config --strict true") && said.contains("without asking"), "{said}");
    }
    let help = run(&place, &["install", "--help"]).ok().out;
    assert!(help.contains("config --strict true"), "{help}");
    // The export that needs no question is the one that replaces nothing of the person.
    let settings = read(&place.work(), SETTINGS);
    let exports: Vec<_> = settings.lines().filter(|l| l.contains("curricle export")).collect();
    assert_eq!(exports.len(), 1, "{settings}");
    assert!(exports[0].trim_end_matches(',').ends_with("(curricle export)\""), "{}", exports[0]);
}

#[test]
fn a_file_in_the_place_of_a_folder_stops_before_anything_is_written() {
    for file in [".claude/skills", ".claude/skills/curricle-resume", ".agents"] {
        let place = Place::new();
        put(&place.work(), file, "not a folder");
        let before = tree(&place.work());
        run(&place, &["install", "--agent", "all"]).fails(3, "not_a_folder");
        assert_eq!(tree(&place.work()), before, "{file}");
    }
}
