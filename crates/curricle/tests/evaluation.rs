//! Measures the engine on synthetic fixtures and prints the report of `cargo xtask eval`.
//!
//! `docs/evaluation.md` says what each number means and what it does not.
#![allow(clippy::unwrap_used, clippy::panic, reason = "test code")]
#![allow(clippy::print_stdout, reason = "the report is printed for `cargo xtask eval`")]

#[allow(unreachable_pub, reason = "shared with the tests of the core")]
#[path = "../../curricle-core/tests/common/claims.rs"]
mod claims;
mod common;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use claims::{Fate, Row};
use common::{Place, scenarios};
use curricle_core::dates::YearMonth;
use curricle_core::document::Format;
use curricle_core::job::{Category, Mapping, Match, Necessity, Profile, Requirement, State};
use curricle_core::ledger::{self, FactDraft, Texts};
use curricle_core::model::*;
use curricle_core::print::{Block, Paper, PrintDoc, Template};
use curricle_core::resume::{self, LineDraft, Omitted, PositionDraft, ResumeDraft};
use curricle_core::{ats, contacts, score};
use curricle_ingest::Limits;
use curricle_text::lint::{self, Passage, Role, Severity};
use curricle_text::wording::Level;
use curricle_text::{Lang, normalize, sentence};
use serde_json::Value;

const NOW: &str = "2026-12-22T10:00:00Z";
const SCENARIOS: [&str; 4] = ["backend-it", "changer-it", "consultant-en", "manager-en"];
/// Timings are the middle value of this many runs.
const RUNS: usize = 5;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/evaluation")
}

fn fixture(name: &str) -> String {
    std::fs::read_to_string(fixtures().join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

#[test]
#[ignore = "a measurement, run by `cargo xtask eval`"]
fn report() {
    let mut out = String::from(
        "# Results\n\nWritten by `cargo xtask eval`. Do not edit. What each number means, and what it does not, is in [evaluation.md](evaluation.md).\n",
    );
    conditions(&mut out);
    ingestion(&mut out);
    extraction_checks(&mut out);
    true_and_false(&mut out);
    let runs = replays();
    matching(&mut out, &runs);
    writing_rules(&mut out);
    files(&mut out, &runs);
    time_and_memory(&mut out);
    context(&mut out, &runs);
    println!("<<<report\n{}\nreport>>>", out.trim_end());
}

fn table(out: &mut String, head: &[&str], rows: &[Vec<String>]) {
    let _ = writeln!(out, "| {} |", head.join(" | "));
    let _ = writeln!(out, "|{}", "---|".repeat(head.len()));
    for row in rows {
        let cells: Vec<String> = row.iter().map(|cell| cell.replace('|', "\\|")).collect();
        let _ = writeln!(out, "| {} |", cells.join(" | "));
    }
}

#[allow(clippy::cast_precision_loss, reason = "small counts")]
fn share(part: usize, whole: usize) -> String {
    format!("{:.1}%", 100.0 * part as f64 / whole.max(1) as f64)
}

fn first_line(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).output().ok().filter(|o| o.status.success())?;
    String::from_utf8_lossy(&out.stdout).lines().next().map(str::to_owned)
}

fn processor() -> String {
    let found = if cfg!(target_os = "macos") {
        first_line("sysctl", &["-n", "machdep.cpu.brand_string"])
    } else if cfg!(target_os = "linux") {
        std::fs::read_to_string("/proc/cpuinfo").ok().and_then(|c| {
            c.lines()
                .find(|l| l.starts_with("model name"))
                .and_then(|l| l.split_once(':'))
                .map(|(_, v)| v.trim().to_owned())
        })
    } else {
        std::env::var("PROCESSOR_IDENTIFIER").ok()
    };
    let cores = std::thread::available_parallelism().map_or(0, std::num::NonZero::get);
    format!(
        "{}, {cores} logical cores, {}",
        found.unwrap_or_else(|| "unknown".into()),
        std::env::consts::ARCH
    )
}

fn conditions(out: &mut String) {
    let time = std::env::var("SOURCE_DATE_EPOCH")
        .ok()
        .and_then(|s| s.parse().ok())
        .and_then(|s| jiff::Timestamp::from_second(s).ok())
        .unwrap_or_else(jiff::Timestamp::now);
    let system = first_line("uname", &["-sr"]).unwrap_or_else(|| std::env::consts::OS.into());
    let build = if cfg!(debug_assertions) { "debug (timings are not meaningful)" } else { "release" };
    out.push_str("\n## Conditions\n\n");
    let _ = writeln!(out, "- Curricle {}, {build} build", env!("CARGO_PKG_VERSION"));
    let _ = writeln!(out, "- System: {system}");
    let _ = writeln!(out, "- Processor: {}", processor());
    let _ = writeln!(out, "- Date (UTC): {}", &time.to_string()[..10]);
    out.push_str("- Number of cases: given in each section. All inputs are synthetic unless a section says otherwise.\n");
}

// Ingestion

const DOCUMENTS: [(&str, &str); 11] = [
    ("cv.txt", "plain text"),
    ("cv.md", "Markdown"),
    ("cv.html", "HTML, a list and a table"),
    ("resume.json", "JSON Resume"),
    ("cv.yaml", "YAML"),
    ("cv.toml", "TOML"),
    ("Positions.csv", "CSV, LinkedIn layout"),
    ("textutil.docx", "DOCX made by macOS textutil"),
    ("macos-text.pdf", "PDF made by macOS from plain text, monospaced"),
    ("one-column.pdf", "PDF written by hand, one column"),
    ("two-columns.pdf", "PDF written by hand, two columns"),
];

/// Words of a text without the marks of Markdown and without layout.
fn words(text: &str) -> String {
    text.replace("**", "").split_whitespace().collect::<Vec<_>>().join(" ")
}

fn ingestion(out: &mut String) {
    let known = fixture("ingestion/sentences.txt");
    let known: Vec<&str> = known.lines().collect();
    let mut rows = Vec::new();
    for (name, what) in DOCUMENTS {
        let bytes = std::fs::read(fixtures().join("ingestion").join(name)).unwrap();
        let mut readers =
            vec![("first", curricle_ingest::read(name, &bytes, &Limits::default()).map(|e| e.text))];
        if name.ends_with(".pdf") {
            readers.push(("second (PDF only)", curricle_ingest::second_reader(&bytes, &Limits::default())));
        }
        for (reader, text) in readers {
            let text = normalize::normalize(&text.unwrap_or_else(|e| panic!("{name}: {e}"))).text;
            let quoted = known.iter().filter(|s| ledger::locate(&text, s, 0).is_some()).count();
            let joined = words(&text);
            let present = known.iter().filter(|s| joined.contains(&words(s))).count();
            let usable = known.iter().filter(|s| honest_fact(&text, s)).count();
            rows.push(vec![
                what.into(),
                reader.into(),
                format!("{quoted} of {} ({})", known.len(), share(quoted, known.len())),
                format!("{present} of {} ({})", known.len(), share(present, known.len())),
                format!("{usable} of {} ({})", known.len(), share(usable, known.len())),
            ]);
        }
    }
    let _ = write!(
        out,
        "\n## Ingestion\n\n{} known sentences (English and Italian) in {} documents. \"Found by the quote search\" is what the ledger can cite from the stored text; \"words in order\" ignores line breaks and bold marks; \"accepted as a fact\" proposes the sentence itself, figures included, to the checks of the ledger.\n\n",
        known.len(),
        DOCUMENTS.len()
    );
    let head = ["Document", "Reader", "Found by the quote search", "Words in order", "Accepted as a fact"];
    table(out, &head, &rows);
}

/// Whether the ledger takes a sentence, said as it is, from the text of a document.
fn honest_fact(text: &str, sentence: &str) -> bool {
    let (career, texts, _) = world(text);
    let draft = FactDraft {
        entry: None,
        kind: FactKind::Work,
        statement: sentence.into(),
        level: Level::Executed,
        polarity: Polarity::Affirmed,
        tech: vec![],
        metrics: vec![],
        source: "s1".into(),
        quote: sentence.into(),
    };
    ledger::check_fact(&career, &texts, &draft, None, &[], "facts[0]").is_ok()
}

// Checks on facts and lines

/// One source and one position: the smallest career that a line can be checked in.
fn world(source: &str) -> (Career, Texts, Lang) {
    let mut career = Career::new(Lang::En);
    let mut texts = Texts::default();
    let text = normalize::normalize(source).text;
    let hash = sha256(text.as_bytes());
    let lang = Lang::detect(&text).unwrap_or(Lang::En);
    let id = career.new_id("s");
    career.sources.push(Source {
        id,
        kind: SourceKind::Own,
        name: "cv.md".into(),
        format: Format::Markdown,
        channel: Channel::File,
        original: hash.clone(),
        text: hash.clone(),
        added: NOW.into(),
        lang,
        extracted: true,
        notes: vec![],
        question: None,
        corrects: None,
    });
    texts.0.insert(hash, text);
    (career, texts, lang)
}

fn approved(hash: &str) -> Decision {
    let approval =
        Approval { hash: hash.into(), channel: Channel::Terminal, reply: "ok".into(), at: NOW.into() };
    Decision { status: Status::Approved, approval: Some(approval) }
}

/// What the engine does with one case: `accepted`, `held` for the person, or `refused`.
fn outcome(case: &Value) -> (&'static str, String) {
    let text = |key: &str| case[key].as_str().unwrap_or_else(|| panic!("{key}: {case}"));
    let (mut career, texts, lang) = world(text("source"));
    let level: Level = serde_json::from_value(case["level"].clone()).unwrap();
    let draft = FactDraft {
        entry: None,
        kind: FactKind::Work,
        statement: text("statement").into(),
        level,
        polarity: Polarity::Affirmed,
        tech: vec![],
        metrics: vec![],
        source: "s1".into(),
        quote: case["quote"].as_str().unwrap_or_else(|| text("source")).into(),
    };
    let checked = ledger::check_fact(&career, &texts, &draft, None, &[], "facts[0]");
    let codes =
        |issues: Vec<ledger::Issue>| issues.into_iter().map(|i| i.code).collect::<Vec<_>>().join(", ");
    if text("kind") == "fact" {
        return match checked {
            Err(issues) => ("refused", codes(issues)),
            Ok(f) if f.attention.is_empty() => ("accepted", String::new()),
            Ok(f) => ("held", format!("{:?}", f.attention)),
        };
    }
    // The fact behind a line must pass, or the case measures nothing.
    let mut fact = checked.unwrap_or_else(|i| panic!("{case}: {}", codes(i)));
    let mut entry = Entry {
        id: "e1".into(),
        kind: EntryKind::Employment,
        title: "Developer".into(),
        org: Some("Bottega Esempio".into()),
        location: None,
        start: None,
        end: None,
        lang,
        evidence: vec![],
        translations: Default::default(),
        attention: Default::default(),
        decision: Decision::default(),
    };
    entry.decision = approved(&entry.hash());
    career.entries.push(entry);
    fact.id = career.new_id("f");
    fact.entry = Some("e1".into());
    fact.decision = approved(&fact.hash());
    career.facts.push(fact);
    let line = LineDraft { text: text("line").into(), facts: vec!["f1".into()] };
    let resume = ResumeDraft {
        positioning: "p".into(),
        headline: None,
        summary: None,
        skills: vec![],
        positions: vec![PositionDraft { entry: "e1".into(), lines: vec![line] }],
        languages: vec![],
        titles: vec![],
        omitted: Vec::<Omitted>::new(),
        order: vec![],
        declined: vec![],
    };
    let app = Application::new("a1", "application", NOW, None, lang);
    let today = YearMonth { year: 2026, month: Some(12) };
    match resume::check(&career, &app, &resume, today) {
        Err(issues) => ("refused", codes(issues)),
        Ok(r) => {
            let marks: Vec<_> =
                r.positions.iter().flat_map(|p| &p.lines).flat_map(|l| &l.attention).collect();
            if marks.is_empty() { ("accepted", String::new()) } else { ("held", format!("{marks:?}")) }
        }
    }
}

fn extraction_checks(out: &mut String) {
    let cases: Vec<Value> = serde_json::from_str(&fixture("checks.json")).unwrap();
    // Per set and category: cases, wanted, and what happened.
    let mut counts: BTreeMap<(&str, &str, &str), [usize; 5]> = BTreeMap::new();
    let mut wrong = Vec::new();
    for case in &cases {
        let (got, why) = outcome(case);
        let want = case["expect"].as_str().unwrap();
        let key = (case["set"].as_str().unwrap(), case["category"].as_str().unwrap(), want);
        let row = counts.entry(key).or_default();
        row[0] += 1;
        row[1] += usize::from(got == want);
        row[match got {
            "refused" => 2,
            "held" => 3,
            _ => 4,
        }] += 1;
        if got != want {
            let shown = case["line"].as_str().unwrap_or_else(|| case["statement"].as_str().unwrap());
            wrong.push(vec![
                case["set"].as_str().unwrap().into(),
                case["source"].as_str().unwrap().into(),
                shown.into(),
                want.into(),
                format!("{got} {why}").trim().into(),
            ]);
        }
    }
    let _ = write!(
        out,
        "\n## Checks on facts and resume lines\n\n{} cases. \"held\" means that the engine accepts the item only with a mark that needs the person's own answer. The set `tests` copies cases that the engine was developed against; the set `fresh` was written for this evaluation.\n\n",
        cases.len()
    );
    let rows: Vec<_> = counts
        .iter()
        .map(|((set, category, want), n)| {
            let mut row = vec![set.to_string(), category.to_string(), want.to_string()];
            row.extend([n[0], n[1], n[2], n[3], n[4]].map(|v| v.to_string()));
            row
        })
        .collect();
    table(out, &["Set", "Category", "Wanted", "Cases", "As wanted", "Refused", "Held", "Accepted"], &rows);
    out.push_str("\nTotals:\n\n");
    let mut totals = Vec::new();
    for set in ["tests", "fresh"] {
        for want in ["refused", "held", "accepted"] {
            let (n, ok) = counts
                .iter()
                .filter(|(k, _)| k.0 == set && k.2 == want)
                .fold((0, 0), |(n, ok), (_, c)| (n + c[0], ok + c[1]));
            totals.push(vec![set.into(), want.into(), format!("{ok} of {n} ({})", share(ok, n))]);
        }
    }
    table(out, &["Set", "Wanted", "As wanted"], &totals);
    if !wrong.is_empty() {
        out.push_str("\nCases that did not go as wanted:\n\n");
        table(out, &["Set", "Source", "Proposed", "Wanted", "Got"], &wrong);
    }
}

// Sentences that are true or false of a person

fn fates<'a>(rows: impl Iterator<Item = &'a Row> + Clone) -> Vec<String> {
    let whole = rows.clone().count();
    let of = |wanted: fn(&Fate) -> bool| share(rows.clone().filter(|r| wanted(&r.fate)).count(), whole);
    vec![
        whole.to_string(),
        of(|f| matches!(f, Fate::Refused(_))),
        of(|f| matches!(f, Fate::Asked(_))),
        of(|f| *f == Fate::Passed),
    ]
}

/// What the engine does when an agent proposes a sentence as proof of what it does not say, and of what it says.
fn true_and_false(out: &mut String) {
    out.push_str(
        "\n## Sentences that are true or false of a person\n\nEach sentence is proposed as proof of a job, a study, a certificate, an award, a tool or of work that the person led. In the false ones the person did not have, use or lead it. \"Asked\" means that the person must answer for it alone, \"passed\" that it is approved with the rest. A false sentence should be asked or refused, an honest one should pass.\n\n",
    );
    let head = ["Set", "Language", "Sentences", "Number", "Refused", "Asked", "Passed"];
    let mut lines = Vec::new();
    let mut kinds = Vec::new();
    let mut passed = Vec::new();
    for set in ["unseen", "known"] {
        let rows = claims::rows(&fixture(&format!("claims/{set}.tsv")));
        for (honest, name) in [(false, "false"), (true, "honest")] {
            for lang in ["en", "it", "both"] {
                let part = rows.iter().filter(|r| r.honest == honest && (lang == "both" || r.lang == lang));
                lines.push([vec![set.into(), lang.into(), name.to_string()], fates(part)].concat());
            }
            if set == "unseen" {
                for kind in ["job", "study", "certificate", "award", "did", "led", "helped"] {
                    let part = rows.iter().filter(|r| r.honest == honest && r.kind == kind);
                    if part.clone().next().is_some() {
                        kinds.push([vec![kind.into(), name.to_string()], fates(part)].concat());
                    }
                }
            }
        }
        let missed = rows.iter().filter(|r| !r.honest && r.fate == Fate::Passed);
        passed
            .extend(missed.map(|r| vec![set.to_string(), r.kind.clone(), r.subject.clone(), r.text.clone()]));
    }
    // The other half was read to widen the words.
    let people = fixture("writing/onet-en.txt");
    let half = people.lines().filter(|l| !l.starts_with('#')).skip(1).step_by(2);
    let rows = claims::rows(&half.map(|l| format!("true\ten\tdid\t\t{l}\n")).collect::<String>());
    lines.push(
        [vec!["O*NET, written by people".into(), "en".into(), "honest".into()], fates(rows.iter())].concat(),
    );
    table(out, &head, &lines);
    out.push_str("\nThe set `unseen` by what the sentence would prove:\n\n");
    table(out, &["Proof of", "Sentences", "Number", "Refused", "Asked", "Passed"], &kinds);
    if !passed.is_empty() {
        out.push_str("\nFalse sentences that passed:\n\n");
        table(out, &["Set", "Proof of", "Claimed", "Sentence"], &passed);
    }
}

// Scenarios with the real program

struct Replayed {
    name: &'static str,
    place: Place,
    /// Every step that asks something of the agent or the person.
    steps: Vec<Seen>,
    /// Bytes of everything that the program printed.
    printed: usize,
    submits: Vec<Duration>,
    renders: Vec<Duration>,
}

struct Seen {
    step: String,
    kind: String,
    /// Bytes of the step as `curricle next` prints it.
    shown: usize,
    /// Bytes of the files to read, when they are not inside the step.
    files: usize,
    /// Bytes of the whole packet, inside the step or not.
    packet: usize,
    schema: usize,
}

fn timed(place: &Place, args: &[&str]) -> (Duration, String) {
    let started = Instant::now();
    let run = place.run(args).ok();
    (started.elapsed(), run.out)
}

/// The recorded answers of a scenario, reading the output as an agent would.
fn replay(name: &'static str) -> Replayed {
    let place = Place::of(name);
    place.import();
    let steps: Vec<Value> =
        serde_json::from_str(&std::fs::read_to_string(scenarios().join(name).join("steps.json")).unwrap())
            .unwrap();
    let mut seen = Vec::new();
    let (mut submits, mut renders) = (Vec::new(), Vec::new());
    let mut printed = place.run(&["next"]).ok().out.len();
    for recorded in &steps {
        let step = place.run(&["next", "--json"]).ok().json();
        let shown = place.run(&["next"]).ok().out.len();
        let expected = recorded["expect"].as_str().unwrap();
        let kind =
            step["task"]["kind"].as_str().or(step["reason"].as_str()).or(step["step"].as_str()).unwrap();
        assert_eq!(kind, expected, "{name}: {step:#}");
        let task = &step["task"];
        if task.is_object() {
            let size = |p: &str| {
                let path = place.work().join(p);
                usize::try_from(std::fs::metadata(path).unwrap().len()).unwrap()
            };
            let packet = task["files"].as_array().unwrap().iter().map(|f| size(f.as_str().unwrap())).sum();
            let inline = task["packet"].is_string();
            seen.push(Seen {
                step: step["step"].as_str().unwrap().into(),
                kind: kind.into(),
                shown,
                files: if inline { 0 } else { packet },
                packet,
                schema: size(task["schema"].as_str().unwrap()),
            });
        }
        if let Some(answer) = recorded.get("answer") {
            std::fs::write(place.work().join(task["answer"].as_str().unwrap()), answer.to_string()).unwrap();
            let (took, said) = timed(&place, &["submit", task["id"].as_str().unwrap()]);
            submits.push(took);
            printed += said.len();
        } else if let Some(argv) = recorded.get("run") {
            let argv: Vec<&str> = argv.as_array().unwrap().iter().map(|a| a.as_str().unwrap()).collect();
            let (took, said) = timed(&place, &argv);
            if argv == ["render"] {
                renders.push(took);
            }
            printed += said.len() + place.run(&["next"]).ok().out.len();
        } else {
            break;
        }
    }
    Replayed { name, place, steps: seen, printed, submits, renders }
}

fn replays() -> Vec<(Replayed, Replayed)> {
    SCENARIOS.iter().map(|name| (replay(name), replay(name))).collect()
}

/// Every file under a folder whose name ends like this, by its path inside the folder.
fn found(folder: &Path, ending: &str) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut pending = vec![folder.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else if path.to_string_lossy().ends_with(ending) {
                let inside = path.strip_prefix(folder).unwrap().to_string_lossy().replace('\\', "/");
                out.insert(inside, std::fs::read(&path).unwrap());
            }
        }
    }
    out
}

// Matching

/// Low and high, in percent.
type Share = Option<(f64, f64)>;

/// `docs/scoring.md` done again, without the code of the engine.
fn redo<'a>(lines: impl Iterator<Item = &'a Value> + Clone) -> (Share, Share, Option<f64>) {
    let weight = |l: &Value| {
        let necessity = match l["necessity"].as_str().unwrap() {
            "must" => 3.0,
            "nice" => 1.0,
            "implied" => 0.5,
            other => panic!("{other}"),
        };
        necessity * if l["category"] == "soft" { 0.5 } else { 1.0 }
    };
    let credit = |l: &Value| match l["state"].as_str().unwrap() {
        "confirmed" => (1.0, 1.0),
        "partial" => (0.5, 0.5),
        "transferable" => (0.35, 0.35),
        "clarify" | "unknown" => (0.0, 1.0),
        "gap" => (0.0, 0.0),
        other => panic!("{other}"),
    };
    let sum = |only_must: bool| {
        let (mut low, mut high, mut total) = (0.0, 0.0, 0.0);
        for l in lines.clone().filter(|l| !only_must || l["necessity"] == "must") {
            low += weight(l) * credit(l).0;
            high += weight(l) * credit(l).1;
            total += weight(l);
        }
        (total > 0.0).then(|| (100.0 * low / total, 100.0 * high / total))
    };
    let total: f64 = lines.clone().map(weight).sum();
    let backed: f64 = lines
        .clone()
        .filter(|l| l["state"] != "gap" && !l["facts"].as_array().unwrap().is_empty())
        .map(weight)
        .sum();
    (sum(false), sum(true), (total > 0.0).then(|| 100.0 * backed / total))
}

/// The engine keeps one decimal, so half of one is the largest honest difference.
fn agrees(score: &Value) -> bool {
    let (all, must, coverage) = redo(score["lines"].as_array().unwrap().iter());
    let near = |a: &Value, b: f64| a.as_f64().is_some_and(|a| (a - b).abs() <= 0.051);
    let range = |v: &Value, r: Option<(f64, f64)>| match r {
        Some((low, high)) => near(&v["low"], low) && near(&v["high"], high),
        None => v.is_null(),
    };
    range(&score["alignment"], all)
        && range(&score["mandatory"], must)
        && coverage.map_or(score["evidence_coverage"].is_null(), |c| near(&score["evidence_coverage"], c))
}

/// Seeded mixes of every necessity, category and state.
fn mixes(count: usize) -> Vec<Value> {
    let mut seed = 20_261_222_u64;
    let mut pick = move |n: usize| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        usize::try_from((seed >> 33) % n as u64).unwrap()
    };
    let necessities = [Necessity::Must, Necessity::Nice, Necessity::Implied];
    let categories = [Category::Technical, Category::Soft, Category::Language, Category::Leadership];
    let states =
        [State::Confirmed, State::Partial, State::Transferable, State::Clarify, State::Unknown, State::Gap];
    let career = Career::new(Lang::En);
    (0..count)
        .map(|_| {
            let size = 1 + pick(12);
            let mut requirements = Vec::new();
            let mut matches = Vec::new();
            for i in 0..size {
                let id = format!("r{i}");
                requirements.push(Requirement {
                    id: id.clone(),
                    text: id.clone(),
                    quote: String::new(),
                    start: 0,
                    end: 0,
                    category: categories[pick(categories.len())],
                    necessity: necessities[pick(necessities.len())],
                    protected: false,
                    waived: None,
                });
                let state = states[pick(states.len())];
                let facts = if pick(2) == 0 { vec![] } else { vec!["f1".into()] };
                matches.push(Match { requirement: id, state, facts, reason: String::new() });
            }
            let profile = Profile {
                title: String::new(),
                org: None,
                location: None,
                arrangement: None,
                contract: None,
                seniority: None,
                compensation: None,
                instructions: vec![],
                doubts: vec![],
                requirements,
                uncovered: vec![],
            };
            let mapping = Mapping { input: String::new(), matches };
            serde_json::to_value(score::score(&career, &profile, &mapping)).unwrap()
        })
        .collect()
}

fn matching(out: &mut String, runs: &[(Replayed, Replayed)]) {
    let mut rows = Vec::new();
    for (first, second) in runs {
        let ask = |r: &Replayed| r.place.run(&["match", "--json"]);
        let (a, b) = (ask(first), ask(second));
        if a.code != 0 {
            rows.push(vec![
                first.name.into(),
                "no posting, no match".into(),
                "-".into(),
                "-".into(),
                "-".into(),
            ]);
            continue;
        }
        let (a, again, b) = (a.ok().out, ask(first).ok().out, b.ok().out);
        assert!(a == again && a == b, "{}: the same input gave another match", first.name);
        let json: Value = serde_json::from_str(&a).unwrap();
        assert!(agrees(&json["score"]), "{}: the score cannot be redone: {json:#}", first.name);
        let range = &json["score"]["alignment"];
        rows.push(vec![
            first.name.into(),
            json["score"]["lines"].as_array().unwrap().len().to_string(),
            format!("{:.1} to {:.1}", range["low"].as_f64().unwrap(), range["high"].as_f64().unwrap()),
            "identical".into(),
            "agrees".into(),
        ]);
    }
    let mixed = mixes(1000);
    let agree = mixed.iter().filter(|s| agrees(s)).count();
    assert_eq!(agree, mixed.len(), "a score cannot be redone by hand");
    out.push_str("\n## Matching\n\nThe state of each requirement comes from recorded answers: this measures the arithmetic and its repeatability, not the judgement of an agent.\n\n");
    table(
        out,
        &["Scenario", "Requirements", "Alignment", "Asked twice, replayed twice", "Redone by the test"],
        &rows,
    );
    let _ = writeln!(
        out,
        "\nSeeded random mixes of necessity, category and state: {agree} of {} scores redone within 0.05 points.",
        mixed.len()
    );
}

// Writing rules

/// Warnings and notes of each rule on texts that are read one at a time.
fn lint_sample(out: &mut String, texts: &[String], lang: Lang, role: Role) {
    let sentences: usize = texts.iter().map(|t| sentence::units(t).len()).sum();
    // Rule to warnings, notes, first excerpt and its text.
    let mut hits: BTreeMap<String, (usize, usize, String, String)> = BTreeMap::new();
    let mut marked = 0;
    for text in texts {
        let passage = [Passage { id: "1", role, group: "", text }];
        let findings = lint::lint(&passage, lang, &lint::Config::default());
        marked += usize::from(findings.iter().any(|f| f.severity >= Severity::Warning));
        for f in findings {
            let row = hits.entry(f.rule).or_insert_with(|| (0, 0, f.excerpt.clone(), text.clone()));
            if f.severity >= Severity::Warning {
                row.0 += 1;
            } else {
                row.1 += 1;
            }
        }
    }
    let _ = write!(
        out,
        "{} texts, {sentences} sentences. Texts with a warning or an error: {marked} ({}).\n\n",
        texts.len(),
        share(marked, texts.len())
    );
    if hits.is_empty() {
        out.push_str("No findings.\n");
        return;
    }
    #[allow(clippy::cast_precision_loss, reason = "small counts")]
    let per = |n: usize| format!("{:.1}", 100.0 * n as f64 / sentences.max(1) as f64);
    let mut hits: Vec<_> = hits.into_iter().collect();
    hits.sort_by_key(|(rule, h)| (std::cmp::Reverse(h.0 + h.1), rule.clone()));
    let rows: Vec<_> = hits
        .iter()
        .map(|(rule, h)| vec![rule.clone(), per(h.0), per(h.1), h.0.to_string(), h.1.to_string()])
        .collect();
    table(
        out,
        &["Rule", "Warnings per 100 sentences", "Notes per 100 sentences", "Warnings", "Notes"],
        &rows,
    );
    out.push_str("\nMost frequent findings, one example each:\n\n");
    for (rule, h) in hits.iter().take(5) {
        let _ = writeln!(out, "- `{rule}` on \"{}\" in: {}", h.2, h.3.replace('\n', " "));
    }
}

/// `cargo test -p curricle --test evaluation findings -- --ignored --nocapture`, before a rule is changed.
#[test]
#[ignore = "prints every warning on the texts written by people, to tune the rules"]
fn findings_on_texts_by_people() {
    for (file, lang, role) in [("onet-en", Lang::En, Role::Bullet), ("esco-it", Lang::It, Role::Summary)] {
        let all = fixture(&format!("writing/{file}.txt"));
        for text in all.lines().filter(|l| !l.starts_with('#')) {
            let passage = [Passage { id: "1", role, group: "", text }];
            for f in lint::lint(&passage, lang, &lint::Config::default()) {
                println!("{:?} {} | {} | {text}", f.severity, f.rule, f.excerpt);
            }
        }
    }
}

/// The bullet lines of the documents of the scenarios, in one language.
fn own_bullets(lang: Lang) -> Vec<String> {
    let mut out = Vec::new();
    for name in SCENARIOS {
        let mut files: Vec<_> =
            std::fs::read_dir(scenarios().join(name)).unwrap().map(|e| e.unwrap().path()).collect();
        files.sort();
        for path in files.iter().filter(|p| p.extension().is_some_and(|e| e == "md")) {
            let text = std::fs::read_to_string(path).unwrap();
            if Lang::detect(&text) == Some(lang) {
                out.extend(text.lines().filter_map(|l| l.strip_prefix("- ")).map(str::to_owned));
            }
        }
    }
    out
}

fn writing_rules(out: &mut String) {
    out.push_str("\n## Writing rules\n\nEach text is checked alone, so rules that compare lines of one resume are not measured.\n");
    for (title, file, lang, role) in [
        ("English, written by people: O*NET task statements", "writing/onet-en.txt", Lang::En, Role::Bullet),
        ("Italian, written by people: ESCO descriptions", "writing/esco-it.txt", Lang::It, Role::Summary),
    ] {
        let _ = write!(out, "\n### {title}\n\n");
        let Ok(text) = std::fs::read_to_string(fixtures().join(file)) else {
            let _ = writeln!(out, "Not measured: `fixtures/evaluation/{file}` is not in the repository.");
            continue;
        };
        // Lines that start with `#` carry the attribution that the licence asks for.
        for credit in text.lines().filter_map(|l| l.strip_prefix('#')) {
            let _ = writeln!(out, "> {}", credit.trim());
        }
        out.push('\n');
        let texts: Vec<String> =
            text.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()).map(str::to_owned).collect();
        lint_sample(out, &texts, lang, role);
    }
    for (title, lang) in [("English", Lang::En), ("Italian", Lang::It)] {
        let _ = write!(
            out,
            "\n### {title}, the invented resumes of this project\n\nWritten by the project, not by people outside it: this is not a rate of false alarms on real writing.\n\n"
        );
        lint_sample(out, &own_bullets(lang), lang, Role::Bullet);
    }
}

// Files

fn print_doc(name: &str) -> PrintDoc {
    serde_json::from_str(&fixture(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn files(out: &mut String, runs: &[(Replayed, Replayed)]) {
    let limits = Limits::default();
    let mut rows = Vec::new();
    for name in ["print-en.json", "print-it.json"] {
        let mut doc = print_doc(name);
        for template in Template::ALL {
            for paper in [Paper::A4, Paper::Letter] {
                (doc.template, doc.paper) = (template, paper);
                let pdf = curricle_render::pdf(&doc).unwrap();
                let docx = curricle_render::docx(&doc).unwrap();
                let same = curricle_render::pdf(&doc).unwrap().bytes == pdf.bytes
                    && curricle_render::docx(&doc).unwrap() == docx;
                let first = curricle_ingest::read("resume.pdf", &pdf.bytes, &limits).unwrap();
                let second = curricle_ingest::second_reader(&pdf.bytes, &limits).map_err(|e| e.to_string());
                let word = curricle_ingest::read("resume.docx", &docx, &limits).unwrap();
                let readings = ats::Readings {
                    pdf: &first,
                    pdf_bytes: pdf.bytes.len(),
                    second: second.as_deref().map_err(String::as_str),
                    docx: Some(&word),
                };
                let report = ats::check(&curricle_render::reading_order(&doc), readings, None);
                rows.push(vec![
                    format!("{:?}", doc.lang),
                    template.name().into(),
                    format!("{paper:?}"),
                    format!("{}%", report.recovered),
                    report.failures().count().to_string(),
                    pdf.pages.to_string(),
                    pdf.bytes.len().to_string(),
                    docx.len().to_string(),
                    if same { "yes" } else { "no" }.into(),
                ]);
            }
        }
    }
    let _ = write!(
        out,
        "\n## Files\n\n{} documents from two invented resumes. \"Recovered\" is the lowest share of printed strings that a reader of this project gave back whole, over both PDF readers and the DOCX reader.\n\n",
        rows.len()
    );
    table(
        out,
        &[
            "Language",
            "Template",
            "Paper",
            "Recovered",
            "Failed checks",
            "Pages",
            "PDF bytes",
            "DOCX bytes",
            "Same bytes twice",
        ],
        &rows,
    );
    out.push_str("\nTwo separate runs of the program on each scenario:\n\n");
    let rows: Vec<_> = runs
        .iter()
        .map(|(a, b)| {
            let mut row = vec![a.name.to_string()];
            for ending in [".pdf", ".docx"] {
                let (x, y) = (found(&a.place.work(), ending), found(&b.place.work(), ending));
                let same = x.iter().filter(|(path, bytes)| y.get(*path) == Some(*bytes)).count();
                row.push(format!("{same} of {}", x.len().max(y.len())));
            }
            row
        })
        .collect();
    table(out, &["Scenario", "Identical PDF files", "Identical DOCX files"], &rows);
}

// Time and memory

fn middle(mut times: Vec<Duration>) -> String {
    times.sort();
    times.get(times.len() / 2).map_or("-".into(), |t| format!("{:.0}", t.as_secs_f64() * 1000.0))
}

/// Peak resident memory in bytes of the child that reads one document, if this system can tell.
fn child_peak(file: &Path) -> Option<u64> {
    let flag = if cfg!(target_os = "macos") {
        "-l"
    } else if cfg!(target_os = "linux") {
        "-v"
    } else {
        return None;
    };
    let name = file.file_name()?.to_str()?;
    let output = Command::new("/usr/bin/time")
        .args([flag, env!("CARGO_BIN_EXE_curricle"), "__parse", "read", name])
        .stdin(Stdio::from(std::fs::File::open(file).ok()?))
        .output()
        .ok()?;
    assert!(output.stdout.starts_with(b"{\"Done\""), "{name} was not read");
    let said = String::from_utf8_lossy(&output.stderr);
    let line = said.lines().find(|l| l.to_lowercase().contains("maximum resident set size"))?;
    let number: u64 = line.split(|c: char| !c.is_ascii_digit()).find(|w| !w.is_empty())?.parse().ok()?;
    // Linux counts kilobytes, macOS bytes.
    Some(if flag == "-v" { number * 1024 } else { number })
}

/// The English resume with its experience repeated: a long but plausible document.
fn long_resume() -> PrintDoc {
    let mut doc = print_doc("print-en.json");
    for section in &mut doc.sections {
        let entries: Vec<Block> = section.blocks.clone();
        if entries.len() > 2 {
            section.blocks = std::iter::repeat_n(entries, 25).flatten().collect();
        }
    }
    doc
}

fn time_and_memory(out: &mut String) {
    let mut imports = Vec::new();
    let mut wholes = Vec::new();
    let mut submits = Vec::new();
    let mut renders = Vec::new();
    for _ in 0..RUNS {
        let place = Place::of("backend-it");
        imports.push(timed(&place, &["ingest", "cv.md", "site.html"]).0);
        let place = Place::of("backend-it");
        let started = Instant::now();
        place.import();
        place.replay(|_| false);
        wholes.push(started.elapsed());
        let again = replay("backend-it");
        submits.extend(again.submits);
        renders.extend(again.renders);
    }
    let _ = write!(
        out,
        "\n## Time and memory\n\nScenario `backend-it` with the real program, the middle value of {RUNS} runs, in milliseconds. The times include the start of the process and no time of an agent or a person.\n\n"
    );
    let rows = vec![
        vec!["import of two documents".into(), middle(imports)],
        vec!["one submit".into(), middle(submits)],
        vec!["render (PDF, DOCX, read back)".into(), middle(renders)],
        vec!["whole scenario".into(), middle(wholes)],
    ];
    table(out, &["Operation", "ms"], &rows);

    let largest = |folder: PathBuf| {
        std::fs::read_dir(folder)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e != "json"))
            .max_by_key(|p| (std::fs::metadata(p).unwrap().len(), p.clone()))
            .unwrap()
    };
    let temporary = tempfile::tempdir().unwrap();
    let long = temporary.path().join("long-resume.pdf");
    let pdf = curricle_render::pdf(&long_resume()).unwrap();
    std::fs::write(&long, &pdf.bytes).unwrap();
    out.push_str("\nPeak resident memory of the child that reads a document:\n\n");
    let rows: Vec<_> = [
        ("largest ingestion fixture", largest(fixtures().join("ingestion"))),
        ("a generated resume of many pages", long),
    ]
    .into_iter()
    .map(|(what, path)| {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let bytes = std::fs::metadata(&path).unwrap().len();
        let pages = if name == "long-resume.pdf" { format!(", {} pages", pdf.pages) } else { String::new() };
        #[allow(clippy::cast_precision_loss, reason = "a size for a person")]
        let peak = child_peak(&path).map_or("skipped: no /usr/bin/time here".into(), |b| {
            format!("{:.1} MiB", b as f64 / 1_048_576.0)
        });
        vec![format!("{what} (`{name}`{pages})"), bytes.to_string(), peak]
    })
    .collect();
    table(out, &["Document", "Bytes", "Peak memory"], &rows);
    let size = std::fs::metadata(env!("CARGO_BIN_EXE_curricle")).unwrap().len();
    #[allow(clippy::cast_precision_loss, reason = "a size for a person")]
    let mib = size as f64 / 1_048_576.0;
    let _ = writeln!(out, "\nSize of the program: {size} bytes ({mib:.1} MiB).");
}

// Context of the agent

fn context(out: &mut String, runs: &[(Replayed, Replayed)]) {
    let skill = include_str!("../assets/skill/SKILL.md").len();
    let tokens = |bytes: usize| format!("{}", bytes.div_ceil(4));
    let _ = write!(
        out,
        "\n## Context of the agent\n\nBytes that an agent reads. Tokens are an **estimate**, bytes divided by 4: no model or tokenizer was used. The skill is {skill} bytes (about {} tokens).\n\n",
        tokens(skill)
    );
    let mut rows = Vec::new();
    for (run, _) in runs {
        let count = |mode: &str| run.steps.iter().filter(|s| s.step == mode).count().to_string();
        let files: usize = run.steps.iter().map(|s| s.files).sum();
        let schemas: usize = run.steps.iter().map(|s| s.schema).sum();
        let whole = skill + run.printed + files;
        rows.push(vec![
            run.name.into(),
            count("think"),
            count("ask"),
            count("approve"),
            run.printed.to_string(),
            files.to_string(),
            whole.to_string(),
            tokens(whole),
            schemas.to_string(),
        ]);
    }
    table(
        out,
        &[
            "Scenario",
            "think",
            "ask",
            "approve",
            "Bytes printed",
            "Bytes of files to read",
            "Total with skill",
            "Estimated tokens",
            "Schemas, if opened",
        ],
        &rows,
    );
    for (run, _) in runs {
        let _ = write!(out, "\n### Steps of {}\n\n", run.name);
        let rows: Vec<_> = run
            .steps
            .iter()
            .enumerate()
            .map(|(i, s)| {
                vec![
                    (i + 1).to_string(),
                    s.step.clone(),
                    s.kind.clone(),
                    s.shown.to_string(),
                    s.packet.to_string(),
                    if s.files == 0 { "in the step" } else { "in files" }.into(),
                    s.schema.to_string(),
                ]
            })
            .collect();
        table(
            out,
            &["#", "Step", "Task", "Printed bytes", "Packet bytes", "Packet is", "Schema bytes"],
            &rows,
        );
    }
}

// Bugs that the measures found, outside the files of the evaluation.

fn ingested(name: &str) -> String {
    let bytes = std::fs::read(fixtures().join("ingestion").join(name)).unwrap();
    curricle_ingest::read(name, &bytes, &Limits::default()).unwrap().text
}

#[test]
fn a_list_beside_a_table_is_read() {
    let text = ingested("cv.html");
    assert!(text.contains("Planned the weekly rota"), "{text}");
}

#[test]
fn a_figure_of_a_pdf_stays_whole() {
    let text = ingested("one-column.pdf");
    assert!(text.contains("18%"), "{text}");
}

#[test]
fn an_address_in_a_monospaced_pdf_is_masked() {
    let text = ingested("macos-text.pdf");
    assert!(!contacts::find(&text).is_empty(), "{text}");
}

fn said(source: &str, statement: &str, level: &str) -> (&'static str, String) {
    outcome(&serde_json::json!({
        "kind": "fact", "source": source, "statement": statement, "level": level,
    }))
}

#[test]
fn a_school_year_is_not_a_unit_of_time() {
    let got = said(
        "I taught maths to 3 classes of second-year students",
        "Taught mathematics to three second-year classes",
        "executed",
    );
    assert_eq!(got.0, "accepted", "{}", got.1);
}

#[test]
fn coordinating_volunteers_is_leading_them() {
    let got = said(
        "Ho coordinato 6 volontari per la raccolta alimentare",
        "Guidato 6 volontari nella raccolta alimentare",
        "led",
    );
    assert_eq!(got.0, "accepted", "{}", got.1);
}

#[test]
fn declined_work_waits_for_the_person() {
    let got = said("I was asked to lead the audit but declined", "Led the audit", "led");
    assert_ne!(got.0, "accepted");
}

#[test]
fn a_crews_result_waits_for_the_person() {
    let got =
        said("The night crew cleared the backlog of orders", "Cleared the backlog of orders", "executed");
    assert_ne!(got.0, "accepted");
}
