//! Replays the recorded answers of a scenario against the engine, with no program and no files written.
#![allow(clippy::unwrap_used, clippy::panic, dead_code, unreachable_pub, reason = "test code")]

use std::collections::BTreeMap;
use std::path::PathBuf;

use curricle_core::ats::Report;
use curricle_core::contacts;
use curricle_core::flow::{self, Step};
use curricle_core::ledger::{self, Texts};
use curricle_core::model::*;
use curricle_core::resume::{self, Render, Stage};
use curricle_core::tasks::{self, Context, Task, TaskKind};
use curricle_ingest::Limits;
use curricle_text::{Lang, normalize};
use serde::Deserialize;
use serde_json::Value;

use super::{NOW, TODAY};

/// What a scenario imports, how it is set up, and what its final resume must and must not say.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub language: String,
    pub files: Vec<File>,
    #[serde(default)]
    pub config: Config,
    pub present: Vec<String>,
    pub absent: Vec<String>,
    /// Folder that the real program writes; the replay with the program checks it.
    #[allow(dead_code, reason = "read by the replay with the real program")]
    pub package: String,
    /// What the comparison of versions must show.
    #[serde(default)]
    pub compare: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct File {
    pub name: String,
    #[serde(default)]
    pub kind: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub reviews: Option<ReviewDepth>,
    #[serde(default)]
    pub strict: bool,
}

pub fn scenarios() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/scenarios")
}

pub struct Run {
    pub name: &'static str,
    pub folder: PathBuf,
    pub scenario: Scenario,
    pub career: Career,
    pub texts: Texts,
}

impl Run {
    pub fn open(name: &'static str) -> Self {
        let folder = scenarios().join(name);
        let scenario: Scenario =
            serde_json::from_str(&std::fs::read_to_string(folder.join("scenario.json")).unwrap())
                .unwrap_or_else(|e| panic!("{name}: {e}"));
        let lang = lang(&scenario.language);
        let mut career = Career::new(lang);
        career.settings.reviews = scenario.config.reviews.unwrap_or_default();
        career.settings.strict = scenario.config.strict;
        let mut run = Self { name, folder, scenario, career, texts: Texts::default() };
        for i in 0..run.scenario.files.len() {
            let file = &run.scenario.files[i];
            let (name, kind) = (file.name.clone(), file.kind.clone());
            run.import(&name, kind.as_deref());
        }
        run
    }

    /// Read a file the way the program does, without the child process.
    pub fn read(&mut self, name: &str) -> (String, String, curricle_core::document::Format) {
        let bytes = std::fs::read(self.folder.join(name)).unwrap();
        let extracted = curricle_ingest::read(name, &bytes, &Limits::default()).unwrap();
        let text = normalize::normalize(&extracted.text).text;
        let hash = sha256(text.as_bytes());
        self.texts.0.insert(hash.clone(), text.clone());
        (text, hash, extracted.format)
    }

    pub fn import(&mut self, name: &str, kind: Option<&str>) {
        let kind = match kind {
            None => SourceKind::Own,
            Some("third-party") => SourceKind::ThirdParty,
            Some("voice") => SourceKind::Voice,
            Some(other) => panic!("unknown kind {other}"),
        };
        let (text, hash, format) = self.read(name);
        let id = self.career.new_id("s");
        if kind != SourceKind::Voice {
            for hit in contacts::find(&text) {
                if !self.career.identity.found.iter().any(|f| f.value == hit.value) {
                    self.career.identity.found.push(Found {
                        field: hit.field,
                        value: hit.value,
                        source: id.clone(),
                    });
                }
            }
        }
        let lang = Lang::detect(&text).unwrap_or(self.career.settings.language);
        self.career.sources.push(Source {
            id,
            kind,
            name: name.into(),
            format,
            channel: Channel::File,
            original: hash.clone(),
            text: hash,
            added: NOW.into(),
            lang,
            extracted: false,
            notes: vec![],
            question: None,
            corrects: None,
        });
    }

    pub fn step(&mut self) -> Step {
        flow::prepare(&mut self.career);
        flow::next(&self.career, TODAY)
    }

    pub fn open_task(&mut self, kind: &TaskKind) {
        let id = self.career.new_id("t");
        let input = tasks::input_hash(&self.career, kind);
        self.career.task = Some(Task {
            id,
            kind: kind.clone(),
            input,
            refused: 0,
            malformed: 0,
            created: NOW.into(),
            issues: vec![],
        });
    }

    pub fn submit(&mut self, answer: &Value) -> Result<String, Vec<ledger::Issue>> {
        let cx = Context { now: NOW.into(), today: TODAY, channel: Channel::Relayed };
        tasks::submit(&mut self.career, &mut self.texts, &answer.to_string(), &cx)
    }

    pub fn current_draft_mut(&mut self) -> &mut resume::Draft {
        let id = flow::current_draft(self.career.application().unwrap()).unwrap().id.clone();
        self.career.application_mut().unwrap().drafts.iter_mut().find(|d| d.id == id).unwrap()
    }

    /// The effect of a command of the program on the state.
    pub fn command(&mut self, argv: &[&str]) {
        match argv {
            ["job", "add", file] => {
                let (text, hash, _) = self.read(file);
                let lang = Lang::detect(&text).unwrap_or(self.career.settings.language);
                self.open_application(Some(Post {
                    name: (*file).into(),
                    channel: Channel::File,
                    original: hash.clone(),
                    text: hash,
                    lang,
                    notes: vec![],
                }));
            }
            ["job", "general"] => self.open_application(None),
            ["compose", "--variant", variant] => {
                self.career.application_mut().unwrap().variant = Some((*variant).into());
            }
            ["compare"] => {
                let app = self.career.application().unwrap();
                let page = curricle_core::report::compare_page(&self.career, app, TODAY);
                for wanted in &self.scenario.compare {
                    assert!(page.contains(wanted), "{}: {wanted} is not compared: {page}", self.name);
                }
            }
            ["config", "--forbid", word] => self.career.voice.rules.forbidden.push((*word).into()),
            ["render"] => {
                let app = self.career.application().unwrap().clone();
                let draft = flow::current_draft(&app).unwrap();
                let doc = resume::assemble(&self.career, &app, draft, TODAY, Stage::Final).unwrap();
                self.current_draft_mut().render = Some(Render {
                    input: hash_of(&doc),
                    at: NOW.into(),
                    pages: 1,
                    files: BTreeMap::new(),
                    report: Report { checks: vec![], recovered: 100.0 },
                });
            }
            ["export"] => self.current_draft_mut().exported = Some("out".into()),
            other => panic!("unknown command {other:?}"),
        }
    }

    pub fn open_application(&mut self, post: Option<Post>) {
        let lang = post.as_ref().map_or(self.career.settings.language, |p| p.lang);
        let id = self.career.new_id("a");
        self.career.applications.push(Application::new(&id, "application", NOW, post, lang));
        self.career.active = Some(id);
    }

    pub fn resume(&self) -> String {
        let app = self.career.application().unwrap();
        let draft = flow::current_draft(app).unwrap();
        resume::assemble(&self.career, app, draft, TODAY, Stage::Final).unwrap().markdown()
    }

    /// Replay the recorded steps until `stop` says so.
    pub fn replay(&mut self, stop: impl Fn(&str) -> bool) {
        let steps: Vec<Value> =
            serde_json::from_str(&std::fs::read_to_string(self.folder.join("steps.json")).unwrap()).unwrap();
        let scenario = self.name;
        for (i, recorded) in steps.iter().enumerate() {
            let expected = recorded["expect"].as_str().unwrap();
            if stop(expected) {
                return;
            }
            let step = self.step();
            let name = match &step {
                Step::Task(kind) => kind.name().to_string(),
                Step::Run { .. } => "run".into(),
                Step::Wait { reason, .. } => (*reason).into(),
                Step::Done { .. } => "done".into(),
            };
            assert_eq!(name, expected, "{scenario} step {i}: {step:?}");
            if let Some(answer) = recorded.get("answer") {
                let Step::Task(kind) = step else { panic!("{scenario} step {i}: nothing to answer") };
                if let (TaskKind::Review { role }, Some(wanted)) = (&kind, recorded["role"].as_str()) {
                    assert_eq!(role, wanted, "{scenario} step {i}");
                }
                self.open_task(&kind);
                let packet = tasks::packet(&self.career, &self.texts, &kind, TODAY);
                for (file, text) in &packet.files {
                    assert!(text.len() < 20_000, "{scenario} step {i}: {file} is too long");
                    for found in &self.career.identity.found {
                        let private = matches!(found.field, ContactField::Email | ContactField::Phone);
                        assert!(
                            !private || !text.contains(&found.value),
                            "{scenario} step {i}: {file} shows a contact"
                        );
                    }
                }
                if let Err(issues) = self.submit(answer) {
                    panic!("{scenario} step {i} ({expected}): {issues:#?}");
                }
                assert!(ledger::integrity(&self.career, &self.texts).is_empty(), "{scenario} step {i}");
            } else if let Some(run) = recorded.get("run") {
                let argv: Vec<&str> = run.as_array().unwrap().iter().map(|a| a.as_str().unwrap()).collect();
                self.command(&argv);
            } else {
                assert!(matches!(step, Step::Done { .. }), "{scenario} step {i} records nothing to do");
            }
        }
    }

    pub fn started() -> Self {
        Self::open("backend-it")
    }
}

pub fn lang(code: &str) -> Lang {
    match code {
        "it" => Lang::It,
        "en" => Lang::En,
        other => panic!("unknown language {other}"),
    }
}
