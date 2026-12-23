//! Runs the real program in an empty folder.
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::new_without_default,
    dead_code,
    unreachable_pub,
    missing_debug_implementations,
    reason = "test code; each test file uses a part"
)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::Value;

/// Folders of invented people, each with `scenario.json` and the recorded `steps.json`.
pub fn scenarios() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/scenarios")
}

/// The scenario that most tests start from.
pub fn scenario() -> PathBuf {
    scenarios().join("backend-it")
}

/// What `scenario.json` of a folder says.
pub fn settings(name: &str) -> Value {
    let path = scenarios().join(name).join("scenario.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap_or_else(|e| panic!("{name}: {e}"))
}

pub fn strings(value: &Value) -> Vec<&str> {
    value.as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default()
}

/// A folder with its own home, so that no test touches the computer it runs on.
pub struct Place {
    pub dir: tempfile::TempDir,
    scenario: String,
}

pub struct Run {
    pub code: i32,
    pub out: String,
    pub err: String,
}

impl Run {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.out).unwrap_or_else(|e| panic!("{e}: {}\n{}", self.out, self.err))
    }

    pub fn ok(self) -> Self {
        assert_eq!(self.code, 0, "{}\n{}", self.out, self.err);
        self
    }

    pub fn fails(self, code: i32, name: &str) -> Self {
        assert_eq!(self.code, code, "{}\n{}", self.out, self.err);
        assert!(
            self.out.contains(name) || self.err.contains(name),
            "expected {name}: {}\n{}",
            self.out,
            self.err
        );
        self
    }
}

impl Place {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("home")).unwrap();
        std::fs::create_dir_all(dir.path().join("work")).unwrap();
        Self { dir, scenario: "backend-it".into() }
    }

    pub fn work(&self) -> PathBuf {
        self.dir.path().join("work")
    }

    pub fn command(&self) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_curricle"));
        c.current_dir(self.work())
            .env_remove("CURRICLE_WORKSPACE")
            .env("HOME", self.dir.path().join("home"))
            .env("USERPROFILE", self.dir.path().join("home"))
            // 2026-12-22T10:00:00Z
            .env("SOURCE_DATE_EPOCH", "1797933600")
            .stdin(Stdio::null());
        c
    }

    pub fn run(&self, args: &[&str]) -> Run {
        finish(self.command().args(args).output().unwrap())
    }

    /// Copy the documents of the scenario and create a workspace.
    pub fn started() -> Self {
        Self::of("backend-it")
    }

    /// A workspace set up as `scenario.json` says, with its documents beside it and nothing imported yet.
    pub fn of(name: &str) -> Self {
        let mut place = Self::new();
        place.scenario = name.into();
        for entry in std::fs::read_dir(scenarios().join(name)).unwrap() {
            let path = entry.unwrap().path();
            let file = path.file_name().unwrap().to_str().unwrap();
            if file != "scenario.json" && file != "steps.json" {
                std::fs::copy(&path, place.work().join(file)).unwrap();
            }
        }
        let settings = settings(name);
        place.run(&["init", "--lang", settings["language"].as_str().unwrap()]).ok();
        if let Some(reviews) = settings["config"]["reviews"].as_str() {
            place.run(&["config", "--reviews", reviews]).ok();
        }
        if settings["config"]["strict"] == true {
            place.run(&["config", "--strict", "true"]).ok();
        }
        place
    }

    /// Import the documents that `scenario.json` lists, in its order.
    pub fn import(&self) -> String {
        let mut said = String::new();
        for file in settings(&self.scenario)["files"].as_array().unwrap() {
            let name = file["name"].as_str().unwrap();
            let kind = file["kind"].as_str().map(|k| format!("--{k}"));
            let mut args = vec!["ingest", name];
            args.extend(kind.as_deref());
            said += &self.run(&args).ok().out;
        }
        said
    }

    pub fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.work().join(name);
        std::fs::write(&path, text).unwrap();
        path
    }

    /// Replay the recorded answers of the scenario until `stop` says so.
    pub fn replay(&self, stop: impl Fn(&str) -> bool) {
        let path = scenarios().join(&self.scenario).join("steps.json");
        let steps: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let scenario = &self.scenario;
        let mut step = self.run(&["next", "--json"]).ok().json();
        for (i, recorded) in steps.iter().enumerate() {
            let expected = recorded["expect"].as_str().unwrap();
            if stop(expected) {
                return;
            }
            let name = step["task"]["kind"]
                .as_str()
                .or(step["reason"].as_str())
                .or(step["step"].as_str())
                .unwrap()
                .to_string();
            assert_eq!(name, expected, "{scenario} step {i}: {step:#}");
            step = if let Some(answer) = recorded.get("answer") {
                std::fs::write(
                    self.work().join(step["task"]["answer"].as_str().unwrap()),
                    answer.to_string(),
                )
                .unwrap();
                let run = self.run(&["submit", step["task"]["id"].as_str().unwrap(), "--json"]);
                assert_eq!(run.code, 0, "{scenario} step {i} ({expected}): {}", run.out);
                run.json()["next"].clone()
            } else if let Some(argv) = recorded.get("run") {
                let argv: Vec<&str> = argv.as_array().unwrap().iter().map(|a| a.as_str().unwrap()).collect();
                if step["step"] == "run" {
                    let asked: Vec<&str> =
                        step["argv"].as_array().unwrap().iter().map(|a| a.as_str().unwrap()).collect();
                    assert_eq!(asked[1..], argv[..], "{scenario} step {i}");
                }
                let said = self.run(&argv).ok().out;
                if argv == ["compare"] {
                    for wanted in strings(&settings(scenario)["compare"]) {
                        assert!(said.contains(wanted), "{scenario}: {wanted} is not compared: {said}");
                    }
                }
                self.run(&["next", "--json"]).ok().json()
            } else {
                return;
            };
        }
    }

    pub fn read(&self, path: impl AsRef<Path>) -> String {
        std::fs::read_to_string(self.work().join(path)).unwrap()
    }
}

pub fn finish(output: Output) -> Run {
    Run {
        code: output.status.code().unwrap_or(-1),
        out: String::from_utf8(output.stdout).unwrap(),
        err: String::from_utf8(output.stderr).unwrap(),
    }
}
