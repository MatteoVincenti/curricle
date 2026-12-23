//! The `.career` folder and what leaves it: damage, locks, permissions, backups, deletions and exports.
#![allow(clippy::unwrap_used, clippy::panic, reason = "test code")]

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use common::{Place, Run, finish, scenario};
use serde_json::{Value, json};

const PACKAGE: &str = "applications/a1-backend-engineer-python-balanced";
const PRINTED: &str = ".career/applications/a1-backend-engineer-python/balanced";

fn stopped_at(stop: &str) -> Place {
    let place = Place::started();
    place.run(&["ingest", "cv.md", "site.html"]).ok();
    place.replay(|expected| expected == stop);
    place
}

/// Stopped at a step that comes for the time after `seen`.
fn stopped_after(seen: usize, stop: &str) -> Place {
    let count = std::cell::Cell::new(0);
    let place = Place::started();
    place.run(&["ingest", "cv.md", "site.html"]).ok();
    place.replay(|expected| {
        count.set(count.get() + usize::from(expected == stop));
        count.get() > seen
    });
    place
}

/// A copy of one finished scenario. Replaying it once is enough, and it is kept in memory because a static
/// folder would never be removed.
fn finished() -> Place {
    static DONE: OnceLock<Vec<(PathBuf, Vec<u8>)>> = OnceLock::new();
    let files = DONE.get_or_init(|| {
        let done = stopped_at("nothing");
        let mut files = Vec::new();
        read_tree(&done.work(), &done.work(), &mut files);
        files
    });
    let place = Place::new();
    for (name, bytes) in files {
        let path = place.work().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
    place
}

fn read_tree(root: &Path, folder: &Path, out: &mut Vec<(PathBuf, Vec<u8>)>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            read_tree(root, &path, out);
        } else {
            out.push((path.strip_prefix(root).unwrap().to_path_buf(), fs::read(path).unwrap()));
        }
    }
}

/// Every file and folder below, sorted.
fn tree(folder: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(tree(&path));
        }
        out.push(path);
    }
    out.sort();
    out
}

fn career(place: &Place) -> Value {
    serde_json::from_str::<Value>(&place.read(".career/career.json")).unwrap()["career"].clone()
}

fn in_folder(place: &Place, folder: &Path, args: &[&str]) -> Run {
    finish(place.command().current_dir(folder).args(args).output().unwrap())
}

/// The file in `texts/` that holds the first source.
fn first_text(place: &Place) -> PathBuf {
    let hash = career(place)["sources"][0]["text"].as_str().unwrap().to_string();
    place.work().join(".career/texts").join(format!("{hash}.md"))
}

fn imported() -> Place {
    let place = Place::started();
    place.run(&["ingest", "cv.md", "site.html"]).ok();
    place
}

/// The code that the program must give, and what is done to the workspace to get it.
type Damage = (&'static str, fn(&Place));

// --- damage ---------------------------------------------------------------------------------------------

#[test]
fn a_damaged_or_edited_workspace_is_refused_with_its_reason() {
    let damage: [Damage; 6] = [
        ("state_modified_externally", |p| {
            let text = p.read(".career/career.json").replace("cv.md", "altro.md");
            p.write(".career/career.json", &text);
        }),
        ("state_damaged", |p| {
            p.write(".career/career.json", "{ not json");
        }),
        ("state_damaged", |p| {
            p.write(".career/career.json", r#"{"checksum":"","career":{"schema":"curricle.career/1"}}"#);
        }),
        ("schema_unsupported", |p| {
            let text = p.read(".career/career.json").replace("curricle.career/1", "curricle.career/2");
            p.write(".career/career.json", &text);
        }),
        ("text_missing", |p| fs::remove_file(first_text(p)).unwrap()),
        ("text_changed", |p| fs::write(first_text(p), "something else").unwrap()),
    ];
    for (code, break_it) in damage {
        let place = imported();
        break_it(&place);
        for command in [&["status"][..], &["next"][..], &["ingest", "posting.txt"][..]] {
            let before = tree(&place.work());
            let mut args = command.to_vec();
            args.push("--json");
            let run = place.run(&args).fails(7, code);
            assert_eq!(run.json()["error"]["code"], code);
            assert_eq!(tree(&place.work()), before, "{code}: {command:?} wrote something");
        }
    }
}

#[test]
fn a_changed_original_is_found_by_validate() {
    let place = imported();
    place.run(&["validate"]).ok();
    let hash = career(&place)["sources"][0]["original"].as_str().unwrap().to_string();
    fs::write(place.work().join(".career/originals").join(hash), "other bytes").unwrap();
    let run = place.run(&["validate", "--json"]).fails(6, "original file of s1");
    assert_eq!(run.json()["valid"], false);
}

#[test]
fn texts_left_by_a_crash_are_harmless() {
    let place = imported();
    // A command that stopped after the new files and before the new state.
    let orphan = place.work().join(".career/texts/0000.md");
    fs::write(&orphan, "Testo senza stato").unwrap();
    fs::write(place.work().join(".career/originals/0000"), "bytes").unwrap();
    fs::write(place.work().join(".career/.tmp123"), "{").unwrap();
    place.run(&["status"]).ok();
    place.run(&["next"]).ok();
    place.run(&["validate"]).ok();
    place.run(&["forget", "s2", "--yes"]).ok();
    assert!(!orphan.exists() && !place.work().join(".career/originals/0000").exists());
}

// --- one command at a time, and folders that cannot be written ------------------------------------------

#[test]
fn a_lock_held_by_another_process_makes_the_workspace_busy() {
    let place = Place::started();
    let lock = fs::OpenOptions::new().write(true).open(place.work().join(".career/lock")).unwrap();
    lock.lock().unwrap();
    let run = place.run(&["status", "--json"]).fails(7, "workspace_busy");
    assert_eq!(run.json()["error"]["code"], "workspace_busy");
    drop(lock);
    place.run(&["status"]).ok();
}

#[cfg(unix)]
#[test]
fn a_read_only_workspace_can_be_read_and_not_written() {
    use std::os::unix::fs::PermissionsExt as _;
    let place = imported();
    let folders: Vec<PathBuf> = tree(&place.work().join(".career"))
        .into_iter()
        .filter(|p| p.is_dir())
        .chain([place.work().join(".career")])
        .collect();
    let set = |mode| {
        folders.iter().for_each(|f| fs::set_permissions(f, fs::Permissions::from_mode(mode)).unwrap());
    };
    set(0o500);
    // The administrator writes anyway: nothing to see then.
    let enforced = fs::write(place.work().join(".career/probe"), "").is_err();
    let read = place.run(&["status"]);
    let write = place.run(&["ingest", "posting.txt", "--json"]);
    let doctor = place.run(&["doctor"]);
    set(0o700);
    if enforced {
        read.ok();
        write.fails(1, "read_only_fs");
        assert!(doctor.out.contains("[!!] writable"), "{}", doctor.out);
    }
}

// --- which workspace ------------------------------------------------------------------------------------

#[test]
fn the_workspace_is_the_named_one_or_the_closest_above() {
    let place = Place::started();
    let deep = place.work().join("a/b/c");
    fs::create_dir_all(&deep).unwrap();
    let inner = place.work().join("a");
    in_folder(&place, &inner, &["init", "--lang", "en"]).ok();
    let language = |folder: &Path, args: &[&str], env: Option<&Path>| {
        let mut command = place.command();
        command.current_dir(folder).args(args).args(["config", "--json"]);
        if let Some(env) = env {
            command.env("CURRICLE_WORKSPACE", env);
        }
        finish(command.output().unwrap()).ok().json()["settings"]["language"].clone()
    };
    let work = place.work();
    assert_eq!(language(&deep, &[], None), "en");
    assert_eq!(language(&work, &[], None), "it");
    assert_eq!(language(&deep, &[], Some(&work)), "it");
    assert_eq!(language(&deep, &["-C", work.to_str().unwrap()], Some(&inner)), "it");
    let folder = work.join(".career");
    assert_eq!(language(&deep, &["--workspace", folder.to_str().unwrap()], None), "it");
    in_folder(&place, &deep, &["-C", "nowhere", "status"]).fails(7, "no_workspace");
}

#[test]
fn init_and_restore_write_where_the_workspace_option_says() {
    let place = imported();
    fs::create_dir_all(place.work().join("named")).unwrap();
    fs::create_dir_all(place.work().join("back")).unwrap();
    place.run(&["-C", "named", "init"]).ok();
    assert!(place.work().join("named/.career/career.json").is_file());
    place.run(&["init", "named", "--json"]).fails(7, "workspace_exists");
    place.run(&["backup", "copy"]).ok();
    place.run(&["-C", "back/.career", "restore", "copy"]).ok();
    assert_eq!(place.read("back/.career/career.json"), place.read(".career/career.json"));
}

#[cfg(unix)]
#[test]
fn only_the_owner_can_read_the_workspace() {
    use std::os::unix::fs::PermissionsExt as _;
    let place = finished();
    // The copy of the test has its own modes: the program has to write everything again.
    fs::remove_dir_all(place.work().join(".career")).unwrap();
    fs::remove_dir_all(place.work().join("applications")).unwrap();
    place.run(&["init", "--lang", "it"]).ok();
    place.run(&["ingest", "cv.md", "site.html"]).ok();
    place.replay(|_| false);
    place.run(&["backup", "copy"]).ok();
    for root in [".career", "copy", "applications"] {
        let root = place.work().join(root);
        for path in tree(&root).into_iter().chain([root.clone()]) {
            let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            let wanted = if path.is_dir() { 0o700 } else { 0o600 };
            assert_eq!(mode, wanted, "{}: {mode:o}", path.display());
        }
    }
}

#[test]
fn nothing_private_enters_a_repository() {
    let place = finished();
    assert_eq!(place.read(".career/.gitignore"), "*\n");
    assert_eq!(place.read("applications/.gitignore"), "*\n");
}

#[test]
fn a_profile_edited_by_hand_is_not_overwritten() {
    let place = imported();
    let page = place.read(".career/PROFILE.md");
    let latin1: &[u8] = b"# Profilo\n\nPerch\xE9 s\xEC.\n";
    let edited = format!("{page}\nUna mia nota.\n");
    for mine in [edited.as_bytes(), latin1, b"solo una riga"] {
        fs::write(place.work().join(".career/PROFILE.md"), mine).unwrap();
        place.run(&["config", "--forbid", "sinergia"]).ok();
        place.run(&["config", "--allow", "sinergia"]).ok();
        assert_eq!(fs::read(place.work().join(".career/PROFILE.md")).unwrap(), mine);
        assert!(place.run(&["status"]).ok().out.contains("edited by hand"));
    }
    // Removed, it is written again.
    fs::remove_file(place.work().join(".career/PROFILE.md")).unwrap();
    place.run(&["config", "--forbid", "passione"]).ok();
    assert!(!place.run(&["status"]).ok().out.contains("edited by hand"));
}

// --- backups --------------------------------------------------------------------------------------------

#[test]
fn a_backup_opens_and_comes_back_whole() {
    let place = finished();
    place.run(&["backup", "copy"]).ok();
    place.run(&["backup", "copy", "--json"]).fails(8, "target_exists");
    // Never over a workspace.
    let before = place.read(".career/career.json");
    place.run(&["restore", "copy", "--json"]).fails(7, "workspace_exists");
    assert_eq!(place.read(".career/career.json"), before);

    let other = place.work().join("other");
    fs::create_dir_all(&other).unwrap();
    in_folder(&place, &other, &["restore", "../copy"]).ok();
    assert_eq!(place.read("other/.career/career.json"), before);
    in_folder(&place, &other, &["validate"]).ok();
    // The approved files came back too, and leave the workspace as they were printed.
    in_folder(&place, &other, &["export", "--to", "out"]).ok();
}

#[test]
fn a_damaged_backup_is_not_restored() {
    let place = imported();
    let text = first_text(&place).file_name().unwrap().to_str().unwrap().to_string();
    let damage = [("text_changed", format!("texts/{text}")), ("state_damaged", "career.json".to_string())];
    for (code, file) in damage {
        let copy = format!("copy-{code}");
        place.run(&["backup", &copy]).ok();
        fs::write(place.work().join(&copy).join(".career").join(file), "broken").unwrap();
        let target = place.work().join(format!("into-{code}"));
        fs::create_dir_all(&target).unwrap();
        let from = format!("../{copy}");
        in_folder(&place, &target, &["restore", &from]).fails(7, code);
        assert!(!target.join(".career").exists(), "{code}");
    }
    in_folder(&place, &place.work(), &["-C", "elsewhere", "restore", "no-backup"]).fails(7, "no_workspace");
}

// --- deletions ------------------------------------------------------------------------------------------

/// Sentences of the resume that no other document of the scenario holds.
const ONLY_IN_THE_CV: [&str; 5] = [
    "gruppo di 5 persone nella migrazione",
    "costi cloud del 30%",
    "dato una mano al reparto vendite",
    "gestito il budget del reparto",
    "curato i rilasci con Jenkins",
];

/// The files of the workspace that still hold one of these sentences.
fn holding(place: &Place, sentences: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    for path in tree(&place.work().join(".career")).into_iter().filter(|p| p.is_file()) {
        let text = String::from_utf8_lossy(&fs::read(&path).unwrap()).to_lowercase();
        for sentence in sentences {
            if text.contains(&sentence.to_lowercase()) {
                found.push(format!("{}: {sentence}", path.display()));
            }
        }
    }
    found
}

#[test]
fn forgetting_a_source_removes_every_trace_of_it() {
    let cv = fs::read_to_string(scenario().join("cv.md")).unwrap();
    for sentence in ONLY_IN_THE_CV {
        assert!(cv.contains(sentence), "{sentence}");
    }
    let place = finished();
    place.run(&["render", "--preview"]).ok();
    assert!(!holding(&place, &ONLY_IN_THE_CV).is_empty());
    let printed = place.work().join(PRINTED);
    assert!(printed.join("resume.pdf").is_file() && printed.join("preview-classic.pdf").is_file());

    let before = tree(&place.work());
    let state = place.read(".career/career.json");
    let plan = place.run(&["forget", "s1", "--dry-run", "--json"]).ok().json();
    assert_eq!(plan["removal"]["sources"][0], "s1");
    place.run(&["forget", "s1", "--json"]).fails(5, "confirmation_needed");
    place.run(&["forget", "s99", "--yes"]).fails(3, "unknown_source");
    assert_eq!((tree(&place.work()), place.read(".career/career.json")), (before, state));

    let done = place.run(&["forget", "s1", "--yes"]).ok();
    // The package left the workspace: the person is told where it is.
    assert!(done.out.contains(PACKAGE), "{}", done.out);
    assert_eq!(holding(&place, &ONLY_IN_THE_CV), Vec::<String>::new());
    assert!(!printed.exists(), "printed files stayed");
    place.run(&["validate"]).ok();
    place.run(&["next"]).ok();
}

#[test]
fn an_approved_fact_can_be_taken_back_alone() {
    let place = finished();
    let state = career(&place);
    let drafts = |state: &Value| state.to_string().matches("\"positioning\"").count();
    assert!(drafts(&state) > 0);
    // A fact that the resume uses.
    let used = &state["applications"][0]["drafts"][0]["resume"]["positions"][0]["lines"][0]["facts"][0];
    let id = used.as_str().unwrap();
    let plan = place.run(&["forget", id, "--dry-run"]).ok();
    assert!(plan.out.starts_with("Would take back:") && plan.out.contains("a1/d"), "{}", plan.out);
    let done = place.run(&["forget", id, "--yes"]).ok();
    assert!(done.out.starts_with("Taken back:"), "{}", done.out);
    let state = career(&place);
    let fact = state["facts"].as_array().unwrap().iter().find(|f| f["id"] == id).unwrap();
    assert_eq!(fact["decision"]["status"], "rejected");
    assert_eq!(drafts(&state), 0);
    // The documents stay, and so does the no: a second time there is nothing to take back.
    assert!(!holding(&place, &ONLY_IN_THE_CV).is_empty());
    place.run(&["forget", id, "--yes"]).fails(3, "unknown_source");
    place.run(&["validate"]).ok();
    place.run(&["next"]).ok();
}

#[test]
fn forgetting_removes_the_packet_of_an_open_task() {
    let place = stopped_at("confirm-facts");
    let tasks = place.work().join(".career/state/tasks");
    assert!(!holding(&place, &ONLY_IN_THE_CV[..1]).is_empty() && !tree(&tasks).is_empty());
    place.run(&["forget", "s1", "--yes"]).ok();
    assert_eq!(tree(&tasks), Vec::<PathBuf>::new());
    assert_eq!(holding(&place, &ONLY_IN_THE_CV), Vec::<String>::new());
}

#[test]
fn forgetting_also_rewrites_a_profile_edited_by_hand_and_says_so() {
    let place = stopped_at("confirm-identity");
    let page = format!("{}\nUna mia nota.\n", place.read(".career/PROFILE.md"));
    place.write(".career/PROFILE.md", &page);
    assert!(!holding(&place, &ONLY_IN_THE_CV).is_empty());
    let plan = place.run(&["forget", "s1", "--dry-run"]).ok();
    assert!(plan.out.contains("PROFILE.md, edited by hand"), "{}", plan.out);
    assert_eq!(place.read(".career/PROFILE.md"), page);
    place.run(&["forget", "s1", "--yes"]).ok();
    assert_eq!(holding(&place, &ONLY_IN_THE_CV), Vec::<String>::new());
    assert!(!place.read(".career/PROFILE.md").contains("Una mia nota"));
}

#[test]
fn forgetting_a_source_removes_the_sentence_that_the_voice_guide_took_from_it() {
    let place = stopped_at("need_job");
    place.run(&["forget", "s1", "--yes"]).ok();
    assert_eq!(holding(&place, &["portale prenotazioni"]), Vec::<String>::new());
}

#[test]
fn forgetting_a_source_removes_the_contacts_that_only_it_had() {
    let place = stopped_at("need_job");
    place.run(&["forget", "s1", "--yes"]).ok();
    assert_eq!(holding(&place, &["giulia.esempio@example.com"]), Vec::<String>::new());
}

#[test]
fn delete_removes_the_workspace_and_nothing_else() {
    let place = finished();
    let before = tree(&place.work());
    let plan = place.run(&["delete", "--dry-run", "--json"]).ok().json();
    assert_eq!(plan["dry_run"], true);
    place.run(&["delete", "--json"]).fails(5, "confirmation_needed");
    assert_eq!(tree(&place.work()), before);
    place.run(&["delete", "--yes"]).ok();
    let kept: Vec<_> = before.into_iter().filter(|p| !p.starts_with(place.work().join(".career"))).collect();
    assert_eq!(tree(&place.work()), kept);
}

// --- the package and the history ------------------------------------------------------------------------

#[test]
fn export_to_a_folder_and_dry_run() {
    let place = finished();
    let before = tree(&place.work());
    let state = place.read(".career/career.json");
    let plan = place.run(&["export", "--to", "out", "--dry-run", "--json"]).ok().json();
    assert_eq!(plan["folder"], "out");
    assert_eq!((tree(&place.work()), place.read(".career/career.json")), (before, state));
    let done = place.run(&["export", "--to", "out", "--json"]).ok().json();
    assert_eq!(done["files"], plan["files"]);
    for name in done["files"].as_array().unwrap() {
        assert!(place.work().join("out").join(name.as_str().unwrap()).is_file(), "{name}");
    }
}

/// Every file below a folder with its bytes. `tree` gives only the names.
fn contents(folder: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let files = tree(folder).into_iter().filter(|p| Path::new(p).is_file());
    files.map(|p| (p.clone(), fs::read(&p).unwrap())).collect()
}

/// What the skill does when the person says that they sent a version.
#[test]
fn the_version_that_was_sent_stays_as_it_was() {
    let place = finished();
    assert!(place.run(&["job", "list"]).ok().out.contains("exported to applications/a1-"));
    let sent = "applications/sent-esempio-2026-12-22";
    place.run(&["export", "--to", sent]).ok();
    assert!(place.run(&["job", "list"]).ok().out.contains(&format!("exported to {sent}")));
    let before = contents(&place.work().join(sent));
    let later = place.run(&["export", "--json"]).ok().json();
    assert_eq!(place.run(&["job", "list", "--json"]).ok().json()[0]["exported"], later["folder"]);
    assert_ne!(later["folder"], sent);
    assert_eq!(contents(&place.work().join(sent)), before);
}

/// The same folder name for a second application on the same day must not replace what was sent.
#[test]
fn another_version_does_not_replace_the_one_that_was_sent() {
    let place = finished();
    let sent = "applications/sent-esempio-2026-12-22";
    place.run(&["export", "--to", sent]).ok();
    // As if the folder held the package of another version: its printed files have other checksums.
    let path = format!("{sent}/private/manifest.json");
    let mut manifest: serde_json::Map<String, Value> = serde_json::from_str(&place.read(&path)).unwrap();
    manifest.shift_remove("checksum");
    let old = "%PDF of another version";
    manifest["files"]["resume.pdf"] = curricle_core::model::sha256(old.as_bytes()).into();
    manifest["written"]["Giulia-Esempio-CV.pdf"] = curricle_core::model::sha256(old.as_bytes()).into();
    let checksum = curricle_core::model::hash_of(&manifest);
    manifest.insert("checksum".into(), checksum.into());
    place.write(&path, &serde_json::to_string_pretty(&manifest).unwrap());
    place.write(&format!("{sent}/Giulia-Esempio-CV.pdf"), old);
    let before = contents(&place.work().join(sent));
    let refused = place.run(&["export", "--to", sent]).fails(7, "would_overwrite");
    assert!(refused.err.contains("another version"), "{}", refused.err);
    assert_eq!(contents(&place.work().join(sent)), before);
    // With the consent of the person the plan says what would be lost, and the command does it.
    let plan = place.run(&["export", "--to", sent, "--replace", "--dry-run", "--json"]).ok().json();
    assert_eq!(plan["refused"], json!([]));
    assert!(plan["replaced"].as_array().unwrap().contains(&json!("Giulia-Esempio-CV.pdf")), "{plan}");
    place.run(&["export", "--to", sent, "--replace"]).ok();
    assert_ne!(contents(&place.work().join(sent)), before);
}

#[test]
fn nothing_is_exported_into_the_workspace_itself() {
    let place = finished();
    let before = tree(&place.work().join(".career"));
    for inside in [".career", "./.career/sent", "applications/../.career/new/folder"] {
        place.run(&["export", "--to", inside]).fails(7, "target_blocked");
    }
    assert_eq!(tree(&place.work().join(".career")), before);
}

#[test]
fn without_documents_a_wish_says_what_is_missing() {
    let place = finished();
    place.run(&["forget", "s1", "--yes"]).ok();
    place.run(&["forget", "s2", "--yes"]).ok();
    let run = place.run(&["layout"]).fails(3, "step_first");
    assert!(run.err.contains("import them") && !run.err.contains("another step"), "{}", run.err);
}

#[test]
fn files_changed_after_the_approval_are_not_exported() {
    let changed: fn(&Path) = |p| fs::write(p, "another file").unwrap();
    let removed: fn(&Path) = |p| fs::remove_file(p).unwrap();
    for (change, code) in [(changed, "file_changed"), (removed, "file_missing")] {
        let place = finished();
        change(&place.work().join(PRINTED).join("resume.pdf"));
        let run = place.run(&["export", "--to", "out", "--json"]).fails(6, code);
        assert_eq!(run.json()["error"]["code"], json!(code));
        assert!(!place.work().join("out").exists());
    }
}

#[test]
fn history_tells_what_happened_one_event_per_line() {
    let place = finished();
    let lines = place.run(&["history", "--json"]).ok().out;
    let events: Vec<Value> = lines.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(events.first().unwrap()["what"], "init");
    assert_eq!(events.last().unwrap()["what"], "export");
    assert_eq!(place.run(&["history"]).ok().out.lines().count(), events.len());
    assert!(!lines.contains("Giulia"), "no personal data in the history");
}

// --- what export finds in its folder ---------------------------------------------------------------------

#[test]
fn export_does_not_replace_what_the_person_wrote() {
    let place = finished();
    // The same package again, and a package that changed only because time passed.
    place.run(&["export"]).ok();
    let edited = format!("{PACKAGE}/Giulia-Esempio-CV.docx");
    place.write(&edited, "MY HAND EDITS");
    let run = place.run(&["export", "--json"]).fails(7, "would_overwrite");
    assert!(run.out.contains("Giulia-Esempio-CV.docx") && run.out.contains("--replace"), "{}", run.out);
    assert_eq!(place.read(&edited), "MY HAND EDITS");

    fs::create_dir_all(place.work().join("own/private")).unwrap();
    let own = ["own/Giulia-Esempio-CV.pdf", "own/private/resume.md", "own/private/manifest.json"];
    for name in own {
        place.write(name, "{\"mine\": true}");
    }
    let before = tree(&place.work().join("own"));
    let plan = place.run(&["export", "--to", "own", "--dry-run", "--json"]).ok().json();
    assert_eq!(plan["refused"].as_array().unwrap().len(), 3, "{plan}");
    assert!(plan["new"].as_array().unwrap().len() > 3, "{plan}");
    place.run(&["export", "--to", "own", "--json"]).fails(7, "would_overwrite");
    assert_eq!(tree(&place.work().join("own")), before);
    for name in own {
        assert_eq!(place.read(name), "{\"mine\": true}");
    }
    place.run(&["export", "--to", "own", "--replace"]).ok();
    assert!(fs::read(place.work().join(own[0])).unwrap().starts_with(b"%PDF"));
    let plan = place.run(&["export", "--to", "own", "--dry-run", "--json"]).ok().json();
    assert_eq!(plan["refused"], json!([]));
    assert!(plan["equal"].as_array().unwrap().len() > 3, "{plan}");
}

#[test]
fn export_replaces_what_it_wrote_itself() {
    let place = finished();
    place.run(&["export", "--to", "out"]).ok();
    // As after a new version: the file and its checksum in the manifest are the ones of last time.
    let manifest = place.read("out/private/manifest.json");
    let mut manifest: serde_json::Map<String, Value> = serde_json::from_str(&manifest).unwrap();
    manifest.shift_remove("checksum");
    let old = "an earlier version";
    manifest["written"]["private/resume.md"] = curricle_core::model::sha256(old.as_bytes()).into();
    let checksum = curricle_core::model::hash_of(&manifest);
    manifest.insert("checksum".into(), checksum.into());
    place.write("out/private/manifest.json", &serde_json::to_string_pretty(&manifest).unwrap());
    place.write("out/private/resume.md", old);
    let plan = place.run(&["export", "--to", "out", "--dry-run", "--json"]).ok().json();
    assert_eq!(plan["replaced"], json!(["private/resume.md", "private/manifest.json"]), "{plan}");
    place.run(&["export", "--to", "out"]).ok();
    assert_ne!(place.read("out/private/resume.md"), old);
}

#[cfg(unix)]
#[test]
fn export_does_not_write_through_a_link() {
    use std::os::unix::fs::symlink;
    let place = finished();
    let victim = place.work().join("victim");
    fs::create_dir_all(&victim).unwrap();
    fs::write(victim.join("manifest.json"), "mine").unwrap();
    for (folder, link, to) in [
        ("folder-link", "folder-link/private", victim.clone()),
        ("file-link", "file-link/Giulia-Esempio-CV.pdf", victim.join("manifest.json")),
    ] {
        fs::create_dir_all(place.work().join(folder)).unwrap();
        symlink(&to, place.work().join(link)).unwrap();
        for extra in [&[][..], &["--replace"]] {
            let args = [&["export", "--to", folder, "--json"][..], extra].concat();
            place.run(&args).fails(3, "linked_folder");
        }
        let entries = fs::read_dir(place.work().join(folder)).unwrap().count();
        assert_eq!(entries, 1, "{folder} was written into");
    }
    // The default folder is checked from the folder of the workspace down.
    fs::remove_dir_all(place.work().join("applications")).unwrap();
    symlink(&victim, place.work().join("applications")).unwrap();
    place.run(&["export", "--json"]).fails(3, "linked_folder");
    assert_eq!(tree(&victim), [victim.join("manifest.json")]);
    assert_eq!(fs::read_to_string(victim.join("manifest.json")).unwrap(), "mine");
}

// --- a workspace that does not load ----------------------------------------------------------------------

#[test]
fn a_damaged_workspace_is_moved_aside_by_restore_and_removed_by_delete() {
    let place = imported();
    place.run(&["backup", "copy"]).ok();
    let good = place.read(".career/career.json");
    let text = first_text(&place);
    for (round, aside) in [".career-damaged-2026-12-22", ".career-damaged-2026-12-22-2"].iter().enumerate() {
        if round == 0 {
            place.write(".career/career.json", &good.replace("cv.md", "altro.md"));
        } else {
            fs::write(&text, "something else").unwrap();
        }
        let status = place.run(&["status", "--json"]).fails(7, "curricle restore FOLDER");
        assert!(status.out.contains("curricle delete"), "{}", status.out);
        let run = place.run(&["restore", "copy", "--json"]).ok().json();
        assert_eq!(run["moved"], *aside);
        assert!(place.work().join(aside).join("originals").is_dir(), "nothing is deleted");
        assert_eq!(place.read(".career/career.json"), good);
        place.run(&["validate"]).ok();
    }
    // A backup that does not open moves nothing.
    place.write(".career/career.json", "{ not json");
    place.run(&["restore", "no-backup", "--json"]).fails(7, "no_workspace");
    assert_eq!(place.read(".career/career.json"), "{ not json");
    let plan = place.run(&["delete", "--dry-run", "--json"]).ok().json();
    assert_eq!(plan["dry_run"], true);
    place.run(&["delete", "--yes"]).ok();
    assert!(!place.work().join(".career").exists());
}

/// A removal that stops halfway must not leave something that other commands take for the workspace.
#[cfg(unix)]
#[test]
fn delete_takes_the_workspace_out_of_the_way_before_removing_it() {
    use std::os::unix::fs::PermissionsExt as _;
    let place = imported();
    let stuck = place.work().join(".career/originals");
    fs::set_permissions(&stuck, fs::Permissions::from_mode(0o500)).unwrap();
    // The administrator removes anyway: nothing to see then.
    let enforced = fs::write(stuck.join("probe"), "").is_err();
    let run = place.run(&["delete", "--yes"]);
    let gone = !place.work().join(".career").exists();
    for name in [".career-deleted", ".career"] {
        let folder = place.work().join(name).join("originals");
        let _ = fs::set_permissions(folder, fs::Permissions::from_mode(0o700));
    }
    assert!(gone, "{}", run.err);
    if enforced {
        run.fails(1, ".career-deleted");
    }
}

/// Deleting must name every copy that it leaves behind.
#[test]
fn delete_and_forget_name_every_copy_that_stays() {
    let place = finished();
    place.run(&["export", "--to", "first"]).ok();
    place.run(&["export", "--to", "second"]).ok();
    place.run(&["export", "--to", "gone"]).ok();
    fs::remove_dir_all(place.work().join("gone")).unwrap();
    fs::create_dir(place.work().join(".career-damaged-2026-01-01")).unwrap();
    for args in [["delete", "--dry-run"], ["forget", "s1"]] {
        let run = place.run(&args);
        let said = format!("{}{}", run.out, run.err);
        for copy in ["first", "second", ".career-damaged-2026-01-01"] {
            assert!(said.contains(copy), "{args:?} does not name {copy}: {said}");
        }
        assert!(!said.contains("gone"), "{said}");
    }
}

/// A package is written whole or not at all.
#[test]
fn export_checks_every_place_before_it_writes_the_first_file() {
    let place = finished();
    let plan = place.run(&["export", "--to", "out", "--dry-run", "--json"]).ok().json();
    let last = plan["files"].as_array().unwrap().last().unwrap().as_str().unwrap().to_string();
    fs::create_dir_all(place.work().join("out").join(&last)).unwrap();
    let before = tree(&place.work());
    for args in [vec!["export", "--to", "out"], vec!["export", "--to", "out", "--replace"]] {
        let run = place.run(&args).fails(7, "target_blocked");
        assert!(run.err.contains(&last) && !run.err.contains("--replace"), "{}", run.err);
    }
    place.write("file", "mine");
    place.run(&["export", "--to", "file/below"]).fails(7, "target_blocked");
    assert_eq!(place.read("file"), "mine");
    fs::remove_file(place.work().join("file")).unwrap();
    assert_eq!(tree(&place.work()), before);
}

/// The person's own files beside a package are still documents.
#[test]
fn a_folder_with_a_package_gives_only_what_the_person_put_there() {
    let place = finished();
    place.run(&["export", "--to", "out"]).ok();
    place.write("out/letter.md", "I was a developer at Demo.");
    let run = place.run(&["ingest", "out", "--recursive", "--dry-run", "--json"]).ok().json();
    let names: Vec<_> = run["documents"].as_array().unwrap().iter().map(|d| d["name"].clone()).collect();
    assert_eq!(names, ["letter.md"], "{run}");
    assert!(run["skipped"].to_string().contains("part of a package"), "{run}");
}

/// Doing a step again must not cost what was approved when another step comes first.
#[test]
fn a_step_that_has_to_wait_loses_nothing() {
    let place = stopped_at("confirm-draft");
    let profile = |place: &Place| career(place)["applications"][0]["profile"].clone();
    let before = career(&place)["applications"].clone();
    assert!(before[0]["mapping"].is_object() && before[0]["profile"].is_object());
    // A new document has to be read before anything else.
    place.write("more.md", "In 2019 I was a developer at Demo.");
    place.run(&["ingest", "more.md"]).ok();
    for args in [vec!["match", "--again"], vec!["analyze"], vec!["layout"]] {
        place.run(&args).fails(3, "step_first");
        assert_eq!(career(&place)["applications"], before, "{args:?}");
    }
    // Also when the first step is an approval that strict mode keeps for the terminal.
    let place = stopped_after(2, "confirm-facts");
    place.run(&["config", "--strict", "true"]).ok();
    place.run(&["analyze"]).fails(3, "step_first");
    assert!(profile(&place).is_object());
    // A question of the interview is not the question about the voice.
    let place = stopped_after(5, "ask");
    let voice = career(&place)["voice"].clone();
    place.run(&["voice", "--again"]).fails(3, "step_first");
    assert_eq!(career(&place)["voice"], voice);
    let place = stopped_at("confirm-draft");
    place.run(&["voice", "--again"]).ok();
    let place = stopped_at("confirm-draft");
    place.run(&["analyze"]).ok();
    assert!(profile(&place).is_null(), "with nothing before it, the step starts");
}

/// Without its state the folder still holds the documents of the person.
#[test]
fn a_workspace_that_lost_its_state_is_not_reused_and_can_be_deleted_or_restored() {
    let place = imported();
    place.run(&["backup", "copy"]).ok();
    let lost = || fs::remove_file(place.work().join(".career/career.json")).unwrap();
    lost();
    place.run(&["status", "--json"]).fails(7, "state_damaged");
    place.run(&["init", "--json"]).fails(7, "state_damaged");
    let run = place.run(&["restore", "copy", "--json"]).ok().json();
    assert!(place.work().join(run["moved"].as_str().unwrap()).join("originals").is_dir());
    lost();
    place.run(&["delete", "--yes"]).ok();
    assert!(!place.work().join(".career").exists());
}

/// The checksum covers every field that is written, so a field added later stays out until it holds something.
#[test]
fn a_state_without_packages_is_written_as_before_the_field_existed() {
    assert!(career(&imported()).get("packages").is_none());
    let place = finished();
    place.run(&["export", "--to", "."]).ok();
    assert_eq!(career(&place)["packages"].to_string().matches("\".\"").count(), 1);
    let run = place.run(&["delete", "--dry-run"]).ok();
    assert!(!run.out.contains(": ,") && !run.out.contains(", ,"), "{}", run.out);
}
