//! Every other scenario of `fixtures/scenarios`, replayed with the real program up to its package.
#![allow(clippy::unwrap_used, clippy::panic, reason = "test code")]

mod common;

use common::{Place, scenarios, settings, strings};
use curricle_core::contacts;
use curricle_core::model::ContactField;

/// The folders that no other test replays: a new one is found here without any code.
fn names() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(scenarios())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_dir())
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .filter(|n| n != "backend-it")
        .collect();
    names.sort();
    names
}

fn replay(name: &str) {
    let place = Place::of(name);
    let imported = place.import();
    for file in settings(name)["files"].as_array().unwrap() {
        let text = place.read(file["name"].as_str().unwrap());
        for hit in contacts::find(&text).into_iter().filter(|h| h.field == ContactField::Email) {
            assert!(!imported.contains(&hit.value), "{name}: an address is shown: {imported}");
        }
    }
    place.replay(|_| false);

    let wanted = settings(name);
    let folder = place.work().join(wanted["package"].as_str().unwrap());
    let resume = std::fs::read_to_string(folder.join("private/resume.md")).unwrap();
    for present in strings(&wanted["present"]) {
        assert!(resume.contains(present), "{name}: {present:?} is missing: {resume}");
    }
    for absent in strings(&wanted["absent"]) {
        assert!(!resume.contains(absent), "{name}: {absent:?} reached the resume: {resume}");
    }
    let report: serde_json::Value =
        serde_json::from_slice(&std::fs::read(folder.join("private/ats-report.json")).unwrap()).unwrap();
    assert!(report["checks"].as_array().unwrap().iter().all(|c| c["status"] != "fail"), "{name}: {report:#}");
    place.run(&["validate"]).ok();
    place.run(&["audit"]).ok();
}

#[test]
fn every_person_reaches_the_package() {
    let names = names();
    assert!(names.len() >= 3, "{names:?}");
    // Together, so that a new scenario does not make the file slower by its whole length.
    std::thread::scope(|s| {
        for name in &names {
            s.spawn(move || replay(name));
        }
    });
}
