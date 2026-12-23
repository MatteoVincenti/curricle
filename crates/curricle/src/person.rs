//! What only the person does, in a terminal: approvals in strict mode, private contacts, settings.

use std::io::IsTerminal as _;

use curricle_core::contacts;
use curricle_core::flow::{self, Step};
use curricle_core::model::{Channel, ContactField, Found, ReviewDepth};
use curricle_core::tasks::{self, Mode, Task, TaskKind};
use curricle_text::Lang;
use serde_json::{Value, json};

use crate::out::{Exit, Failure, Out, Result, prompt};
use crate::steps::{self, Quoting};
use crate::workspace::Workspace;

fn terminal() -> Result {
    if std::io::stdin().is_terminal() && std::io::stderr().is_terminal() {
        Ok(())
    } else {
        Err(Failure::new(
            Exit::Person,
            "terminal_needed",
            "the person runs this command, in their own terminal",
        ))
    }
}

/// `curricle approve`: answer the open question or decide, without an agent in between.
pub(crate) fn approve(mut ws: Workspace, out: Out) -> Result {
    terminal()?;
    flow::prepare(&mut ws.career);
    let Step::Task(kind) = flow::pending(&ws.career, ws.today) else {
        return out.result("Nothing waits for you.", &json!({ "waiting": false }));
    };
    if kind.mode() == Mode::Think || kind == TaskKind::ChooseLayout {
        return out.result("The next step belongs to your AI agent.", &json!({ "waiting": false }));
    }
    let packet = tasks::packet(&ws.career, &ws.texts, &kind, ws.today);
    for (_, text) in packet.files.iter().filter(|(name, _)| name.starts_with("SHOW")) {
        out.show(text);
    }
    let answer = match &kind {
        TaskKind::Ask { question } => ask(&ws, question)?,
        TaskKind::ConfirmIdentity => identity(&ws)?,
        _ => decide(&tasks::items(&ws.career, &kind))?,
    };
    let id = ws.career.new_id("t");
    let input = tasks::input_hash(&ws.career, &kind);
    ws.career.task =
        Some(Task { id, kind, input, refused: 0, malformed: 0, created: ws.now.clone(), issues: vec![] });
    let message = steps::hand_in(&mut ws, &answer.to_string(), Channel::Terminal, Quoting::Allowed)?;
    out.result(&message, &json!({ "message": message }))
}

fn ask(ws: &Workspace, question: &str) -> Result<Value> {
    let choices =
        ws.career.questions.iter().find(|q| q.id == question).map(|q| q.choices.len()).unwrap_or_default();
    let reply = prompt("Your answer (empty to skip): ")?;
    if reply.is_empty() {
        return Ok(json!({ "status": "skipped" }));
    }
    let choice = (choices > 0).then(|| reply.trim_matches(['[', ']']).to_string());
    Ok(json!({ "status": "answered", "reply": reply, "choice": choice }))
}

fn decide(items: &[(String, bool)]) -> Result<Value> {
    let mut decisions = Vec::new();
    let mut words = Vec::new();
    let together: Vec<&str> = items.iter().filter(|(_, alone)| !alone).map(|(id, _)| id.as_str()).collect();
    for (id, _) in items.iter().filter(|(_, alone)| *alone) {
        decisions.push(one(id, &mut words)?);
    }
    let mut rest = false;
    if !together.is_empty() {
        let reply = prompt(&format!("Approve {}? [y]es, or write the ones to change: ", together.join(" ")))?;
        words.push(reply.clone());
        let named: Vec<&str> =
            together.iter().copied().filter(|id| reply.split([' ', ',']).any(|w| w == *id)).collect();
        rest = !named.is_empty() || matches!(reply.to_lowercase().as_str(), "y" | "yes" | "s" | "si" | "sì");
        if !rest {
            return Err(Failure::new(Exit::Person, "cancelled", "nothing was decided"));
        }
        for id in named {
            decisions.push(one(id, &mut words)?);
        }
    }
    Ok(json!({ "reply": words.join("; "), "approve_rest": rest, "decisions": decisions }))
}

fn one(id: &str, words: &mut Vec<String>) -> Result<Value> {
    let reply = prompt(&format!("{id}: [y]es, [n]o, or write the correction: "))?;
    words.push(format!("{id}: {reply}"));
    let verdict = match reply.to_lowercase().as_str() {
        "" => return Err(Failure::new(Exit::Person, "cancelled", "nothing was decided")),
        "y" | "yes" | "s" | "si" | "sì" => "approve",
        "n" | "no" => "reject",
        _ => "edit",
    };
    Ok(json!({ "id": id, "verdict": verdict, "note": reply }))
}

fn identity(ws: &Workspace) -> Result<Value> {
    let known = &ws.career.identity;
    let or = |typed: String, known: &Option<String>| {
        if typed.is_empty() { known.clone().unwrap_or_default() } else { typed }
    };
    let name = or(prompt(&format!("Name [{}]: ", known.name.as_deref().unwrap_or("")))?, &known.name);
    let place = or(
        prompt(&format!("Place [{}] (- for none): ", known.location.as_deref().unwrap_or("")))?,
        &known.location,
    );
    let mut chosen = Vec::new();
    for (i, f) in known.found.iter().enumerate() {
        if matches!(
            prompt(&format!("Print {}? [y/n]: ", f.value))?.to_lowercase().as_str(),
            "y" | "yes" | "s" | "si" | "sì"
        ) {
            chosen.push(format!("c{}", i + 1));
        }
    }
    Ok(
        json!({ "reply": format!("typed in the terminal: {name}, {place}"), "name": name, "location": (place != "-").then_some(place), "use": chosen }),
    )
}

/// `curricle identity add`: a contact that never passes through the agent.
pub(crate) fn add_contact(mut ws: Workspace, field: ContactField, value: Option<String>, out: Out) -> Result {
    let value = match value {
        Some(value) => value,
        None => {
            terminal()?;
            prompt("Value: ")?
        }
    };
    let value = if field == ContactField::Link {
        contacts::link(&value)
    } else {
        contacts::find(&value).into_iter().find(|h| h.field == field).map(|h| h.value)
    };
    let value = value.ok_or_else(|| {
        Failure::new(Exit::Refused, "contact_invalid", "this does not look like a complete contact")
    })?;
    let hint = contacts::hint(field, &value);
    if !ws.career.identity.found.iter().any(|f| f.value == value) {
        ws.career.identity.found.push(Found { field, value, source: "terminal".into() });
        // The person chooses again which contacts to print.
        ws.career.identity.decision = curricle_core::model::Decision::default();
        ws.save("identity", vec![])?;
    }
    out.result(
        format!("Kept {hint}. `curricle next` asks which contacts to print."),
        &json!({ "contact": hint }),
    )
}

/// Changes to the settings; `None` leaves a setting as it is.
#[derive(Debug, Default)]
pub(crate) struct Changes {
    pub language: Option<Lang>,
    pub reviews: Option<ReviewDepth>,
    pub strict: Option<bool>,
    pub forbid: Vec<String>,
    pub allow: Vec<String>,
    pub disable: Vec<String>,
    pub enable: Vec<String>,
}

/// `curricle config`.
pub(crate) fn config(mut ws: Workspace, c: Changes, out: Out) -> Result {
    if c.strict == Some(false) && ws.career.settings.strict {
        // An agent must not lift the limit that the person put on it.
        terminal()?;
    }
    if let Some(unknown) =
        c.disable.iter().find(|r| !curricle_text::lint::rules().iter().any(|k| k.id == **r))
    {
        return Err(Failure::new(
            Exit::Refused,
            "unknown_rule",
            format!("there is no rule {unknown}: `curricle capabilities` lists them"),
        ));
    }
    let before = ws.career.clone();
    let settings = &mut ws.career.settings;
    settings.language = c.language.unwrap_or(settings.language);
    settings.reviews = c.reviews.unwrap_or(settings.reviews);
    settings.strict = c.strict.unwrap_or(settings.strict);
    let rules = &mut ws.career.voice.rules;
    for word in c.forbid {
        if !rules.forbidden.contains(&word) {
            rules.forbidden.push(word);
        }
    }
    for word in c.allow {
        rules.forbidden.retain(|w| *w != word);
        if !rules.allowed.contains(&word) {
            rules.allowed.push(word);
        }
    }
    rules.disabled.extend(c.disable);
    rules.disabled.retain(|r| !c.enable.contains(r));
    if ws.career != before {
        ws.save("config", vec![])?;
    }
    let s = &ws.career.settings;
    let r = &ws.career.voice.rules;
    let text = format!(
        "language: {}\nreviews: {:?}\nstrict: {}\nforbidden words: {}\nallowed phrases: {}\nrules switched off: {}",
        s.language.code(),
        s.reviews,
        s.strict,
        r.forbidden.join(", "),
        r.allowed.join(", "),
        r.disabled.iter().cloned().collect::<Vec<_>>().join(", ")
    );
    out.result(text, &json!({ "settings": s, "rules": r }))
}
