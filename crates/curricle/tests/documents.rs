//! What the documents of the project show is what the program says.
#![allow(clippy::unwrap_used, reason = "test code")]

mod common;

use common::Place;
use serde_json::Value;

#[test]
fn the_readme_shows_a_real_refusal() {
    let place = Place::started();
    place.import();
    place.replay(|kind| kind == "compose");
    let step = place.run(&["next", "--json"]).ok().json();
    let steps: Vec<Value> =
        serde_json::from_str(&std::fs::read_to_string(common::scenario().join("steps.json")).unwrap())
            .unwrap();
    let mut answer = steps.into_iter().find(|s| s["expect"] == "compose").unwrap()["answer"].take();
    // The person helped the sales team with reports (f4). An agent in a hurry makes them the leader, with a number.
    let line = |text: &str| serde_json::json!({ "text": text, "facts": ["f4"] });
    let job = answer["positions"].as_array_mut().unwrap().iter_mut().find(|e| e["entry"] == "e1").unwrap();
    job["lines"] = serde_json::json!([
        line("Guidato il reparto vendite con report in SQL"),
        line("Aiutato il reparto vendite con 25 report in SQL")
    ]);
    let id = step["task"]["id"].as_str().unwrap();
    std::fs::write(place.work().join(step["task"]["answer"].as_str().unwrap()), answer.to_string()).unwrap();
    let refused = place.run(&["submit", id]);
    assert_eq!(refused.code, 3, "{}", refused.err);
    let readme = include_str!("../../../README.md");
    let shown = format!("$ curricle submit {id}\n{}", refused.err.trim());
    assert!(readme.contains(&shown), "write this in README.md:\n{shown}");
}
