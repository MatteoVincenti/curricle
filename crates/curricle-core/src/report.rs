//! Reports for the person: the eight measures, the evidence behind each line, the final audit, the comparison
//! of versions. None of this ever enters a document for an employer.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use curricle_text::Lang;
use curricle_text::lint::Severity;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ats;
use crate::dates::YearMonth;
use crate::job::{Necessity, State};
use crate::ledger::{self, Texts};
use crate::model::{Application, Approval, Career, Channel};
use crate::resume::{self, Draft, Stage, Verdict, Weight, fill};
use crate::say;
use crate::score::{self, Range, Score, percent};
use crate::view;

/// One measure with the way it was obtained.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Measure {
    pub name: String,
    /// From 0 to 100, or nothing when it cannot be expressed as a number.
    #[serde(default)]
    pub value: Option<Range>,
    pub how: String,
}

/// The eight measures, always apart: they answer different questions and must not be averaged.
pub fn measures(career: &Career, app: &Application, draft: Option<&Draft>, lang: Lang) -> Vec<Measure> {
    let scored = scored(career, app);
    let exact = |v: f32| Range { low: v, high: v };
    let measure = |name: &str, value: Option<Range>| Measure {
        name: name.into(),
        value,
        how: say::measure(lang, name).1.into(),
    };
    let score = scored.as_ref();
    let editorial = draft.map(|d| {
        let total = d.resume.lines().count();
        let marked: BTreeSet<&String> =
            d.findings.iter().filter(|f| f.severity >= Severity::Warning).flat_map(|f| &f.passages).collect();
        exact(percent(1.0 - ratio(marked.len(), total)))
    });
    let mut reading = measure("recruiter-assessment", None);
    for r in draft
        .into_iter()
        .flat_map(|d| &d.reviews)
        .filter(|r| matches!(r.role.as_str(), "recruiter" | "hiring-manager"))
    {
        let verdict = match r.verdict {
            Verdict::Pass => say::pick(lang, "would go on", "andrebbe avanti"),
            _ => say::pick(lang, "asks for changes", "chiede modifiche"),
        };
        let _ = write!(reading.how, " {}: {verdict}. {}", r.role, r.summary);
    }
    vec![
        measure("requirement-alignment", score.and_then(|s| s.alignment)),
        measure("mandatory-coverage", score.and_then(|s| s.mandatory)),
        measure("evidence-coverage", score.and_then(|s| s.evidence_coverage).map(exact)),
        measure("evidence-confidence", score.and_then(|s| s.evidence_confidence).map(exact)),
        measure("resume-coverage", draft.zip(score).and_then(|(d, s)| resume_coverage(d, s)).map(exact)),
        measure(
            "parsing-compatibility",
            draft.and_then(|d| d.render.as_ref()).map(|r| exact(r.report.recovered)),
        ),
        measure("editorial-quality", editorial),
        reading,
    ]
}

fn ratio(part: usize, whole: usize) -> f32 {
    #[allow(clippy::cast_precision_loss, reason = "a few dozen lines")]
    let share = part as f32 / whole.max(1) as f32;
    share.min(1.0)
}

pub fn scored(career: &Career, app: &Application) -> Option<Score> {
    Some(score::score(career, app.profile.as_ref()?, app.mapping.as_ref()?))
}

fn resume_coverage(draft: &Draft, score: &Score) -> Option<f32> {
    let used: BTreeSet<&String> = draft
        .resume
        .lines()
        .flat_map(|(_, l)| &l.facts)
        .chain(draft.resume.skills.iter().flat_map(|g| g.items.iter().map(|i| &i.fact)))
        .chain(draft.resume.positions.iter().map(|p| &p.entry))
        .collect();
    let backed: Vec<_> =
        score.lines.iter().filter(|l| !l.facts.is_empty() && l.state != State::Gap).collect();
    let total: f32 = backed.iter().map(|l| l.weight).sum();
    let shown: f32 =
        backed.iter().filter(|l| l.facts.iter().any(|f| used.contains(f))).map(|l| l.weight).sum();
    (total > 0.0).then(|| percent(shown / total))
}

/// What stands behind one line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Traced {
    pub line: String,
    pub text: String,
    pub entry: Option<String>,
    pub facts: Vec<TracedFact>,
    /// Decision of the person on this very line, when it needed one.
    #[serde(default)]
    pub approval: Option<Approval>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TracedFact {
    pub id: String,
    pub statement: String,
    pub quote: String,
    /// The earlier words that this quote corrects, the latest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub corrects: Vec<String>,
    pub source: String,
    pub source_hash: String,
    pub start: usize,
    pub channel: Channel,
    pub approval: Option<Approval>,
}

/// The evidence report: from every printed sentence back to the words of a source.
pub fn evidence(career: &Career, app: &Application, draft: &Draft, today: YearMonth) -> Vec<Traced> {
    let trace = |id: &String| {
        let fact = career.fact(id)?;
        let source = career.source(&fact.evidence.source)?;
        Some(TracedFact {
            id: id.clone(),
            statement: fact.statement.clone(),
            quote: fact.evidence.quote.clone(),
            corrects: career.corrected(source).map(|f| f.evidence.quote.clone()).collect(),
            source: source.name.clone(),
            source_hash: source.original.clone(),
            start: fact.evidence.start,
            channel: source.channel,
            approval: fact.decision.approval.clone(),
        })
    };
    let lines = draft.resume.lines().map(|(entry, l)| Traced {
        line: l.id.clone(),
        text: fill(&l.text, career, today).unwrap_or_else(|_| l.text.clone()),
        entry: entry.map(str::to_string),
        facts: l.facts.iter().filter_map(trace).collect(),
        approval: app.approved_lines.get(&resume::line_hash(career, app.lang, l)).cloned(),
    });
    let skills = draft.resume.skills.iter().flat_map(|g| &g.items).map(|i| Traced {
        line: "skill".into(),
        text: i.term.clone(),
        entry: None,
        facts: trace(&i.fact).into_iter().collect(),
        approval: None,
    });
    lines.chain(skills).collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Gate {
    pub id: String,
    pub passed: bool,
    pub detail: String,
}

/// The last control before a package leaves the engine.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Audit {
    pub passed: bool,
    pub gates: Vec<Gate>,
    /// What the person should know although nothing is broken.
    pub remarks: Vec<String>,
}

pub fn audit(career: &Career, texts: &Texts, app: &Application, draft: &Draft, today: YearMonth) -> Audit {
    let mut gates = Vec::new();
    let mut gate = |id: &str, problem: Option<String>, fine: &str| {
        gates.push(Gate {
            id: id.into(),
            passed: problem.is_none(),
            detail: problem.unwrap_or_else(|| fine.to_string()),
        });
    };
    let list = |issues: Vec<ledger::Issue>| {
        (!issues.is_empty()).then(|| {
            issues
                .iter()
                .take(5)
                .map(|i| format!("{} {}: {}", i.code, i.path, i.message))
                .collect::<Vec<_>>()
                .join("; ")
        })
    };
    gate(
        "evidence",
        list(ledger::integrity(career, texts)),
        "every quote is still at its place in its source",
    );
    let assembled = resume::assemble(career, app, draft, today, Stage::Final);
    gate(
        "claims-and-approvals",
        list(assembled.as_ref().err().cloned().unwrap_or_default()),
        "every line rests on approved facts and every approval matches what was approved",
    );
    let errors =
        draft.resume.lint(career, app, today).iter().filter(|f| f.severity == Severity::Error).count();
    gate(
        "editorial",
        (errors > 0).then(|| format!("{errors} errors of the editorial rules")),
        "no error of the editorial rules",
    );
    let hash = draft.resume.hash();
    let read = draft.reviews.iter().any(|r| r.role == "evidence" && r.resume == hash);
    let edited_by_person = draft.revisions > 0;
    gate(
        "evidence-review",
        (!read && !edited_by_person).then(|| "nobody has compared this text with its evidence".into()),
        "the text was compared with its evidence in a separate role",
    );
    let doc = assembled.ok().map(|d| crate::model::hash_of(&d));
    let render = draft.render.as_ref().filter(|r| Some(&r.input) == doc.as_ref());
    gate(
        "files",
        render.is_none().then(|| "the files do not match the approved text: render again".into()),
        "the files come from the approved text",
    );
    let failed =
        render.map(|r| r.report.failures().map(|c| c.id.clone()).collect::<Vec<_>>()).unwrap_or_default();
    gate(
        "round-trip",
        (!failed.is_empty()).then(|| failed.join(", ")),
        "the files give back the text, in order, with nothing added",
    );
    gate(
        "final-approval",
        (!draft.final_decision.approved(doc.as_deref().unwrap_or("-")))
            .then(|| "the person has not approved these files".into()),
        "the person approved these files",
    );
    Audit { passed: gates.iter().all(|g| g.passed), remarks: remarks(career, app, draft), gates }
}

fn remarks(career: &Career, app: &Application, draft: &Draft) -> Vec<String> {
    let mut out = Vec::new();
    let relayed = career
        .usable_facts()
        .filter(|f| f.decision.approval.as_ref().is_some_and(|a| a.channel == Channel::Relayed))
        .count();
    if relayed > 0 {
        out.push(format!("{relayed} approvals of facts were reported by the agent. The engine kept the words, and cannot prove who wrote them."));
    }
    if draft.reviews.iter().any(|r| r.independence == resume::Independence::SameContext) {
        out.push("Some reviews were made in the same conversation that wrote the resume: they are separate roles, not independent readers.".into());
    }
    for r in &draft.reviews {
        for f in r.findings.iter().filter(|f| f.weight == Weight::Must) {
            out.push(format!("Open remark of the {}: {}", r.role, f.issue));
        }
    }
    if let Some(score) = scored(career, app) {
        for l in score.lines.iter().filter(|l| {
            l.necessity == Necessity::Must && matches!(l.state, State::Gap | State::Unknown | State::Clarify)
        }) {
            out.push(format!("Mandatory and not shown: {}", l.text));
        }
        if !score.protected.is_empty() {
            out.push(format!(
                "The posting touches protected characteristics ({}). They were left out of every score.",
                score.protected.join(", ")
            ));
        }
    }
    out
}

pub fn show_range(value: Option<Range>) -> String {
    match value {
        Some(r) if (r.high - r.low).abs() < 0.05 => format!("{:.0}%", r.low),
        Some(r) => format!("{:.0}–{:.0}%", r.low, r.high),
        None => "–".into(),
    }
}

/// The match report as a page.
pub fn match_page(career: &Career, app: &Application, draft: Option<&Draft>) -> String {
    let lang = career.settings.language;
    let pick = |en: &'static str, it: &'static str| say::pick(lang, en, it);
    let Some(score) = scored(career, app) else {
        return pick("No match yet.\n", "Nessun confronto ancora.\n").into();
    };
    let mut out = format!("# {}\n\n", app.profile.as_ref().map(|p| p.title.as_str()).unwrap_or_default());
    out += pick(
        "These numbers measure how the approved facts answer the posting. They are not the probability of being called.\n\n",
        "Questi numeri misurano quanto i fatti approvati rispondono all'annuncio. Non sono la probabilità di essere chiamati.\n\n",
    );
    for m in measures(career, app, draft, lang) {
        let _ = writeln!(out, "- **{}**: {}. {}", say::measure(lang, &m.name).0, show_range(m.value), m.how);
    }
    let _ = writeln!(
        out,
        "\n| | {} | {} | {} | {} |\n|---|---|---|---|---|",
        pick("Requirement", "Requisito"),
        pick("State", "Stato"),
        pick("Weight", "Peso"),
        pick("Why", "Perché")
    );
    for l in &score.lines {
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} {} |",
            l.requirement,
            cell(&l.text),
            state_name(lang, l.state),
            l.weight,
            cell(&l.reason),
            l.facts.join(" ")
        );
    }
    if !score.open.is_empty() {
        let _ = writeln!(
            out,
            "\n{} {}",
            pick("What could move the result most:", "Che cosa può spostare di più il risultato:"),
            score.open.join(", ")
        );
    }
    if !score.protected.is_empty() {
        let _ = writeln!(
            out,
            "\n{} {}",
            pick(
                "Left out because they touch protected characteristics:",
                "Esclusi perché riguardano caratteristiche protette:"
            ),
            score.protected.join(", ")
        );
    }
    out
}

fn cell(text: &str) -> String {
    text.replace('|', "/").split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn state_name(lang: Lang, state: State) -> &'static str {
    match state {
        State::Confirmed => say::pick(lang, "confirmed", "confermato"),
        State::Partial => say::pick(lang, "partial", "parziale"),
        State::Transferable => say::pick(lang, "transferable", "trasferibile"),
        State::Clarify => say::pick(lang, "to clarify", "da chiarire"),
        State::Unknown => say::pick(lang, "unknown", "non si sa"),
        State::Gap => say::pick(lang, "gap", "manca"),
    }
}

/// The audit as a page.
pub fn audit_page(audit: &Audit, report: Option<&ats::Report>) -> String {
    let mut out = format!("# Audit: {}\n\n", if audit.passed { "passed" } else { "not passed" });
    for g in &audit.gates {
        let _ = writeln!(out, "- [{}] {}: {}", if g.passed { "x" } else { " " }, g.id, g.detail);
    }
    if !audit.remarks.is_empty() {
        out += "\n## To know\n\n";
        for r in &audit.remarks {
            let _ = writeln!(out, "- {r}");
        }
    }
    if let Some(report) = report {
        out += "\n## Checks on the files\n\n| Check | Basis | Result | Detail |\n|---|---|---|---|\n";
        for c in &report.checks {
            let _ = writeln!(out, "| {} | {:?} | {:?} | {} |", c.id, c.basis, c.status, cell(&c.detail));
        }
    }
    out
}

/// Answers of the interview for one application.
pub fn interview_page(career: &Career, app: &Application) -> String {
    let mut out = String::from("# Interview\n");
    for q in career.questions.iter().filter(|q| q.application.as_deref() == Some(&app.id)) {
        let _ = write!(out, "\n**{}**\n", q.text);
        match &q.outcome {
            Some(o) if !o.reply.is_empty() => {
                let _ = writeln!(out, "\n{}", o.reply);
            }
            Some(o) => {
                let _ = writeln!(out, "\n({:?})", o.status);
            }
            None => out += "\n(open)\n",
        }
    }
    out
}

/// The opinions of the reviewers.
pub fn review_page(draft: &Draft) -> String {
    let mut out = String::from("# Reviews\n");
    for r in &draft.reviews {
        let _ = write!(out, "\n## {} ({:?}, {:?})\n\n{}\n", r.role, r.verdict, r.independence, r.summary);
        for f in &r.findings {
            let _ = writeln!(
                out,
                "- {:?} {}: {}{}",
                f.weight,
                f.line.as_deref().unwrap_or("-"),
                f.issue,
                f.suggestion.as_ref().map(|s| format!(" → {s}")).unwrap_or_default()
            );
        }
    }
    out
}

/// Differences between the versions of one application.
pub fn compare_page(career: &Career, app: &Application, today: YearMonth) -> String {
    let lang = career.settings.language;
    let mut latest: Vec<&Draft> = Vec::new();
    for d in app.drafts.iter().rev() {
        if !latest.iter().any(|l| l.variant == d.variant) {
            latest.push(d);
        }
    }
    latest.reverse();
    let mut out = String::from("# Versions\n");
    let all: BTreeSet<&String> =
        latest.iter().flat_map(|d| d.resume.lines().flat_map(|(_, l)| &l.facts)).collect();
    for d in &latest {
        let words: usize = d.resume.lines().map(|(_, l)| l.text.split_whitespace().count()).sum();
        let used: BTreeSet<&String> = d.resume.lines().flat_map(|(_, l)| &l.facts).collect();
        let _ = write!(out, "\n## {}\n\n{}\n\n", d.variant, d.resume.positioning);
        let _ = writeln!(
            out,
            "- {words} words, {} lines, {} pages",
            d.resume.lines().count(),
            d.render.as_ref().map_or_else(|| "?".into(), |r| r.pages.to_string())
        );
        for m in measures(career, app, Some(d), Lang::En).iter().filter(|m| {
            matches!(m.name.as_str(), "resume-coverage" | "parsing-compatibility" | "editorial-quality")
        }) {
            let _ = writeln!(out, "- {}: {}", m.name, show_range(m.value));
        }
        let missing: Vec<_> = all
            .iter()
            .filter(|f| !used.contains(**f))
            .filter_map(|f| career.fact(f))
            .map(|f| format!("{} ({})", f.statement, f.id))
            .collect();
        if !missing.is_empty() {
            let _ = writeln!(out, "- not here and in another version: {}", missing.join("; "));
        }
        for o in &d.resume.omitted {
            let _ = writeln!(
                out,
                "- left out: {} ({})",
                career.entry(&o.entry).map(|e| view::heading(e, lang)).unwrap_or_default(),
                o.reason
            );
        }
        for r in d.reviews.iter().filter(|r| r.role == "recruiter") {
            let _ = writeln!(out, "- recruiter: {}", r.summary);
        }
        let ready = resume::assemble(career, app, d, today, Stage::Final).is_ok();
        let _ = writeln!(out, "- {}", if ready { "approved" } else { "not approved" });
    }
    out
}
