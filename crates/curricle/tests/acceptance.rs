//! The acceptance scenario of the project, with the real program and recorded answers instead of an AI.
#![allow(clippy::unwrap_used, reason = "test code")]

mod common;

use common::{Place, settings, strings};
use serde_json::Value;

const SCENARIO: &str = "backend-it";
const FOLDER: &str = "applications/a1-backend-engineer-python-balanced";

#[test]
fn from_an_old_resume_to_the_package() {
    let place = Place::started();
    let import = place.run(&["ingest", "cv.md", "site.html"]).ok();
    // The address of the person stays out, the hidden sentence of the page is shown for what it is.
    assert!(!import.out.contains("giulia.esempio@"), "{}", import.out);
    assert!(
        import.out.contains("hidden text") && import.out.contains("certificazione AWS"),
        "{}",
        import.out
    );
    place.replay(|_| false);

    let package = |name: &str| place.read(format!("{FOLDER}/private/{name}"));
    let json = |name: &str| serde_json::from_str::<Value>(&package(name)).unwrap();
    let resume = package("resume.md");
    let wanted = settings(SCENARIO);
    assert_eq!(wanted["package"], FOLDER);
    for present in strings(&wanted["present"]) {
        assert!(resume.to_lowercase().contains(&present.to_lowercase()), "{present} is missing: {resume}");
    }
    for absent in strings(&wanted["absent"]) {
        assert!(!resume.contains(absent), "{absent} reached the resume");
    }
    let ats = json("ats-report.json");
    assert_eq!(ats["recovered"], 100.0, "{ats:#}");
    assert!(ats["checks"].as_array().unwrap().iter().all(|c| c["status"] != "fail"), "{ats:#}");
    assert!(package("match-report.md").contains("Non sono la probabilità"));
    assert!(package("audit-report.md").contains("# Audit: passed"));
    let manifest = json("manifest.json");
    assert_eq!(manifest["approvals"]["files"]["reply"], "perfetto, approvo");
    for name in ["job-original.md", "interview-summary.md", "recruiter-review.md"] {
        assert!(!package(name).is_empty());
    }
    for name in [
        "job-profile.json",
        "match-report.json",
        "resume.json",
        "evidence-report.json",
        "editorial-report.json",
    ] {
        json(name);
    }
    let folder = place.work().join(FOLDER);
    let mut send: Vec<_> =
        std::fs::read_dir(folder).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    send.sort();
    assert_eq!(send, ["Giulia-Esempio-CV.docx", "Giulia-Esempio-CV.pdf", "private"]);

    // The PDF, read again by the public command, holds nothing from the private side.
    let pdf = format!("{FOLDER}/Giulia-Esempio-CV.pdf");
    let seen = place.run(&["ats", &pdf]).ok().out;
    assert!(seen.contains("Two independent readers give the same text"), "{seen}");
    for private in ["reperibilità è giusta", "allineamento", "curricle", "Contoso"] {
        assert!(!seen.contains(private), "{private} is in the PDF");
    }
    let gaps = place.run(&["gaps"]).ok().out;
    assert!(
        gaps.contains("r7 manca: Terraform") && gaps.contains("r8 parziale") && !gaps.contains("r3"),
        "{gaps}"
    );
    place.run(&["validate"]).ok();
    place.run(&["audit"]).ok();
    assert!(place.run(&["status"]).ok().out.contains("[x] package"));
}

#[test]
fn the_same_input_gives_the_same_files() {
    let bytes: Vec<_> = (0..2)
        .map(|_| {
            let place = Place::started();
            place.run(&["ingest", "cv.md", "site.html"]).ok();
            place.replay(|_| false);
            let read = |n: &str| std::fs::read(place.work().join(FOLDER).join(n)).unwrap();
            [
                read("Giulia-Esempio-CV.pdf"),
                read("Giulia-Esempio-CV.docx"),
                read("private/evidence-report.json"),
                read("private/manifest.json"),
            ]
        })
        .collect();
    assert!(bytes[0] == bytes[1], "two runs differ");
}

/// The PDFs in `docs/examples` say what the program prints today. To write them again after a change to a
/// template: `CURRICLE_WRITE_EXAMPLES=1 cargo test -p curricle --test acceptance examples`.
#[test]
fn the_published_examples_are_current() {
    let place = Place::started();
    place.run(&["ingest", "cv.md", "site.html"]).ok();
    place.replay(|_| false);
    place.run(&["render", "--preview"]).ok();
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/examples");
    for template in ["classic", "technical", "executive"] {
        let made = place
            .work()
            .join(format!(".career/applications/a1-backend-engineer-python/balanced/preview-{template}.pdf"));
        let published = folder.join(format!("{template}.pdf"));
        if std::env::var_os("CURRICLE_WRITE_EXAMPLES").is_some() {
            std::fs::copy(&made, &published).unwrap();
        }
        let text = |file: &std::path::Path| place.run(&["ats", file.to_str().unwrap()]).ok().out;
        assert_eq!(text(&made), text(&published), "{template}.pdf is old");
    }
}
