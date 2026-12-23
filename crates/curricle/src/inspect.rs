//! Commands that only read: where the work stands, what is known, what the engine can do.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use curricle_core::flow::{self, Step};
use curricle_core::model::{Application, Career, SCHEMA, SourceKind, Status};
use curricle_core::print::Template;
use curricle_core::resume::Stage;
use curricle_core::tasks::{PROTOCOL, TaskKind, VARIANTS};
use curricle_core::{contacts, report, resume, view};
use curricle_text::{Lang, lint};
use serde::Serialize;
use serde_json::{Value, json};

use crate::out::{Exit, Failure, Out, Result};
use crate::workspace::{Workspace, shown};
use crate::{files, import, install, markdown, steps};

/// `curricle status`.
pub(crate) fn status(ws: &Workspace, out: Out) -> Result {
    let c = &ws.career;
    let stages = stages(ws);
    let next = match flow::next(c, ws.today) {
        Step::Task(kind) => format!("{:?}: {}", kind.mode(), kind.name()).to_lowercase(),
        Step::Run { argv, .. } => argv.join(" "),
        Step::Wait { reason, .. } => format!("waits for the person: {reason}"),
        Step::Done { message } => message,
    };
    let mut text = String::new();
    for (name, done, detail) in &stages {
        text += &format!("[{}] {name}: {detail}\n", if *done { 'x' } else { ' ' });
    }
    text += &format!("next: {next}\n");
    if ws.profile_edited() {
        text += "PROFILE.md was edited by hand. Its changes are not read: tell them to the agent as corrections.\n";
    }
    let list: Vec<_> = stages.iter().map(|(n, d, t)| json!({ "stage": n, "done": d, "detail": t })).collect();
    out.result(text, &json!({ "rev": c.rev, "application": c.active, "stages": list, "next": next }))
}

fn stages(ws: &Workspace) -> Vec<(&'static str, bool, String)> {
    let c = &ws.career;
    let documents =
        c.sources.iter().filter(|s| matches!(s.kind, SourceKind::Own | SourceKind::ThirdParty)).count();
    let waiting = c.facts.iter().filter(|f| f.decision.status == Status::Proposed).count()
        + c.entries.iter().filter(|e| e.decision.status == Status::Proposed).count();
    let usable = c.usable_facts().count();
    let voice =
        c.voice.guide.as_ref().is_some_and(|g| c.voice.decision.approved(&curricle_core::model::hash_of(g)));
    let mut out = vec![
        ("documents", documents > 0 && c.settings.sources_complete, format!("{documents} imported")),
        (
            "knowledge",
            usable > 0 && waiting == 0,
            format!("{usable} facts approved, {waiting} items wait for the person"),
        ),
        (
            "contacts",
            c.identity.approved(),
            if c.identity.approved() { "confirmed" } else { "to confirm" }.into(),
        ),
        (
            "voice",
            voice || c.voice.mode == curricle_core::model::VoiceMode::Plain,
            format!("{:?}", c.voice.mode).to_lowercase(),
        ),
    ];
    let Some(app) = c.application() else {
        out.push(("posting", false, "none yet".into()));
        return out;
    };
    let confirmed = app
        .profile
        .as_ref()
        .is_some_and(|p| app.profile_decision.approved(&curricle_core::model::hash_of(p)));
    out.push((
        "posting",
        app.post.is_none() || confirmed,
        app.profile.as_ref().map_or_else(
            || "general resume or not read yet".into(),
            |p| format!("{}, {} requirements", p.title, p.requirements.len()),
        ),
    ));
    let fresh = app.mapping.as_ref().is_some_and(|m| m.input == flow::match_input(c, app));
    let alignment =
        report::measures(c, app, None, c.settings.language).into_iter().next().and_then(|m| m.value);
    let alignment = report::show_range(alignment);
    out.push(("match", app.post.is_none() || fresh, format!("alignment {alignment}")));
    out.push(("interview", app.interviews > 0 || app.interview_closed, format!("{} rounds", app.interviews)));
    out.push((
        "layout",
        app.layout_decision.approved(&curricle_core::model::hash_of(&app.layout)),
        app.layout.template.name().into(),
    ));
    let Some(draft) = flow::current_draft(app) else {
        out.push(("text", false, "not written yet".into()));
        return out;
    };
    let approved = draft.decision.approved(&curricle_core::resume::seen_hash(c, app, &draft.resume));
    out.push((
        "text",
        approved,
        format!(
            "version {}, {} lines, {} readings",
            draft.variant,
            draft.resume.lines().count(),
            draft.reviews.len()
        ),
    ));
    out.push((
        "files",
        draft.render.as_ref().is_some_and(|r| r.report.passed()),
        draft.render.as_ref().map_or_else(|| "not printed".into(), |r| format!("pages: {}", r.pages)),
    ));
    out.push((
        "package",
        draft.exported.is_some(),
        draft.exported.clone().unwrap_or_else(|| "not exported".into()),
    ));
    out
}

/// `curricle history`.
pub(crate) fn history(ws: &Workspace, out: Out) -> Result {
    if out.json {
        // One event per line, so that long histories can be read as a stream.
        for e in &ws.career.events {
            out.result("", e)?;
        }
        return Ok(());
    }
    let lines: Vec<_> =
        ws.career.events.iter().map(|e| format!("{} {} {}", e.at, e.what, e.items.join(" "))).collect();
    out.result(lines.join("\n"), &())
}

/// The same value with the contacts hidden in every text: an agent reads the output of these commands.
fn masked(value: &impl Serialize) -> Result<Value> {
    fn hide(value: &mut Value) {
        match value {
            Value::String(text) => *text = contacts::mask(text),
            Value::Array(items) => items.iter_mut().for_each(hide),
            Value::Object(fields) => fields.values_mut().for_each(hide),
            _ => {}
        }
    }
    let mut value = serde_json::to_value(value)?;
    hide(&mut value);
    Ok(value)
}

/// `curricle profile`.
pub(crate) fn profile(ws: &Workspace, out: Out) -> Result {
    let c = &ws.career;
    out.result(view::knowledge(c, false), &masked(&json!({ "entries": c.entries, "facts": c.facts }))?)
}

/// `curricle evidence`: from a fact, an entry or a line back to the words of a source.
pub(crate) fn evidence(ws: &Workspace, id: Option<&str>, out: Out) -> Result {
    let c = &ws.career;
    let origin = |e: &curricle_core::model::Evidence| {
        let source = c
            .source(&e.source)
            .map(|s| format!("{} ({:?})", contacts::mask(&s.name), s.channel).to_lowercase())
            .unwrap_or_default();
        format!("  «{}»\n  {} {source}, characters {}–{}", contacts::mask(&e.quote), e.source, e.start, e.end)
    };
    let Some(id) = id else {
        let (app, draft) = files::current(ws)?;
        let traced = report::evidence(c, app, draft, ws.today);
        let text: Vec<_> = traced
            .iter()
            .map(|t| {
                format!(
                    "{} {}\n{}",
                    t.line,
                    t.text,
                    t.facts
                        .iter()
                        .map(|f| format!("  {} «{}» ({})", f.id, contacts::mask(&f.quote), f.source))
                        .collect::<Vec<_>>()
                        .join("\n")
                )
            })
            .collect();
        return out.result(text.join("\n"), &masked(&traced)?);
    };
    if let Some(f) = c.fact(id) {
        let approval = f
            .decision
            .approval
            .as_ref()
            .map(|a| {
                let did = match f.decision.status {
                    Status::Superseded => "Corrected",
                    Status::Rejected => "Refused",
                    _ => "Approved",
                };
                format!("\n  {did} with «{}» ({:?}, {})", view::said(&a.reply), a.channel, a.at)
            })
            .unwrap_or_default();
        let text = format!("{} {}\n{}{approval}", f.id, f.statement, origin(&f.evidence));
        return out.result(text, &masked(f)?);
    }
    if let Some(e) = c.entry(id) {
        let quotes: Vec<_> = e.evidence.iter().map(origin).collect();
        let text = format!("{} {}\n{}", e.id, view::heading(e, c.settings.language), quotes.join("\n"));
        return out.result(text, &masked(e)?);
    }
    Err(Failure::new(Exit::Refused, "unknown_item", format!("there is no {id}")))
}

/// `curricle match` and `curricle gaps`.
pub(crate) fn alignment(ws: &Workspace, gaps: bool, out: Out) -> Result {
    let none = || Failure::new(Exit::Refused, "no_match", "no match yet: `curricle next`");
    let app = ws.career.application().ok_or_else(none)?;
    let score = report::scored(&ws.career, app).ok_or_else(none)?;
    if gaps {
        let open: Vec<_> = score
            .lines
            .iter()
            .filter(|l| l.facts.is_empty() || !matches!(l.state, curricle_core::job::State::Confirmed))
            .collect();
        let lang = ws.career.settings.language;
        let text: Vec<_> = open
            .iter()
            .map(|l| {
                format!("{} {}: {}. {}", l.requirement, report::state_name(lang, l.state), l.text, l.reason)
            })
            .collect();
        return out
            .result(if text.is_empty() { "Nothing is missing.".into() } else { text.join("\n") }, &open);
    }
    let measures = report::measures(&ws.career, app, flow::current_draft(app), ws.career.settings.language);
    out.result(
        report::match_page(&ws.career, app, flow::current_draft(app)),
        &json!({ "measures": measures, "score": score }),
    )
}

/// `curricle compare`.
pub(crate) fn compare(ws: &Workspace, out: Out) -> Result {
    let (app, _) = files::current(ws)?;
    let page = report::compare_page(&ws.career, app, ws.today);
    out.result(&page, &json!({ "page": page }))
}

/// Findings on any file. Each one names the line of the file where its passage begins.
fn lint_file(file: &str, lang: Option<Lang>, rules: &lint::Config) -> Result<Vec<lint::Finding>> {
    let (name, _, bytes) = import::fetch(file)?;
    let lower = name.to_ascii_lowercase();
    let is_markdown = lower.ends_with(".md") || lower.ends_with(".markdown");
    // Markdown is read as plain text, so that every line keeps its number: the reader of Markdown takes
    // comments out, and the lines inside them with them.
    let text = crate::child::read(if is_markdown { "lint.txt" } else { &name }, &bytes)?.text;
    let lang = lang.or_else(|| Lang::detect(&text)).unwrap_or(Lang::En);
    let blocks = if is_markdown { markdown::blocks(&text) } else { markdown::lines(&text) };
    let names: Vec<_> = blocks.iter().map(|b| (b.line.to_string(), b.section.to_string())).collect();
    let passages: Vec<_> = blocks
        .iter()
        .zip(&names)
        .map(|(b, (id, group))| lint::Passage { id, role: b.role, group, text: &b.text })
        .collect();
    Ok(lint::lint(&passages, lang, rules))
}

/// `curricle lint`: the current resume, or any text.
pub(crate) fn lint(
    open: impl FnOnce() -> Result<Workspace>,
    file: Option<&str>,
    lang: Option<Lang>,
    out: Out,
) -> Result {
    let findings = if let Some(file) = file {
        // The words that the person forbade or allowed hold for any text; outside a workspace there are none.
        let rules = match open() {
            Ok(ws) => resume::voice_rules(&ws.career),
            Err(f) if f.code == "no_workspace" => lint::Config::default(),
            Err(f) => return Err(f),
        };
        lint_file(file, lang, &rules)?
    } else {
        let ws = open()?;
        let (app, draft) = files::current(&ws)?;
        draft.resume.lint(&ws.career, app, ws.today)
    };
    let lines: Vec<_> = findings
        .iter()
        .map(|f| format!("{:?} {} {}: «{}» {}", f.severity, f.rule, f.passages.join(","), f.excerpt, f.hint))
        .collect();
    out.result(if lines.is_empty() { "No findings.".into() } else { lines.join("\n") }, &findings)?;
    if findings.iter().any(|f| f.severity == lint::Severity::Error) {
        Err(Failure::after_report("lint_errors", "some findings are errors"))
    } else {
        Ok(())
    }
}

/// `curricle doctor`.
pub(crate) fn doctor(open: impl FnOnce() -> Result<Workspace>, out: Out) -> Result {
    let mut checks: Vec<(&str, bool, String)> = vec![(
        "engine",
        true,
        format!(
            "{} (protocol {PROTOCOL}, {} {})",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH
        ),
    )];
    match open() {
        Ok(ws) => {
            checks.push(("workspace", true, format!("{} at revision {}", shown(&ws.root), ws.career.rev)));
            let probe = ws.root.join("state").join("probe");
            let writable = crate::workspace::write(&probe, b"").and_then(|()| Ok(fs::remove_file(&probe)?));
            checks.push((
                "writable",
                writable.is_ok(),
                writable.err().map_or_else(|| "yes".into(), |f| f.message),
            ));
        }
        Err(f) if f.code == "no_workspace" => checks.push(("workspace", true, "none here".into())),
        Err(f) => checks.push(("workspace", false, format!("{}: {}", f.code, f.message))),
    }
    let sample = crate::child::read("check.md", b"# ok\n");
    checks.push((
        "document reader",
        sample.is_ok(),
        sample.err().map_or_else(|| "runs in its own process".into(), |f| f.message),
    ));
    checks.extend(install::diagnose()?);
    let text: Vec<_> =
        checks.iter().map(|(n, ok, d)| format!("[{}] {n}: {d}", if *ok { "ok" } else { "!!" })).collect();
    let value: Vec<_> =
        checks.iter().map(|(n, ok, d)| json!({ "check": n, "ok": ok, "detail": d })).collect();
    out.result(text.join("\n"), &value)?;
    if checks.iter().all(|(_, ok, _)| *ok) {
        Ok(())
    } else {
        Err(Failure::after_report("doctor", "something needs attention"))
    }
}

/// `curricle validate`. Opening the workspace already checked the state, the texts and every quote.
pub(crate) fn validate(ws: &Workspace, out: Out) -> Result {
    let mut problems = Vec::new();
    let originals = ws
        .career
        .sources
        .iter()
        .map(|s| (&s.id, &s.original))
        .chain(ws.career.applications.iter().filter_map(|a| Some((&a.id, &a.post.as_ref()?.original))));
    for (id, hash) in originals {
        let answer = ws.career.source(id).is_some_and(|s| s.kind == SourceKind::Answer);
        let kept = fs::read(ws.root.join("originals").join(hash))
            .is_ok_and(|b| curricle_core::model::sha256(&b) == *hash);
        if !answer && !kept {
            problems.push(format!("the original file of {id} is missing or changed"));
        }
    }
    for app in &ws.career.applications {
        for d in &app.drafts {
            if d.decision.status == Status::Approved
                && let Err(issues) =
                    curricle_core::resume::assemble(&ws.career, app, d, ws.today, Stage::Final)
            {
                problems.push(format!(
                    "{} {}: approved, and no longer printable ({})",
                    app.id,
                    d.id,
                    issues.iter().map(|i| i.code.as_str()).collect::<Vec<_>>().join(", ")
                ));
            }
        }
    }
    let quotes = ws.career.facts.len() + ws.career.entries.iter().map(|e| e.evidence.len()).sum::<usize>();
    let text = if problems.is_empty() {
        format!("{quotes} quotes checked against {} texts. Everything holds.", ws.texts.0.len())
    } else {
        problems.join("\n")
    };
    out.result(text, &json!({ "valid": problems.is_empty(), "quotes": quotes, "problems": problems }))?;
    if problems.is_empty() {
        Ok(())
    } else {
        Err(Failure::after_report("invalid", "the workspace has problems"))
    }
}

/// `curricle schema`.
pub(crate) fn schema(name: Option<&str>, out: Out) -> Result {
    let mut all: Vec<(&str, Value)> = vec![
        ("career", schemars::schema_for!(Career).to_value()),
        ("step", schemars::schema_for!(steps::Envelope).to_value()),
    ];
    all.extend(TaskKind::samples().into_iter().map(|k| (k.name(), k.schema())));
    let names: Vec<_> = all.iter().map(|(n, _)| *n).collect();
    let Some(name) = name else { return out.result(names.join("\n"), &names) };
    match all.iter().find(|(n, _)| *n == name) {
        Some((_, schema)) => out.result(serde_json::to_string_pretty(schema)?, schema),
        None => Err(Failure::usage(format!("there is no schema {name}: {}", names.join(", ")))),
    }
}

/// `curricle capabilities`: what an agent or a program can count on.
pub(crate) fn capabilities(out: Out) -> Result {
    let templates: Vec<_> = Template::ALL.map(curricle_render::profile).to_vec();
    // Most rules exist once for each language, under the same name.
    let rules: BTreeMap<&str, Value> = lint::rules()
        .iter()
        .map(|r| (r.id.as_ref(), json!({ "id": r.id, "severity": r.severity })))
        .collect();
    let rules: Vec<_> = rules.into_values().collect();
    let value = json!({
        "engine": env!("CARGO_PKG_VERSION"),
        "protocol": PROTOCOL,
        "schema": SCHEMA,
        "calls_models": false,
        "input": ["pdf", "docx", "md", "txt", "html", "json", "yaml", "toml", "csv", "https"],
        "output": ["pdf", "docx", "md", "json-resume"],
        "languages": ["en", "it"],
        "templates": templates,
        "tasks": TaskKind::samples().iter().map(|k| json!({ "kind": k.name(), "mode": k.mode() })).collect::<Vec<_>>(),
        "reviewers": flow::ROLES,
        "versions": VARIANTS.iter().map(|(n, d)| json!({ "name": n, "strategy": d })).collect::<Vec<_>>(),
        "rules": rules,
    });
    let text = format!(
        "curricle {} · protocol {PROTOCOL} · {SCHEMA}\nreads: pdf docx md txt html json yaml toml csv, public addresses\nwrites: pdf docx md json-resume\nlanguages: en it\ntemplates: {}\nversions: {}\nreviewers: {}\nrules: {}",
        env!("CARGO_PKG_VERSION"),
        templates.iter().map(|t| t.name).collect::<Vec<_>>().join(" "),
        VARIANTS.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(" "),
        flow::ROLES.join(" "),
        lint::rules()
            .iter()
            .map(|r| r.id.as_ref())
            .collect::<BTreeSet<&str>>()
            .into_iter()
            .collect::<Vec<_>>()
            .join(" "),
    );
    out.result(text, &value)
}

/// `curricle job list` and `curricle job use`.
pub(crate) fn jobs(ws: &Workspace, out: Out) -> Result {
    let active = ws.career.active.as_deref();
    let exported = |a: &Application| a.drafts.iter().rev().find_map(|d| d.exported.clone());
    let line = |a: &Application| {
        let versions: Vec<_> = a
            .drafts
            .iter()
            .map(|d| d.variant.as_str())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        format!(
            "{} {} {} [{}] {}",
            if active == Some(&a.id) { "*" } else { " " },
            a.id,
            a.profile.as_ref().map_or(a.slug.as_str(), |p| &p.title),
            versions.join(" "),
            exported(a).map_or_else(|| "not exported".into(), |folder| format!("exported to {folder}"))
        )
    };
    let list: Vec<_> = ws
        .career
        .applications
        .iter()
        .map(|a| {
            json!({
                "id": a.id, "slug": a.slug, "created": a.created, "active": active == Some(&a.id),
                "exported": exported(a),
            })
        })
        .collect();
    out.result(ws.career.applications.iter().map(line).collect::<Vec<_>>().join("\n"), &list)
}

pub(crate) fn use_job(mut ws: Workspace, id: &str, out: Out) -> Result {
    if !ws.career.applications.iter().any(|a| a.id == id) {
        return Err(Failure::new(
            Exit::Refused,
            "unknown_application",
            format!("there is no application {id}"),
        ));
    }
    ws.career.active = Some(id.into());
    ws.save("job", vec![id.into()])?;
    steps::next(ws, out)
}

/// A folder for a new workspace must exist: creating one from a typo helps nobody.
pub(crate) fn init(folder: &Path, lang: Lang, out: Out) -> Result {
    if !folder.is_dir() {
        return Err(Failure::new(Exit::Input, "no_folder", format!("{} is not a folder", folder.display())));
    }
    let ws = Workspace::create(folder, lang)?;
    out.result(
        format!("Workspace ready in {}. It stays on this computer; what the agent reads goes to its provider.\nThen: curricle next", shown(&ws.root)),
        &json!({ "workspace": shown(&ws.root), "language": lang.code() }),
    )
}
