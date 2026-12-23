//! `next` and `submit`: the loop between the engine and the agent.

use std::fmt::Write as _;
use std::io::Read as _;
use std::path::Path;

use curricle_core::flow::{self, Step};
use curricle_core::ledger::Issue;
use curricle_core::model::{Career, Channel, Decision, Effect, Question, VoiceMode};
use curricle_core::tasks::{self, ATTEMPTS, Context, Mode, PROTOCOL, Task, TaskKind};
use schemars::JsonSchema;
use serde::Serialize;

use crate::out::{Exit, Failure, Out, Result};
use crate::workspace::{Workspace, shown, write};

/// Reasons listed for one refused answer: enough to see what is wrong, few enough to be read.
const SHOWN: usize = 20;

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
    pub issues: Vec<Issue>,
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
    ws.career.task = Some(Task {
        id,
        kind: kind.clone(),
        input,
        refused: 0,
        malformed: 0,
        created: ws.now.clone(),
        issues: vec![],
    });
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
        let Some(t) = &self.task else { return out };
        for i in &t.issues {
            let _ = writeln!(out, "refused: {} {}: {}", i.code, i.path, i.message);
        }
        if self.step == "blocked" {
            return out;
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
        // The history names the task of every accepted answer, and nothing else starts with `t`.
        let answered = id.starts_with('t') && ws.career.events.iter().any(|e| e.items == [id]);
        if answered {
            return Err(Failure::new(
                Exit::Stale,
                "duplicate_submit",
                format!("{id} was already answered: run `curricle next`"),
            ));
        }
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
    let folder = ws.task_folder(id);
    let path = file.map_or_else(|| folder.join("answer.json"), Path::to_path_buf);
    let json = answer(&path)?;
    // `--file` can name any file of the computer: its content must not come back in the error.
    let quoting = if file.is_none_or(|f| inside(f, &folder)) { Quoting::Allowed } else { Quoting::Withheld };
    match hand_in(&mut ws, &json, Channel::Relayed, quoting) {
        Ok(message) => {
            let next = current(&mut ws)?;
            let text = format!("accepted {id}: {message}\n\n{}", next.text());
            out.result(text, &Accepted { accepted: id.into(), message, next })
        }
        Err(f) => Err(f),
    }
}

/// Whether the file, with every link on the way resolved, is in the folder.
fn inside(file: &Path, folder: &Path) -> bool {
    let real = |p: &Path| std::fs::canonicalize(p).ok();
    matches!((real(file), real(folder)), (Some(file), Some(folder)) if file.starts_with(&folder))
}

/// Whether the reasons of a refusal may repeat words of the answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Quoting {
    Allowed,
    Withheld,
}

/// A refusal without anything that was read: the code, the place, and the type that was expected.
fn withheld(issue: Issue) -> Issue {
    let text = issue.message.as_str();
    let (path, message) = if issue.code != "schema_invalid" {
        (issue.path, "this value is not accepted".to_string())
    } else if text.starts_with("missing field ") {
        (issue.path, text.to_string())
    } else {
        // The path of an unknown field ends with its name, which is a word of the file.
        let path = if text.starts_with("unknown field ") { String::new() } else { issue.path };
        let expected = text.rfind(", expected ").map(|at| text[at + 2..].to_string());
        (path, expected.unwrap_or_else(|| "this does not match the schema".into()))
    };
    let message = format!("{message} (the file is outside the folder of the task, so it is not quoted)");
    Issue { path, message, ..issue }
}

/// Give an answer to the open task and store the outcome, also when it is refused.
pub(crate) fn hand_in(ws: &mut Workspace, json: &str, channel: Channel, quoting: Quoting) -> Result<String> {
    let cx = Context { now: ws.now.clone(), today: ws.today, channel };
    match tasks::submit(&mut ws.career, &mut ws.texts, json, &cx) {
        Ok(message) => {
            ws.save("", vec![])?;
            ws.drop_packets(None);
            Ok(message)
        }
        Err(mut issues) => {
            let first = issues.first().map(|i| i.code.clone()).unwrap_or_default();
            let (exit, code) = match first.as_str() {
                "stale_task" | "duplicate_submit" => (Exit::Stale, first.as_str()),
                "approve_in_terminal" => (Exit::Person, "approve_in_terminal"),
                _ => (Exit::Refused, "answer_refused"),
            };
            if exit == Exit::Refused {
                if quoting == Quoting::Withheld {
                    // The open task keeps the reasons and `next` prints them again.
                    issues = issues.into_iter().map(withheld).collect();
                    if let Some(task) = &mut ws.career.task {
                        task.issues = std::mem::take(&mut task.issues).into_iter().map(withheld).collect();
                    }
                }
                ws.save("", vec![])?;
            }
            let left = ws.career.task.as_ref().map_or(0, |t| ATTEMPTS.saturating_sub(t.refused));
            let message = match exit {
                Exit::Refused => format!(
                    "nothing was stored. Correct the answer file and submit it again ({left} attempts left)"
                ),
                _ => issues.first().map(|i| i.message.clone()).unwrap_or_default(),
            };
            let hidden = issues.len().saturating_sub(SHOWN);
            let message = if hidden > 0 {
                format!("{message}. The first {SHOWN} places are listed, {hidden} more are not")
            } else {
                message
            };
            Err(Failure::issues(exit, code, message, issues.into_iter().take(SHOWN).collect()))
        }
    }
}

/// Read an answer. Windows tools like to add a byte order mark, or to write UTF-16.
fn answer(path: &Path) -> Result<String> {
    let refuse = |message: String| Failure::new(Exit::Refused, "answer_unreadable", message);
    let unreadable = |e: std::io::Error| refuse(format!("{}: {e}", path.display()));
    // A device or a pipe reports no size and never ends.
    if !std::fs::metadata(path).map_err(unreadable)?.is_file() {
        return Err(refuse(format!("{} is not a file", path.display())));
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(unreadable)?
        .take(MAX_ANSWER + 1)
        .read_to_end(&mut bytes)
        .map_err(unreadable)?;
    if bytes.len() as u64 > MAX_ANSWER {
        return Err(refuse("the answer is larger than 1 MB".into()));
    }
    // JSON holds no zero byte: UTF-16 without a mark is full of them.
    if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) || bytes.contains(&0) {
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
        task.malformed = 0;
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
    let before = ws.career.clone();
    let redone = redone(&before, &wish);
    let what = apply_wish(&mut ws, wish)?;
    // What was approved is not thrown away for a step that has to wait behind another one.
    if let Some(kind) = redone {
        let mut after = ws.career.clone();
        flow::prepare(&mut after);
        // Also the steps that only the person can answer, which `flow::next` hides in strict mode.
        let first = match flow::pending(&after, ws.today) {
            Step::Wait { message, .. } => {
                let message = format!("nothing was changed, because something is missing first. {message}");
                return Err(Failure::new(Exit::Refused, "step_first", message));
            }
            Step::Task(TaskKind::Ask { question }) if kind == "voice" => {
                let about_voice = |q: &&Question| q.id == question && q.effect == Effect::VoiceMode;
                after.questions.iter().find(about_voice).is_none().then_some("ask")
            }
            Step::Task(first) => (first.name() != kind).then(|| first.name()),
            Step::Run { .. } | Step::Done { .. } => Some("render"),
        };
        if let Some(first) = first {
            return Err(Failure::new(
                Exit::Refused,
                "step_first",
                format!(
                    "`{first}` comes first, so nothing was changed: finish it with `curricle next`, then ask again"
                ),
            ));
        }
    }
    ws.save(what, vec![])?;
    next(ws, out)
}

/// The task that does again what is already there, when the wish starts by dropping it.
fn redone(career: &Career, wish: &Wish) -> Option<&'static str> {
    let app = career.application();
    match wish {
        Wish::Analyze => app?.profile.is_some().then_some("analyze-job"),
        Wish::Match => app?.mapping.is_some().then_some("match"),
        Wish::Layout => app?.layout_decision.approval.is_some().then_some("choose-layout"),
        Wish::Voice => career.voice.decision.approval.is_some().then_some("voice"),
        _ => None,
    }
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
