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

pub fn scenario() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/scenarios/backend-it")
}

/// A folder with its own home, so that no test touches the computer it runs on.
pub struct Place {
    pub dir: tempfile::TempDir,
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
        Self { dir }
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
        let place = Self::new();
        for file in ["cv.md", "site.html", "posting.txt"] {
            std::fs::copy(scenario().join(file), place.work().join(file)).unwrap();
        }
        place.run(&["init", "--lang", "it"]).ok();
        place
    }

    pub fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.work().join(name);
        std::fs::write(&path, text).unwrap();
        path
    }

    /// Replay the recorded answers of the scenario until `stop` says so.
    pub fn replay(&self, stop: impl Fn(&str) -> bool) {
        let steps: Vec<Value> =
            serde_json::from_str(&std::fs::read_to_string(scenario().join("steps.json")).unwrap()).unwrap();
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
            assert_eq!(name, expected, "step {i}: {step:#}");
            step = if let Some(answer) = recorded.get("answer") {
                std::fs::write(
                    self.work().join(step["task"]["answer"].as_str().unwrap()),
                    answer.to_string(),
                )
                .unwrap();
                let run = self.run(&["submit", step["task"]["id"].as_str().unwrap(), "--json"]);
                assert_eq!(run.code, 0, "step {i} ({expected}): {}", run.out);
                run.json()["next"].clone()
            } else if let Some(argv) = recorded.get("run") {
                let argv: Vec<&str> = argv.as_array().unwrap().iter().map(|a| a.as_str().unwrap()).collect();
                if step["step"] == "run" {
                    let asked: Vec<&str> =
                        step["argv"].as_array().unwrap().iter().map(|a| a.as_str().unwrap()).collect();
                    assert_eq!(asked[1..], argv[..], "step {i}");
                }
                self.run(&argv).ok();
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
