//! What happens next. A pure function of the stored state, so that a lost conversation loses nothing.

use std::collections::BTreeSet;

use curricle_text::lint::Severity;
use serde::Serialize;

use crate::dates::YearMonth;
use crate::job::State;
use crate::model::{
    Application, Career, Effect, Question, ReviewDepth, SourceKind, Status, VoiceMode, hash_of,
};
use crate::resume::{self, Draft, Stage, Weight};
use crate::say;
use crate::tasks::{Mode, TaskKind};

/// One step for the agent.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub enum Step {
    /// A task with a packet and an answer.
    Task(TaskKind),
    /// A command that the engine carries out alone.
    Run { argv: Vec<String>, why: String },
    /// Only the person can go on. The agent stops here.
    Wait { reason: &'static str, message: String, argv: Vec<String> },
    /// Nothing left to do for this application.
    Done { message: String },
}

/// Items shown to the person at once. More than this and people approve without reading.
const BATCH: usize = 12;
/// Rewrites that rules and reviewers may ask for before the person decides.
const REVISIONS: u8 = 2;
/// Rounds of questions for one application.
const INTERVIEWS: u8 = 2;

fn argv(parts: &[&str]) -> Vec<String> {
    std::iter::once("curricle").chain(parts.iter().copied()).map(str::to_string).collect()
}

/// Add the questions that the engine asks by itself. Called before [`next`]; does nothing when none is due.
pub fn prepare(career: &mut Career) {
    let lang = career.settings.language;
    let open = |career: &Career, effect: &Effect| {
        career.questions.iter().any(|q| q.outcome.is_none() && q.effect == *effect)
    };
    let documents = documents(career);
    if documents > 0
        && career.sources.iter().all(|s| s.extracted || s.kind == SourceKind::Voice)
        && !career.settings.sources_complete
        && !open(career, &Effect::MoreSources)
        && career.settings.more_sources_after.is_none_or(|n| documents > n)
    {
        ask(career, say::more_sources(lang));
    }
    if knowledge_ready(career)
        && career.identity.approved()
        && career.settings.sources_complete
        && career.voice.mode == VoiceMode::Undecided
        && !open(career, &Effect::VoiceMode)
    {
        ask(career, say::voice_mode(lang));
    }
    if career.voice.mode == VoiceMode::Questions
        && !career.questions.iter().any(|q| q.effect == Effect::VoiceAnswer)
    {
        for question in say::voice_questions(lang) {
            ask(career, question);
        }
    }
}

fn ask(career: &mut Career, mut question: Question) {
    question.id = career.new_id("q");
    career.questions.push(question);
}

fn documents(career: &Career) -> usize {
    career.sources.iter().filter(|s| matches!(s.kind, SourceKind::Own | SourceKind::ThirdParty)).count()
}

fn knowledge_ready(career: &Career) -> bool {
    career.sources.iter().all(|s| s.extracted || s.kind == SourceKind::Voice) && proposed(career).is_empty()
}

/// Entries and facts that wait for the person, entries first.
pub(crate) fn proposed(career: &Career) -> Vec<String> {
    let entries =
        career.entries.iter().filter(|e| e.decision.status == Status::Proposed).map(|e| e.id.clone());
    let facts = career.facts.iter().filter(|f| f.decision.status == Status::Proposed);
    // Facts of one position stay together, in the order of the source.
    let mut facts: Vec<_> = facts.map(|f| (f.entry.clone(), f.id.clone())).collect();
    facts.sort_by_key(|(entry, _)| entry.as_ref().map(|e| (e.len(), e.clone())));
    entries.chain(facts.into_iter().map(|(_, id)| id)).collect()
}

/// The next step for the agent.
pub fn next(career: &Career, today: YearMonth) -> Step {
    let step = pending(career, today);
    if let Step::Task(kind) = &step
        && career.settings.strict
        && kind.mode() == Mode::Approve
    {
        return Step::Wait {
            reason: "approve_in_terminal",
            message: "This workspace accepts approvals only from the person, in a terminal.".into(),
            argv: argv(&["approve"]),
        };
    }
    step
}

/// The next step, whoever may answer it. In strict mode [`next`] hides the approvals from the agent.
pub fn pending(career: &Career, today: YearMonth) -> Step {
    // A reading or a rewriting that was asked for waits until the version that they work on is written.
    let written = career.application().is_some_and(|app| current_draft(app).is_some());
    let ready = |k: &&TaskKind| written || !matches!(k, TaskKind::Review { .. } | TaskKind::Revise);
    if let Some(kind) = career.requests.iter().find(ready) {
        return Step::Task(kind.clone());
    }
    if documents(career) == 0 {
        return Step::Wait {
            reason: "need_documents",
            message: "Ask the person for the files or public pages that describe their work: an old resume, a LinkedIn export, a personal site. Then import them.".into(),
            argv: argv(&["ingest", "<file, folder or address>"]),
        };
    }
    if let Some(step) = knowledge(career) {
        return step;
    }
    if let Some(step) = voice(career) {
        return step;
    }
    let Some(app) = career.application() else {
        return Step::Wait {
            reason: "need_job",
            message: "Ask the person for the job posting: a file, an address, or the text pasted into a file. Without a posting, `curricle job general` prepares a general resume.".into(),
            argv: argv(&["job", "add", "<file or address>"]),
        };
    };
    application(career, app, today)
}

fn knowledge(career: &Career) -> Option<Step> {
    // Documents one at a time; answers all together, when the interview pauses.
    let pending = |kind: fn(SourceKind) -> bool| {
        career.sources.iter().filter(move |s| !s.extracted && kind(s.kind)).map(|s| s.id.clone())
    };
    if let Some(id) = pending(|k| matches!(k, SourceKind::Own | SourceKind::ThirdParty)).next() {
        return Some(Step::Task(TaskKind::Extract { sources: vec![id] }));
    }
    if let Some(question) = career.questions.iter().find(|q| q.outcome.is_none()) {
        return Some(Step::Task(TaskKind::Ask { question: question.id.clone() }));
    }
    let answers: Vec<_> = pending(|k| k == SourceKind::Answer).collect();
    if !answers.is_empty() {
        return Some(Step::Task(TaskKind::Extract { sources: answers }));
    }
    let waiting = proposed(career);
    if !waiting.is_empty() {
        return Some(Step::Task(TaskKind::ConfirmFacts { items: waiting.into_iter().take(BATCH).collect() }));
    }
    if !career.identity.approved() {
        return Some(Step::Task(TaskKind::ConfirmIdentity));
    }
    if !career.settings.sources_complete {
        return Some(Step::Wait {
            reason: "need_documents",
            message: "The person said that there are more documents. Ask for them and import them; if there are none left, run `curricle ingest --done`.".into(),
            argv: argv(&["ingest", "<file, folder or address>"]),
        });
    }
    None
}

fn voice(career: &Career) -> Option<Step> {
    let voice = &career.voice;
    if voice.mode == VoiceMode::Plain {
        return None;
    }
    if voice.mode == VoiceMode::Samples && !career.sources.iter().any(|s| s.kind == SourceKind::Voice) {
        return Some(Step::Wait {
            reason: "need_samples",
            message: "Ask the person for one or more texts that they wrote themselves: posts, long emails, a cover letter. Then import them as samples.".into(),
            argv: argv(&["ingest", "--voice", "<file>"]),
        });
    }
    match &voice.guide {
        None => Some(Step::Task(TaskKind::VoiceGuide)),
        Some(guide) if !voice.decision.approved(&hash_of(guide)) => Some(Step::Task(TaskKind::ConfirmVoice)),
        Some(_) => None,
    }
}

fn application(career: &Career, app: &Application, today: YearMonth) -> Step {
    if app.post.is_some() {
        let Some(profile) = &app.profile else { return Step::Task(TaskKind::AnalyzeJob) };
        if !app.profile_decision.approved(&hash_of(profile)) {
            return Step::Task(TaskKind::ConfirmJob);
        }
        if app.mapping.as_ref().is_none_or(|m| m.input != match_input(career, app)) {
            return Step::Task(TaskKind::Match);
        }
    }
    if wants_interview(career, app) {
        return Step::Task(TaskKind::PlanInterview);
    }
    if !app.layout_decision.approved(&hash_of(&app.layout)) {
        return Step::Task(TaskKind::ChooseLayout);
    }
    let Some(draft) = current_draft(app) else { return Step::Task(TaskKind::Compose) };
    let hash = draft.resume.hash();
    let approved = draft.decision.approved(&resume::seen_hash(career, app, &draft.resume));
    let broken = resume::assemble(career, app, draft, today, Stage::Preview).is_err();
    if broken || (!approved && draft.input != compose_input(career, app)) {
        return Step::Task(TaskKind::Compose);
    }
    if !draft.notes.is_empty() {
        return Step::Task(TaskKind::Revise);
    }
    if !approved {
        if let Some(role) = missing_review(career, draft, &hash) {
            return Step::Task(TaskKind::Review { role: role.to_string() });
        }
        if needs_revision(draft, &hash) {
            return Step::Task(TaskKind::Revise);
        }
        return Step::Task(TaskKind::ConfirmDraft);
    }
    finish(career, app, draft, today)
}

fn finish(career: &Career, app: &Application, draft: &Draft, today: YearMonth) -> Step {
    let doc = match resume::assemble(career, app, draft, today, Stage::Final) {
        Ok(doc) => doc,
        // Something under the approved text changed: the person looks at it again.
        Err(_) => return Step::Task(TaskKind::ConfirmDraft),
    };
    let input = hash_of(&doc);
    let Some(render) = draft.render.as_ref().filter(|r| r.input == input) else {
        return Step::Run {
            argv: argv(&["render"]),
            why: "Print the approved resume and read it back.".into(),
        };
    };
    if !render.report.passed() {
        let failures: Vec<_> = render.report.failures().map(|c| format!("{}: {}", c.id, c.detail)).collect();
        return Step::Wait {
            reason: "file_check_failed",
            message: format!("The printed file did not pass its checks. {}", failures.join(" | ")),
            argv: argv(&["ats"]),
        };
    }
    if !draft.final_decision.approved(&input) {
        return Step::Task(TaskKind::ConfirmFinal);
    }
    match &draft.exported {
        Some(folder) => Step::Done {
            message: format!(
                "The application package is in {folder}. For a change, of the text or of a fact: `curricle refine \"<their words>\"`."
            ),
        },
        None => Step::Run { argv: argv(&["export"]), why: "Write the application package.".into() },
    }
}

/// The version that the person is working on.
pub fn current_draft(app: &Application) -> Option<&Draft> {
    let variant = app.variant.as_deref().unwrap_or(DEFAULT_VARIANT);
    app.drafts.iter().rev().find(|d| d.variant == variant)
}

pub const DEFAULT_VARIANT: &str = "balanced";

/// Hash of what a mapping depends on.
pub fn match_input(career: &Career, app: &Application) -> String {
    let answers: Vec<_> = career
        .questions
        .iter()
        .filter(|q| q.application.as_deref() == Some(&app.id))
        .map(|q| (&q.requirement, &q.outcome))
        .collect();
    hash_of(&(career.knowledge_hash(), &app.profile, answers))
}

/// Hash of what a draft depends on.
pub fn compose_input(career: &Career, app: &Application) -> String {
    let matches = app.mapping.as_ref().map(|m| &m.matches);
    hash_of(&(career.knowledge_hash(), &app.profile, matches, &career.voice.guide, app.lang))
}

fn wants_interview(career: &Career, app: &Application) -> bool {
    if app.interview_closed || app.interviews >= INTERVIEWS {
        return false;
    }
    if app.interviews == 0 {
        return true;
    }
    // A second round only for mandatory requirements that nobody has asked about.
    let Some((profile, mapping)) = app.profile.as_ref().zip(app.mapping.as_ref()) else { return false };
    let asked: BTreeSet<&str> = career
        .questions
        .iter()
        .filter(|q| q.application.as_deref() == Some(&app.id))
        .filter_map(|q| q.requirement.as_deref())
        .collect();
    profile.requirements.iter().any(|r| {
        r.necessity == crate::job::Necessity::Must
            && r.counts()
            && r.waived.is_none()
            && !asked.contains(r.id.as_str())
            && mapping
                .matches
                .iter()
                .any(|m| m.requirement == r.id && matches!(m.state, State::Unknown | State::Clarify))
    })
}

/// Every reviewer, in the order of work. `docs/architecture.md` explains the three depths.
pub const ROLES: [&str; 14] = [
    "evidence",
    "recruiter",
    "hiring-manager",
    "editor",
    "critic",
    "career-analyst",
    "job-analyst",
    "interviewer",
    "strategist",
    "voice",
    "ats",
    "localization",
    "writer",
    "quality",
];

fn missing_review(career: &Career, draft: &Draft, hash: &str) -> Option<&'static str> {
    let count = match (draft.revisions, career.settings.reviews) {
        // After a rewrite only the evidence is read again: the other opinions concern the same text.
        (1.., _) => 1,
        (0, ReviewDepth::Quick) => 1,
        (0, ReviewDepth::Standard) => 4,
        (0, ReviewDepth::Full) => ROLES.len(),
    };
    ROLES
        .iter()
        .take(count)
        .find(|role| !draft.reviews.iter().any(|r| r.role == **role && r.resume == hash))
        .copied()
}

fn needs_revision(draft: &Draft, hash: &str) -> bool {
    if draft.revisions >= REVISIONS {
        return false;
    }
    let from = if draft.revisions == 0 { Weight::Should } else { Weight::Must };
    let reviewed =
        draft.reviews.iter().filter(|r| r.resume == hash).flat_map(|r| &r.findings).any(|f| f.weight >= from);
    let ruled = draft.revisions == 0 && draft.findings.iter().any(|f| f.severity >= Severity::Warning);
    reviewed || ruled
}
