//! The whole flow without any I/O: recorded answers of an agent and of a person, replayed against the engine.

#![allow(clippy::unwrap_used, clippy::panic, reason = "test code")]

use std::collections::BTreeMap;
use std::path::PathBuf;

use curricle_core::ats::Report;
use curricle_core::contacts;
use curricle_core::dates::YearMonth;
use curricle_core::document::Format;
use curricle_core::flow::{self, Step};
use curricle_core::ledger::{self, Texts};
use curricle_core::model::*;
use curricle_core::resume::{self, Render, Stage};
use curricle_core::tasks::{self, Context, Task, TaskKind};
use curricle_text::{Lang, normalize};
use serde_json::Value;

const NOW: &str = "2026-12-22T10:00:00Z";
const TODAY: YearMonth = YearMonth { year: 2026, month: Some(12) };

struct Run {
    career: Career,
    texts: Texts,
}

fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/scenarios/backend-it")
}

impl Run {
    fn new() -> Self {
        Self { career: Career::new(Lang::It), texts: Texts::default() }
    }

    fn import(&mut self, name: &str, text: &str) {
        let text = normalize::normalize(text).text;
        let hash = sha256(text.as_bytes());
        self.texts.0.insert(hash.clone(), text.clone());
        let id = self.career.new_id("s");
        for hit in contacts::find(&text) {
            if !self.career.identity.found.iter().any(|f| f.value == hit.value) {
                self.career.identity.found.push(Found {
                    field: hit.field,
                    value: hit.value,
                    source: id.clone(),
                });
            }
        }
        self.career.sources.push(Source {
            id,
            kind: SourceKind::Own,
            name: name.into(),
            format: Format::Markdown,
            channel: Channel::File,
            original: hash.clone(),
            text: hash,
            added: NOW.into(),
            lang: Lang::It,
            extracted: false,
            notes: vec![],
            question: None,
            corrects: None,
        });
    }

    fn step(&mut self) -> Step {
        flow::prepare(&mut self.career);
        flow::next(&self.career, TODAY)
    }

    fn open(&mut self, kind: &TaskKind) {
        let id = self.career.new_id("t");
        let input = tasks::input_hash(&self.career, kind);
        self.career.task =
            Some(Task { id, kind: kind.clone(), input, refused: 0, created: NOW.into(), issues: vec![] });
    }

    fn submit(&mut self, answer: &Value) -> Result<String, Vec<ledger::Issue>> {
        let cx = Context { now: NOW.into(), today: TODAY, channel: Channel::Relayed };
        tasks::submit(&mut self.career, &mut self.texts, &answer.to_string(), &cx)
    }

    fn command(&mut self, argv: &[&str]) {
        match argv {
            ["job", "add", file] => {
                let text = normalize::normalize(&std::fs::read_to_string(folder().join(file)).unwrap()).text;
                let hash = sha256(text.as_bytes());
                self.texts.0.insert(hash.clone(), text);
                let id = self.career.new_id("a");
                let post = Post {
                    name: (*file).into(),
                    channel: Channel::File,
                    original: hash.clone(),
                    text: hash,
                    lang: Lang::It,
                    notes: vec![],
                };
                self.career.applications.push(Application::new(&id, "contoso", NOW, Some(post), Lang::It));
                self.career.active = Some(id);
            }
            ["render"] => {
                let app = self.career.application().unwrap().clone();
                let draft = flow::current_draft(&app).unwrap();
                let doc = resume::assemble(&self.career, &app, draft, TODAY, Stage::Final).unwrap();
                let id = draft.id.clone();
                let render = Render {
                    input: hash_of(&doc),
                    at: NOW.into(),
                    pages: 1,
                    files: BTreeMap::new(),
                    report: Report { checks: vec![], recovered: 100.0 },
                };
                self.career
                    .application_mut()
                    .unwrap()
                    .drafts
                    .iter_mut()
                    .find(|d| d.id == id)
                    .unwrap()
                    .render = Some(render);
            }
            ["export"] => {
                self.career.application_mut().unwrap().drafts.last_mut().unwrap().exported =
                    Some("out".into());
            }
            other => panic!("unknown command {other:?}"),
        }
    }

    /// Replay the recorded steps until `stop` says so, and return the step that was reached.
    fn replay(&mut self, stop: impl Fn(&str) -> bool) {
        let steps: Vec<Value> =
            serde_json::from_str(&std::fs::read_to_string(folder().join("steps.json")).unwrap()).unwrap();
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
            assert_eq!(name, expected, "step {i}: {step:?}");
            match step {
                Step::Task(kind) => {
                    if let (TaskKind::Review { role }, Some(wanted)) = (&kind, recorded["role"].as_str()) {
                        assert_eq!(role, wanted, "step {i}");
                    }
                    self.open(&kind);
                    let packet = tasks::packet(&self.career, &self.texts, &kind, TODAY);
                    assert!(
                        packet.files.iter().all(|(_, text)| text.len() < 20_000),
                        "step {i}: a file is too long"
                    );
                    for (name, text) in &packet.files {
                        assert!(!text.contains("giulia.esempio@"), "step {i}: {name} shows the email");
                    }
                    if let Err(issues) = self.submit(&recorded["answer"]) {
                        panic!("step {i} ({expected}): {issues:#?}");
                    }
                    assert!(ledger::integrity(&self.career, &self.texts).is_empty(), "step {i}");
                }
                Step::Done { .. } => return,
                _ => {
                    let argv: Vec<&str> =
                        recorded["run"].as_array().unwrap().iter().map(|a| a.as_str().unwrap()).collect();
                    self.command(&argv);
                }
            }
        }
    }

    fn started() -> Self {
        let mut run = Self::new();
        run.import("cv.md", &std::fs::read_to_string(folder().join("cv.md")).unwrap());
        run.import("site.html", "# Chi sono\n\n## Progetti\n\n### Orario Aperto\n\nNel 2022 ho creato Orario Aperto, una libreria open source in Python che legge gli orari dei trasporti pubblici. La mantengo da sola e la usano due comuni.\n");
        run
    }
}

#[test]
fn a_person_reaches_the_final_files() {
    let mut run = Run::started();
    run.replay(|_| false);
    let app = run.career.application().unwrap();
    let draft = flow::current_draft(app).unwrap();
    let doc = resume::assemble(&run.career, app, draft, TODAY, Stage::Final).unwrap();
    let text = doc.markdown();
    assert!(
        text.contains("Sviluppatrice backend con 9 anni di lavoro") || text.contains("con 8 anni di lavoro"),
        "{text}"
    );
    for wrong in ["40 servizi", "budget", "Terraform", "15 anni", "AWS"] {
        assert!(!text.contains(wrong), "{wrong} reached the resume");
    }
    assert!(text.contains("42 servizi"));
}

#[test]
fn an_answer_to_an_old_state_is_refused() {
    let mut run = Run::started();
    let Step::Task(kind) = run.step() else { panic!() };
    run.open(&kind);
    run.career.sources.remove(0);
    let answer = serde_json::json!({"facts": []});
    assert_eq!(run.submit(&answer).unwrap_err()[0].code, "stale_task");
    run.career.task = None;
    assert_eq!(run.submit(&answer).unwrap_err()[0].code, "duplicate_submit");
}

#[test]
fn unknown_fields_and_broken_json_are_refused_with_their_place() {
    let mut run = Run::started();
    let Step::Task(kind) = run.step() else { panic!() };
    run.open(&kind);
    let issues = run
        .submit(&serde_json::json!({"facts": [{"entry": "A", "kind": "work", "confidence": 1}]}))
        .unwrap_err();
    assert_eq!((issues[0].code.as_str(), issues[0].path.as_str()), ("schema_invalid", "facts[0].confidence"));
    assert_eq!(run.career.task.as_ref().unwrap().refused, 1);
    assert!(run.career.facts.is_empty(), "nothing enters the state");
}

#[test]
fn marked_items_cannot_be_approved_in_bulk() {
    let mut run = Run::started();
    run.replay(|next| next == "confirm-facts");
    let Step::Task(kind) = run.step() else { panic!() };
    run.open(&kind);
    let issues = run.submit(&serde_json::json!({"reply": "tutto ok", "approve_rest": true})).unwrap_err();
    assert_eq!(
        issues.iter().map(|i| (i.code.as_str(), i.path.as_str())).collect::<Vec<_>>(),
        [("needs_own_decision", "f5")]
    );
    let issues = run.submit(&serde_json::json!({"reply": "", "approve_rest": true, "decisions": [{"id": "f5", "verdict": "approve", "note": "sì"}]})).unwrap_err();
    assert_eq!(issues[0].code, "reply_missing");
}

#[test]
fn strict_mode_stops_the_agent_at_every_approval() {
    let mut run = Run::started();
    run.career.settings.strict = true;
    run.replay(|next| next == "confirm-facts");
    assert!(matches!(run.step(), Step::Wait { reason: "approve_in_terminal", .. }));
}

#[test]
fn the_audit_passes_and_every_line_leads_to_a_source() {
    let mut run = Run::started();
    run.replay(|_| false);
    let app = run.career.application().unwrap();
    let draft = flow::current_draft(app).unwrap();
    let audit = curricle_core::report::audit(&run.career, &run.texts, app, draft, TODAY);
    assert!(audit.passed, "{:#?}", audit.gates);
    assert!(audit.remarks.iter().any(|r| r.contains("protected")));
    for line in curricle_core::report::evidence(&run.career, app, draft, TODAY) {
        assert!(!line.facts.is_empty(), "{} has no source", line.text);
        for fact in line.facts {
            assert!(run.texts.0.values().any(|t| t.contains(&fact.quote)), "{}", fact.quote);
        }
    }
    let page = curricle_core::report::match_page(&run.career, app, Some(draft));
    assert!(page.contains("Non sono la probabilità") && page.contains("| r7 |"), "{page}");
}

#[test]
fn the_json_resume_holds_what_is_printed() {
    let mut run = Run::started();
    run.replay(|_| false);
    let app = run.career.application().unwrap();
    let json = curricle_core::jsonresume::export(&run.career, app, flow::current_draft(app).unwrap(), TODAY)
        .unwrap();
    assert_eq!(json["work"][0]["startDate"], "2021-03");
    assert_eq!(json["work"][0].get("endDate"), None);
    assert_eq!(json["education"][0]["endDate"], "2017");
    assert_eq!(json["projects"][0]["name"], "Orario Aperto");
    assert_eq!(json["languages"][1]["fluency"], "C1");
    assert!(!json.to_string().contains("Terraform"));
}

#[test]
fn in_strict_mode_only_a_terminal_approves() {
    let mut run = Run::started();
    run.replay(|next| next == "confirm-facts");
    run.career.settings.strict = true;
    let Step::Task(kind) = flow::pending(&run.career, TODAY) else { panic!() };
    run.open(&kind);
    let answer = serde_json::json!({"reply": "ok", "approve_rest": true, "decisions": [{"id": "f5", "verdict": "approve", "note": "sì"}]});
    assert_eq!(run.submit(&answer).unwrap_err()[0].code, "approve_in_terminal");
    let cx = Context { now: NOW.into(), today: TODAY, channel: Channel::Terminal };
    tasks::submit(&mut run.career, &mut run.texts, &answer.to_string(), &cx).unwrap();
}
