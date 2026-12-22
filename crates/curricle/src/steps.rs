//! `next` and `submit`: the loop between the engine and the agent.

use std::fmt::Write as _;
use std::path::Path;

use curricle_core::flow::{self, Step};
use curricle_core::model::{Channel, Decision, Effect, VoiceMode};
use curricle_core::tasks::{self, ATTEMPTS, Context, Mode, PROTOCOL, Task, TaskKind};
use schemars::JsonSchema;
use serde::Serialize;

use crate::out::{Exit, Failure, Out, Result};
use crate::workspace::{Workspace, shown, write};

/// A packet up to this size travels with the step and needs no reading of files.
const INLINE: usize = 7_000;
const MAX_ANSWER: u64 = 1 << 20;

/// One step, as `next --json` prints it.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Envelope {
    pub protocol: u32,
    pub engine: &'static str,
    /// Revision of the state that this step belongs to.
    pub rev: u64,
    /// `think`, `ask`, `approve`, `run`, `wait`, `blocked` or `done`.
    pub step: &'static str,
    /// The person must answer before anything else happens.
    pub needs_person: bool,
    pub message: String,
    /// Stable name of the reason, for `wait` and `blocked`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task: Option<TaskInfo>,
    /// Command to run, for `run` and `wait`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub argv: Option<Vec<String>>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct TaskInfo {
    pub id: String,
    pub kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    pub attempt: u8,
    pub attempts: u8,
    /// Folder of the task: a reviewer needs nothing else.
    pub folder: String,
    /// Files to read, in this order.
    pub files: Vec<String>,
    /// The same files in one text, when they are short.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub packet: Option<String>,
    /// Where the answer goes.
    pub answer: String,
    /// JSON schema of the answer.
    pub schema: String,
    pub submit: Vec<String>,
    /// Why the last answer was refused.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub issues: Vec<curricle_core::ledger::Issue>,
}

fn name(mode: Mode) -> &'static str {
    match mode {
        Mode::Think => "think",
        Mode::Ask => "ask",
        Mode::Approve => "approve",
    }
}

/// Work out the current step, open its task and write its packet. Calling it twice changes nothing.
pub(crate) fn current(ws: &mut Workspace) -> Result<Envelope> {
    let before = ws.career.clone();
    flow::prepare(&mut ws.career);
    let step = flow::next(&ws.career, ws.today);
    if let Step::Task(kind) = &step {
        open(ws, kind);
    } else {
        ws.career.task = None;
    }
    if ws.career != before {
        ws.save("", vec![])?;
    }
    let mut envelope = Envelope {
        protocol: PROTOCOL,
        engine: env!("CARGO_PKG_VERSION"),
        rev: ws.career.rev,
        step: "done",
        needs_person: false,
        message: String::new(),
        reason: None,
        task: None,
        argv: None,
    };
    match step {
        Step::Task(kind) => {
            let Some(task) = ws.career.task.clone() else {
                return Err(Failure::new(Exit::Internal, "internal", "no task"));
            };
            envelope.needs_person = kind.mode() != Mode::Think;
            if task.refused >= ATTEMPTS {
                envelope.step = "blocked";
                envelope.needs_person = true;
                envelope.reason = Some("attempts_exhausted");
                envelope.message = format!(
                    "The answer to {} was refused {ATTEMPTS} times. Tell the person why, and run `curricle task retry` only if they agree.",
                    task.id
                );
                envelope.argv = Some(vec!["curricle".into(), "task".into(), "retry".into()]);
            } else {
                envelope.step = name(kind.mode());
                envelope.message = match kind.mode() {
                    Mode::Think => "Do the task and submit the answer.",
                    Mode::Ask => "Ask the person, end your turn, then submit their words.",
                    Mode::Approve => "Show it to the person, end your turn, then submit their decision.",
                }
                .into();
            }
            envelope.task = Some(packet(ws, &task)?);
        }
        Step::Run { argv, why } => {
            envelope.step = "run";
            envelope.message = why;
            envelope.argv = Some(argv);
        }
        Step::Wait { reason, message, argv } => {
            envelope.step = "wait";
            envelope.needs_person = true;
            envelope.reason = Some(reason);
            envelope.message = message;
            envelope.argv = Some(argv);
        }
        Step::Done { message } => envelope.message = message,
    }
    if envelope.task.is_none() {
        ws.drop_packets(None);
    }
    Ok(envelope)
}

fn open(ws: &mut Workspace, kind: &TaskKind) {
    if ws.career.task.as_ref().is_some_and(|t| tasks::current(&ws.career, t, ws.today)) {
        return;
    }
    let input = tasks::input_hash(&ws.career, kind);
    let id = ws.career.new_id("t");
    ws.career.task =
        Some(Task { id, kind: kind.clone(), input, refused: 0, created: ws.now.clone(), issues: vec![] });
}

fn packet(ws: &Workspace, task: &Task) -> Result<TaskInfo> {
    let folder = ws.task_folder(&task.id);
    ws.drop_packets(Some(&task.id));
    let packet = tasks::packet(&ws.career, &ws.texts, &task.kind, ws.today);
    let mut files = Vec::new();
    let mut whole = String::new();
    for (name, text) in &packet.files {
        let path = folder.join(name);
        if std::fs::read(&path).ok().as_deref() != Some(text.as_bytes()) {
            write(&path, text.as_bytes())?;
        }
        if name != "schema.json" {
            files.push(shown(&path));
            let _ = write!(whole, "=== {name}\n{}\n", text.trim_end());
        }
    }
    let role = if let TaskKind::Review { role } = &task.kind { Some(role.clone()) } else { None };
    Ok(TaskInfo {
        id: task.id.clone(),
        kind: task.kind.name(),
        role,
        attempt: task.refused + 1,
        attempts: ATTEMPTS,
        folder: shown(&folder),
        files,
        // A review belongs to a reader without this conversation: printing it here would defeat it.
        packet: (whole.len() <= INLINE
            && task.kind.mode() == Mode::Think
            && !matches!(task.kind, TaskKind::Review { .. })
            || task.kind.mode() != Mode::Think && whole.len() <= 2 * INLINE)
            .then_some(whole),
        answer: shown(&folder.join("answer.json")),
        schema: shown(&folder.join("schema.json")),
        submit: vec!["curricle".into(), "submit".into(), task.id.clone()],
        issues: task.issues.clone(),
    })
}

impl Envelope {
    /// The compact form that agents read. `docs/task-protocol.md` describes it.
    pub(crate) fn text(&self) -> String {
        let mut out = format!("step: {}", self.step);
        if let Some(t) = &self.task {
            let _ = write!(
                out,
                " | {}{} | {}",
                t.kind,
                t.role.as_ref().map(|r| format!(" ({r})")).unwrap_or_default(),
                t.id
            );
            if t.attempt > 1 {
                let _ = write!(out, " | attempt {} of {}", t.attempt.min(t.attempts), t.attempts);
            }
        }
        if let Some(reason) = self.reason {
            let _ = write!(out, " | {reason}");
        }
        let _ = write!(out, "\n{}\n", self.message);
        if let Some(argv) = &self.argv {
            let _ = writeln!(out, "command: {}", argv.join(" "));
        }
        let Some(t) = self.task.as_ref().filter(|_| self.step != "blocked") else { return out };
        for i in &t.issues {
            let _ = writeln!(out, "refused: {} {}: {}", i.code, i.path, i.message);
        }
        if t.packet.is_none() {
            let _ = writeln!(out, "folder: {}", t.folder);
            for file in &t.files {
                let _ = writeln!(out, "read: {file}");
            }
        }
        let _ = writeln!(out, "answer: {}\nthen: {}", t.answer, t.submit.join(" "));
        if let Some(packet) = &t.packet {
            let _ = write!(out, "\n{packet}");
        }
        out
    }
}

/// `curricle next`.
pub(crate) fn next(mut ws: Workspace, out: Out) -> Result {
    let envelope = current(&mut ws)?;
    out.result(envelope.text(), &envelope)
}

#[derive(Serialize)]
struct Accepted {
    accepted: String,
    message: String,
    next: Envelope,
}

/// `curricle submit`.
pub(crate) fn submit(mut ws: Workspace, id: &str, file: Option<&Path>, out: Out) -> Result {
    let Some(task) = ws.career.task.clone().filter(|t| t.id == id) else {
        return Err(Failure::new(
            Exit::Stale,
            "stale_task",
            format!("{id} is not the open task: run `curricle next`"),
        ));
    };
    if task.refused >= ATTEMPTS {
        return Err(Failure::new(
            Exit::Person,
            "attempts_exhausted",
            "the person decides whether to try again: `curricle task retry`",
        ));
    }
    let path = file.map_or_else(|| ws.task_folder(id).join("answer.json"), Path::to_path_buf);
    let json = answer(&path)?;
    match hand_in(&mut ws, &json, Channel::Relayed) {
        Ok(message) => {
            let next = current(&mut ws)?;
            let text = format!("accepted {id}: {message}\n\n{}", next.text());
            out.result(text, &Accepted { accepted: id.into(), message, next })
        }
        Err(f) => Err(f),
    }
}

/// Give an answer to the open task and store the outcome, also when it is refused.
pub(crate) fn hand_in(ws: &mut Workspace, json: &str, channel: Channel) -> Result<String> {
    let cx = Context { now: ws.now.clone(), today: ws.today, channel };
    match tasks::submit(&mut ws.career, &mut ws.texts, json, &cx) {
        Ok(message) => {
            ws.save("", vec![])?;
            ws.drop_packets(None);
            Ok(message)
        }
        Err(issues) => {
            let first = issues.first().map(|i| i.code.clone()).unwrap_or_default();
            let (exit, code) = match first.as_str() {
                "stale_task" | "duplicate_submit" => (Exit::Stale, first.as_str()),
                "approve_in_terminal" => (Exit::Person, "approve_in_terminal"),
                _ => (Exit::Refused, "answer_refused"),
            };
            if exit == Exit::Refused {
                ws.save("", vec![])?;
            }
            let left = ws.career.task.as_ref().map_or(0, |t| ATTEMPTS.saturating_sub(t.refused));
            let message = match exit {
                Exit::Refused => format!(
                    "nothing was stored. Correct the answer file and submit it again ({left} attempts left)"
                ),
                _ => issues.first().map(|i| i.message.clone()).unwrap_or_default(),
            };
            Err(Failure::issues(exit, code, message, issues.into_iter().take(20).collect()))
        }
    }
}

/// Read an answer. Windows tools like to add a byte order mark, or to write UTF-16.
fn answer(path: &Path) -> Result<String> {
    let refuse = |message: String| Failure::new(Exit::Refused, "answer_unreadable", message);
    let size = std::fs::metadata(path).map_err(|e| refuse(format!("{}: {e}", path.display())))?.len();
    if size > MAX_ANSWER {
        return Err(refuse("the answer is larger than 1 MB".into()));
    }
    let bytes = std::fs::read(path)?;
    if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
        return Err(refuse("the file is UTF-16: write it again as UTF-8".into()));
    }
    let text = String::from_utf8(bytes)
        .map_err(|_| refuse("the file is not UTF-8: write it again as UTF-8".into()))?;
    if text.contains('\u{FFFD}') {
        return Err(refuse(
            "the file contains U+FFFD: some characters were lost while writing it. Write it again as UTF-8"
                .into(),
        ));
    }
    Ok(text.strip_prefix('\u{FEFF}').unwrap_or(&text).to_string())
}

/// `curricle task retry`.
pub(crate) fn retry(mut ws: Workspace, out: Out) -> Result {
    if let Some(task) = &mut ws.career.task {
        task.refused = 0;
        task.issues.clear();
    }
    ws.save("retry", vec![])?;
    next(ws, out)
}

/// Something that the person asked for out of turn.
#[derive(Debug, Clone)]
pub(crate) enum Wish {
    Extract(String),
    Discover,
    Interview,
    Voice,
    Analyze,
    Match,
    Compose { variant: Option<String>, again: bool },
    Refine(Option<String>),
    Review(String),
    Layout,
}

/// Change the state so that the next step is the one that the person wants.
pub(crate) fn wish(mut ws: Workspace, wish: Wish, out: Out) -> Result {
    let what = apply_wish(&mut ws, wish)?;
    ws.save(what, vec![])?;
    next(ws, out)
}

fn apply_wish(ws: &mut Workspace, wish: Wish) -> Result<&'static str> {
    let refuse = |code: &str, message: &str| Failure::new(Exit::Refused, code, message);
    let no_job = || refuse("no_application", "there is no application yet: `curricle job add`");
    let no_draft = || refuse("no_draft", "there is no resume yet: `curricle next`");
    let request = |ws: &mut Workspace, kind: TaskKind| {
        if !ws.career.requests.contains(&kind) {
            ws.career.requests.push(kind);
        }
    };
    let has_draft = ws.career.application().and_then(flow::current_draft).is_some();
    Ok(match wish {
        Wish::Extract(id) => {
            let source = ws
                .career
                .sources
                .iter_mut()
                .find(|s| s.id == id && s.kind != curricle_core::model::SourceKind::Voice);
            source.ok_or_else(|| refuse("unknown_source", "there is no such source"))?.extracted = false;
            "extract"
        }
        Wish::Discover => {
            if ws.career.usable_facts().next().is_none() {
                return Err(refuse("no_knowledge", "import and confirm something first: `curricle next`"));
            }
            request(ws, TaskKind::Discover);
            "discover"
        }
        Wish::Interview => {
            let app = ws
                .career
                .application_mut()
                .filter(|a| a.profile.is_some() || a.post.is_none())
                .ok_or_else(no_job)?;
            app.interview_closed = false;
            request(ws, TaskKind::PlanInterview);
            "interview"
        }
        Wish::Voice => {
            ws.career.voice.mode = VoiceMode::Undecided;
            ws.career.voice.guide = None;
            ws.career.voice.notes.clear();
            ws.career.voice.decision = Decision::default();
            ws.career.questions.retain(|q| !matches!(q.effect, Effect::VoiceMode | Effect::VoiceAnswer));
            "voice"
        }
        Wish::Analyze => {
            ws.career.application_mut().filter(|a| a.post.is_some()).ok_or_else(no_job)?.profile = None;
            "analyze"
        }
        Wish::Match => {
            ws.career.application_mut().filter(|a| a.profile.is_some()).ok_or_else(no_job)?.mapping = None;
            "match"
        }
        Wish::Compose { variant, again } => {
            if let Some(v) = &variant
                && !tasks::VARIANTS.iter().any(|(name, _)| name == v)
            {
                let names: Vec<_> = tasks::VARIANTS.iter().map(|(n, _)| *n).collect();
                return Err(refuse("unknown_variant", &format!("the versions are {}", names.join(", "))));
            }
            let app = ws.career.application_mut().ok_or_else(no_job)?;
            app.variant = variant.or(app.variant.take());
            if again && has_draft {
                request(ws, TaskKind::Compose);
            }
            "compose"
        }
        Wish::Refine(note) => {
            if !has_draft {
                return Err(no_draft());
            }
            match note {
                Some(note) => {
                    let app = ws.career.application_mut().ok_or_else(no_job)?;
                    let id = flow::current_draft(app).map(|d| d.id.clone());
                    if let Some(d) = app.drafts.iter_mut().find(|d| Some(&d.id) == id.as_ref()) {
                        d.notes.push(note);
                    }
                }
                None => request(ws, TaskKind::Revise),
            }
            "refine"
        }
        Wish::Review(role) => {
            if !flow::ROLES.contains(&role.as_str()) {
                return Err(refuse("unknown_role", &format!("the roles are {}", flow::ROLES.join(", "))));
            }
            if !has_draft {
                return Err(no_draft());
            }
            request(ws, TaskKind::Review { role });
            "critique"
        }
        Wish::Layout => {
            ws.career.application_mut().ok_or_else(no_job)?.layout_decision = Decision::default();
            "layout"
        }
    })
}
