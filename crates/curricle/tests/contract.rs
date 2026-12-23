//! The command contract of `docs/cli-contract.md`, tried with the real program.
#![allow(clippy::unwrap_used, clippy::panic, reason = "test code")]

mod common;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use common::{Place, Run, finish, scenario};
use serde_json::{Value, json};

fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn document(name: &str) -> String {
    fs::read_to_string(repository().join(name)).unwrap()
}

/// A workspace with the two documents of the scenario, replayed up to the first step named `stop`.
fn stopped_at(stop: &str) -> Place {
    let place = Place::started();
    place.run(&["ingest", "cv.md", "site.html"]).ok();
    place.replay(|expected| expected == stop);
    place
}

/// A copy of one finished scenario. Replaying it once is enough, and it is kept in memory because a static
/// folder would never be removed.
fn finished() -> Place {
    static DONE: OnceLock<Vec<(PathBuf, Vec<u8>)>> = OnceLock::new();
    let files = DONE.get_or_init(|| {
        let done = stopped_at("nothing");
        let mut files = Vec::new();
        read_tree(&done.work(), &done.work(), &mut files);
        files
    });
    let place = Place::new();
    for (name, bytes) in files {
        let path = place.work().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
    place
}

fn read_tree(root: &Path, folder: &Path, out: &mut Vec<(PathBuf, Vec<u8>)>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            read_tree(root, &path, out);
        } else {
            out.push((path.strip_prefix(root).unwrap().to_path_buf(), fs::read(path).unwrap()));
        }
    }
}

/// Every file of the workspace with its bytes, without the lock.
fn state(place: &Place) -> Vec<(PathBuf, Vec<u8>)> {
    fn walk(folder: &Path, out: &mut Vec<(PathBuf, Vec<u8>)>) {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.file_name().unwrap() != "lock" {
                out.push((path.clone(), fs::read(path).unwrap()));
            }
        }
    }
    let mut out = Vec::new();
    walk(&place.work().join(".career"), &mut out);
    out.sort();
    out
}

fn recorded(expect: &str) -> Value {
    let steps: Vec<Value> =
        serde_json::from_str(&fs::read_to_string(scenario().join("steps.json")).unwrap()).unwrap();
    steps.into_iter().find(|s| s["expect"] == expect).unwrap()["answer"].clone()
}

fn open_task(place: &Place) -> String {
    place.run(&["next", "--json"]).ok().json()["task"]["id"].as_str().unwrap().to_string()
}

fn submit_bytes(place: &Place, task: &str, bytes: &[u8]) -> Run {
    fs::write(place.work().join("given.json"), bytes).unwrap();
    place.run(&["submit", task, "--file", "given.json", "--json"])
}

fn code_of(run: &Run) -> String {
    run.json()["error"]["code"].as_str().unwrap_or_default().to_string()
}

fn issue_codes(run: &Run) -> Vec<String> {
    let issues = run.json()["error"]["issues"].clone();
    issues.as_array().unwrap().iter().map(|i| i["code"].as_str().unwrap().to_string()).collect()
}

// --- the list of commands -------------------------------------------------------------------------------

/// The names of the commands below `path`, from the help of the program.
fn subcommands(place: &Place, path: &[String]) -> Vec<String> {
    let mut args = vec!["help"];
    args.extend(path.iter().map(String::as_str));
    let help = place.run(&args).ok().out;
    let Some((_, list)) = help.split_once("\nCommands:\n") else { return Vec::new() };
    list.lines()
        .take_while(|l| !l.is_empty())
        .filter(|l| l.starts_with("  ") && !l.starts_with("   "))
        .filter_map(|l| l.split_whitespace().next())
        .filter(|name| *name != "help")
        .map(str::to_string)
        .collect()
}

/// The first column of the command table.
fn documented() -> Vec<String> {
    let contract = document("docs/cli-contract.md");
    let table = contract.split("## Commands").nth(1).unwrap().split("## ").next().unwrap();
    let mut commands = Vec::new();
    for row in table.lines().filter(|l| l.starts_with("| `curricle")) {
        // `\|` is a bar inside a cell.
        let row = row.replace("\\|", "/");
        let cells: Vec<&str> = row.split('|').collect();
        for quoted in cells[1].split('`').skip(1).step_by(2) {
            let words =
                quoted.split_whitespace().skip(1).take_while(|w| w.chars().all(|c| c.is_ascii_lowercase()));
            commands.push(words.collect::<Vec<_>>().join(" "));
        }
        if let Some((_, aliases)) = cells[2].split_once("Alias") {
            commands.extend(aliases.split('.').next().unwrap().split('`').skip(1).step_by(2).map(Into::into));
        }
    }
    commands
}

#[test]
fn the_documented_commands_and_those_of_the_program_are_the_same() {
    let place = Place::new();
    let documented = documented();
    assert!(documented.len() > 45, "{documented:?}");
    for command in &documented {
        let mut args: Vec<&str> = command.split(' ').collect();
        args.push("--help");
        let run = place.run(&args);
        assert_eq!(run.code, 0, "documented and not in the program: {command}\n{}", run.err);
    }
    let contract = document("docs/cli-contract.md");
    let mut queue: Vec<Vec<String>> = subcommands(&place, &[]).into_iter().map(|c| vec![c]).collect();
    let mut seen = 0;
    while let Some(path) = queue.pop() {
        let below = subcommands(&place, &path);
        if !below.is_empty() {
            queue.extend(below.into_iter().map(|c| [path.clone(), vec![c]].concat()));
            continue;
        }
        seen += 1;
        let name = path.join(" ");
        assert!(documented.contains(&name), "not in the contract: curricle {name}");
        let mut args: Vec<&str> = path.iter().map(String::as_str).collect();
        args.push("--help");
        let help = place.run(&args).ok().out;
        // Lines that declare an option start with a dash; descriptions may mention other ones.
        for line in help.lines().map(str::trim_start).filter(|l| l.starts_with('-')) {
            let Some(long) = line.split_whitespace().find(|w| w.starts_with("--")) else { continue };
            let long = long.trim_end_matches(',');
            assert!(long == "--help" || contract.contains(long), "{name}: {long} is not in the contract");
        }
    }
    assert!(seen > 45, "{seen}");
}

fn sources(folder: &Path, out: &mut String) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            *out += &fs::read_to_string(path).unwrap();
        }
    }
}

#[test]
fn the_error_codes_of_the_document_and_of_the_source_agree() {
    let contract = document("docs/cli-contract.md");
    let section = contract.split("## Error codes").nth(1).unwrap();
    let named: BTreeSet<&str> = section.split('`').skip(1).step_by(2).collect();
    assert!(named.len() > 40, "{named:?}");
    let mut all = String::new();
    sources(&repository().join("crates"), &mut all);
    for code in &named {
        assert!(all.contains(&format!("\"{code}\"")), "{code} is documented and nowhere in the source");
    }
    // And the other way: the codes that the command line gives by itself are written down.
    let mut own = String::new();
    sources(&repository().join("crates/curricle/src"), &mut own);
    let mut given = BTreeSet::new();
    for opening in ["Failure::new(", "Failure::issues(", "Failure::after_report(", "broken(", "refuse("] {
        for after in own.split(opening).skip(1) {
            // The code is the first literal among the first two arguments.
            let head: String = after.split(',').take(2).collect::<Vec<_>>().join(",");
            if let Some(code) = head.split('"').nth(1)
                && !code.is_empty()
                && code.chars().all(|c| c.is_ascii_lowercase() || "._-".contains(c))
            {
                given.insert(code.to_string());
            }
        }
    }
    assert!(given.len() > 30, "{given:?}");
    // The reader's `network` is renamed `network_blocked` before it is shown.
    given.remove("network");
    let missing: Vec<_> = given.iter().filter(|c| !named.contains(c.as_str())).collect();
    assert!(missing.is_empty(), "not in the contract: {missing:?}");
}

// --- exit codes and streams -----------------------------------------------------------------------------

#[test]
fn every_exit_code_has_a_real_case() {
    let empty = Place::new();
    empty.run(&["status", "--json"]).fails(7, "no_workspace");
    empty.run(&["ingest", "missing.pdf", "--dry-run", "--json"]).fails(8, "file_unreadable");
    empty.run(&["ingest", "https://127.0.0.1/cv", "--dry-run", "--json"]).fails(8, "blocked_address");
    empty.run(&["frobnicate"]).fails(2, "frobnicate");
    assert_eq!(code_of(&empty.run(&["frobnicate", "--json"]).fails(2, "usage")), "usage");
    empty.write("bad.md", "# CV\n\n- As an AI, I cannot say what I did.\n");
    empty.run(&["lint", "bad.md", "--json"]).fails(6, "\"error\"");
    fs::write(empty.work().join(".career"), "a file where the folder should be").unwrap();
    empty.run(&["init", "--json"]).fails(1, "\"io\"");

    let place = stopped_at("extract");
    let task = open_task(&place);
    submit_bytes(&place, &task, b"{}").ok();

    let place = stopped_at("extract");
    let task = open_task(&place);
    submit_bytes(&place, &task, br#"{"surprise":1}"#).fails(3, "answer_refused");
    submit_bytes(&place, "t999", b"{}").fails(4, "stale_task");
    place.run(&["approve", "--json"]).fails(5, "terminal_needed");
}

/// stdout holds one JSON document (one per line for `history`), and stderr stays empty with `--quiet`.
fn one_document(place: &Place, args: &[&str]) {
    let mut all = args.to_vec();
    all.extend(["--json", "--quiet"]);
    let run = place.run(&all);
    assert_eq!(run.err, "", "{args:?}");
    if args == ["history"] && run.code == 0 {
        for line in run.out.lines() {
            serde_json::from_str::<Value>(line).unwrap_or_else(|e| panic!("{args:?}: {e}: {line}"));
        }
        return;
    }
    let value: Value = serde_json::from_str(&run.out)
        .unwrap_or_else(|e| panic!("{args:?} ({}): {e}: {}", run.code, run.out));
    assert!(!value.is_null(), "{args:?} says nothing");
    // Failures are an error object, except the reports of exit 6.
    if run.code != 0 && run.code != 6 {
        assert!(value["error"]["code"].is_string(), "{args:?}: {value}");
    }
}

const EVERY: &[&[&str]] = &[
    &["next"],
    &["next", "--protocol", "9"],
    &["submit", "t1"],
    &["task", "show"],
    &["task", "retry"],
    &["approve"],
    &["ingest", "cv.md"],
    &["ingest", "cv.md", "--dry-run"],
    &["ingest", "--done"],
    &["normalize", "cv.md"],
    &["extract", "s1"],
    &["discover"],
    &["profile"],
    &["evidence"],
    &["evidence", "f3"],
    &["evidence", "e1"],
    &["evidence", "zz"],
    &["identity", "add", "email", "altra@example.com"],
    &["identity", "add", "email"],
    &["interview"],
    &["voice"],
    &["voice", "--again"],
    &["config"],
    &["config", "--disable", "no-such-rule"],
    &["job", "add", "posting.txt"],
    &["job", "general"],
    &["job", "list"],
    &["job", "use", "a1"],
    &["analyze"],
    &["match"],
    &["match", "--again"],
    &["gaps"],
    &["compose"],
    &["compose", "--variant", "nothing"],
    &["tailor", "--again"],
    &["refine", "shorter"],
    &["humanize"],
    &["optimize"],
    &["lint"],
    &["lint", "cv.md"],
    &["critique"],
    &["challenge"],
    &["layout"],
    &["render"],
    &["render", "--preview", "--template", "classic"],
    &["ats"],
    &["ats", "cv.md"],
    &["compare"],
    &["validate"],
    &["audit"],
    &["export"],
    &["apply", "--dry-run"],
    &["status"],
    &["history"],
    &["forget", "s1"],
    &["forget", "s1", "--dry-run"],
    &["forget", "s1", "--yes"],
    &["backup", "../copy"],
    &["restore", "../copy"],
    &["delete"],
    &["delete", "--dry-run"],
    &["delete", "--yes"],
    &["install", "--dry-run"],
    &["update", "--dry-run"],
    &["uninstall", "--dry-run"],
    &["doctor"],
    &["schema"],
    &["schema", "step"],
    &["schema", "nothing"],
    &["capabilities"],
    &["completions", "bash"],
    &["init", "nowhere"],
    &["no-such-command"],
    &["submit"],
];

#[test]
fn json_output_is_one_document_without_a_workspace() {
    let place = Place::new();
    for args in EVERY {
        one_document(&place, args);
    }
}

#[test]
fn json_output_is_one_document_in_a_new_workspace() {
    let place = Place::started();
    for args in EVERY {
        one_document(&place, args);
    }
}

#[test]
fn json_output_is_one_document_after_the_whole_work() {
    for args in EVERY {
        one_document(&finished(), args);
    }
    // An export that is refused has no report to print, so it must print the error.
    let place = stopped_at("confirm-final");
    let run = place.run(&["export", "--json"]).fails(6, "audit_failed");
    assert_eq!(code_of(&run), "audit_failed");
}

#[test]
fn notes_go_to_stderr_and_quiet_silences_them() {
    let place = Place::new();
    place.write("odd.md", "# Note\n\nUn testo\u{200B} con caratteri nascosti\u{202E}.\n");
    let loud = place.run(&["normalize", "odd.md"]).ok();
    assert!(loud.err.contains("invisible") && !loud.out.contains("invisible"), "{}", loud.err);
    assert_eq!(place.run(&["normalize", "odd.md", "--quiet"]).ok().err, "");
    let timed = place.run(&["normalize", "odd.md", "--verbose"]).ok();
    assert!(timed.err.contains(" ms"), "{}", timed.err);
}

// --- next and submit ------------------------------------------------------------------------------------

#[test]
fn next_is_idempotent() {
    for stop in ["extract", "confirm-facts", "need_job", "confirm-draft", "nothing"] {
        let place = if stop == "nothing" { finished() } else { stopped_at(stop) };
        let before = state(&place);
        let first = place.run(&["next", "--json"]).ok().out;
        let second = place.run(&["next", "--json"]).ok().out;
        place.run(&["task", "show"]).ok();
        assert_eq!(first, second, "{stop}");
        assert!(state(&place) == before, "{stop}: next changed the workspace");
    }
}

#[test]
fn answers_that_cannot_be_read_are_refused_and_do_not_count() {
    let place = stopped_at("extract");
    let task = open_task(&place);
    let good = recorded("extract").to_string();
    let utf16: Vec<u8> = good.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let marked = [&[0xFF, 0xFE][..], &utf16].concat();
    let lost = good.replacen("Milano", "Mil\u{FFFD}no", 1);
    let large = format!("{good}{}", " ".repeat(1 << 20));
    for (bytes, why) in [
        (&marked[..], "UTF-16"),
        (&utf16[..], "UTF-16"),
        (&[b'{', 0xE8, b'}'][..], "not UTF-8"),
        (lost.as_bytes(), "U+FFFD"),
        (large.as_bytes(), "larger than 1 MB"),
    ] {
        submit_bytes(&place, &task, bytes).fails(3, why);
    }
    place.run(&["submit", &task, "--file", "no-such.json"]).fails(3, "answer_unreadable");
    place.run(&["submit", &task, "--file", "."]).fails(3, "not a file");
    #[cfg(unix)]
    place.run(&["submit", &task, "--file", "/dev/zero"]).fails(3, "not a file");
    // Nothing in the task folder yet.
    place.run(&["submit", &task]).fails(3, "answer_unreadable");
    let step = place.run(&["next", "--json"]).ok().json();
    assert_eq!(step["task"]["attempt"], 1);
    // A byte order mark is accepted, and the file may be anywhere.
    submit_bytes(&place, &task, format!("\u{FEFF}{good}").as_bytes()).ok();
    submit_bytes(&place, &task, good.as_bytes()).fails(4, "duplicate_submit");
    submit_bytes(&place, "t999", good.as_bytes()).fails(4, "stale_task");
    submit_bytes(&place, "s1", good.as_bytes()).fails(4, "stale_task");
}

#[test]
fn three_refusals_block_until_the_person_agrees() {
    let place = stopped_at("extract");
    let task = open_task(&place);
    // Mistakes of shape are told one at a time, so the first six are free.
    for bytes in [&b""[..], br#"{"surprise":1}"#, br#"{"facts":"many"}"#].iter().cycle().take(6) {
        let run = submit_bytes(&place, &task, bytes).fails(3, "answer_refused");
        assert_eq!(issue_codes(&run), ["schema_invalid"], "{}", run.out);
    }
    let step = place.run(&["next", "--json"]).ok().json();
    assert_eq!(step["task"]["attempt"], 1);
    for _ in 0..3 {
        submit_bytes(&place, &task, br#"{"surprise":1}"#).fails(3, "answer_refused");
    }
    let step = place.run(&["next", "--json"]).ok().json();
    assert_eq!((&step["step"], &step["reason"]), (&json!("blocked"), &json!("attempts_exhausted")));
    let good = recorded("extract").to_string();
    submit_bytes(&place, &task, good.as_bytes()).fails(5, "attempts_exhausted");
    let step = place.run(&["task", "retry", "--json"]).ok().json();
    assert_eq!(step["task"]["attempt"], 1);
    assert_eq!(step["task"]["id"], task.as_str());
    submit_bytes(&place, &task, good.as_bytes()).ok();
}

#[test]
fn a_task_of_an_older_state_is_refused() {
    let place = stopped_at("confirm-identity");
    let task = open_task(&place);
    place.run(&["identity", "add", "email", "nuova@example.com"]).ok();
    let before = state(&place);
    let run = submit_bytes(&place, &task, recorded("confirm-identity").to_string().as_bytes());
    let run = run.fails(4, "stale_task");
    assert_eq!(code_of(&run), "stale_task");
    assert!(state(&place) == before, "a stale answer changed the state");
}

#[test]
fn another_protocol_version_is_refused() {
    let place = Place::started();
    place.run(&["next", "--protocol", "1"]).ok();
    place.run(&["next", "--protocol", "2"]).fails(3, "protocol_version_mismatch");
}

/// The code of the refusal, and what is done to a good fact to get it.
type Refusal = (&'static str, fn(&mut Value));

#[test]
fn the_common_refusal_codes_are_produced() {
    let place = stopped_at("extract");
    let task = open_task(&place);
    // The third fact of the first answer: maintained APIs, at the level `executed`.
    let cases: [Refusal; 7] = [
        ("quote_not_found", |f| f["quote"] = json!("Ho pilotato un razzo")),
        ("number_not_in_quote", |f| f["statement"] = json!("Mantiene le API usate da 99 aziende clienti")),
        ("name_not_in_quote", |f| f["statement"] = json!("Mantiene le API di Contoso")),
        ("tech_not_in_quote", |f| f["tech"] = json!(["Rust"])),
        ("level_too_high", |f| f["level"] = json!("led")),
        ("statement_above_level", |f| {
            f["statement"] = json!("Ha guidato lo sviluppo delle API");
        }),
        ("polarity_unsupported", |f| f["polarity"] = json!("negated")),
    ];
    for (code, change) in cases {
        let mut answer = recorded("extract");
        change(&mut answer["facts"][2]);
        let run = submit_bytes(&place, &task, answer.to_string().as_bytes()).fails(3, "answer_refused");
        assert!(issue_codes(&run).iter().any(|c| c == code), "{code}: {}", run.out);
        place.run(&["task", "retry"]).ok();
    }
    // A long list is cut, and the message says so.
    let mut answer = recorded("extract");
    let mut wrong = answer["facts"][2].clone();
    wrong["quote"] = json!("Ho pilotato un razzo");
    answer["facts"] = json!(vec![wrong; 25]);
    let run = submit_bytes(&place, &task, answer.to_string().as_bytes()).fails(3, "answer_refused");
    let listed = issue_codes(&run).len();
    assert_eq!(listed, 20);
    let message = run.json()["error"]["message"].to_string();
    assert!(
        message.contains("The first 20 places are listed, ") && message.contains(" more are not"),
        "{message}"
    );
    let place = stopped_at("confirm-facts");
    let task = open_task(&place);
    for (code, answer) in [
        ("reply_missing", json!({ "reply": " ", "approve_rest": true })),
        ("needs_own_decision", json!({ "reply": "sì", "approve_rest": true })),
        ("decision_missing", json!({ "reply": "sì" })),
    ] {
        let run = submit_bytes(&place, &task, answer.to_string().as_bytes()).fails(3, "answer_refused");
        assert!(issue_codes(&run).iter().any(|c| c == code), "{code}: {}", run.out);
        place.run(&["task", "retry"]).ok();
    }
}

// --- schemas --------------------------------------------------------------------------------------------

/// The part of JSON Schema that the engine prints. An unknown keyword stops the test, so that nothing is
/// taken as checked when it was not.
fn validate(root: &Value, schema: &Value, value: &Value, path: &str) -> Result<(), String> {
    let Some(schema) = schema.as_object() else {
        return if schema == &json!(true) { Ok(()) } else { Err(format!("{path}: not allowed")) };
    };
    let fail = |why: String| Err(format!("{path}: {why}"));
    let is = |name: &str| match name {
        "object" => value.is_object(),
        "array" => value.is_array(),
        "string" => value.is_string(),
        "boolean" => value.is_boolean(),
        "null" => value.is_null(),
        "integer" => value.is_i64() || value.is_u64(),
        "number" => value.is_number(),
        other => panic!("unknown type {other}"),
    };
    for (key, rule) in schema {
        match key.as_str() {
            "$schema" | "$defs" | "title" | "description" | "default" | "format" => {}
            // The only pattern: a year, or a year and a month.
            "pattern" => {
                assert_eq!(rule, "^(19|20)[0-9]{2}(-(0[1-9]|1[0-2]))?$");
                if let Some(text) = value.as_str()
                    && !is_year_month(text)
                {
                    return fail(format!("{text} is not a date"));
                }
            }
            "$ref" => {
                let pointer = rule.as_str().unwrap().trim_start_matches('#');
                validate(root, root.pointer(pointer).unwrap(), value, path)?;
            }
            "type" => {
                let allowed = rule.as_array().cloned().unwrap_or_else(|| vec![rule.clone()]);
                if !allowed.iter().any(|t| is(t.as_str().unwrap())) {
                    return fail(format!("is not {rule}"));
                }
            }
            "enum" if !rule.as_array().unwrap().contains(value) => return fail(format!("not in {rule}")),
            "const" if rule != value => return fail(format!("is not {rule}")),
            "enum" | "const" => {}
            "minimum" | "maximum" => {
                if let Some(n) = value.as_f64() {
                    let limit = rule.as_f64().unwrap();
                    if (key == "minimum" && n < limit) || (key == "maximum" && n > limit) {
                        return fail(format!("outside {limit}"));
                    }
                }
            }
            "required" => {
                for name in rule.as_array().unwrap() {
                    if value.is_object() && value.get(name.as_str().unwrap()).is_none() {
                        return fail(format!("{name} is missing"));
                    }
                }
            }
            "properties" => {
                for (name, inner) in rule.as_object().unwrap() {
                    if let Some(v) = value.get(name) {
                        validate(root, inner, v, &format!("{path}.{name}"))?;
                    }
                }
            }
            "additionalProperties" => {
                for (name, v) in value.as_object().into_iter().flatten() {
                    if !schema.get("properties").is_some_and(|p| p.get(name).is_some()) {
                        validate(root, rule, v, &format!("{path}.{name}"))?;
                    }
                }
            }
            "items" => {
                for (i, v) in value.as_array().into_iter().flatten().enumerate() {
                    validate(root, rule, v, &format!("{path}[{i}]"))?;
                }
            }
            "anyOf" | "oneOf" => {
                let fits = rule.as_array().unwrap().iter();
                let fits = fits.filter(|s| validate(root, s, value, path).is_ok()).count();
                if fits == 0 || (key == "oneOf" && fits > 1) {
                    return fail(format!("fits {fits} of {key}"));
                }
            }
            "allOf" => {
                for inner in rule.as_array().unwrap() {
                    validate(root, inner, value, path)?;
                }
            }
            other => panic!("the validator does not know {other}"),
        }
    }
    Ok(())
}

fn is_year_month(text: &str) -> bool {
    let (year, month) = text.split_once('-').map_or((text, None), |(y, m)| (y, Some(m)));
    year.len() == 4
        && (year.starts_with("19") || year.starts_with("20"))
        && year.bytes().all(|b| b.is_ascii_digit())
        && month.is_none_or(|m| m.len() == 2 && m.parse().is_ok_and(|m: u8| (1..=12).contains(&m)))
}

#[test]
fn every_recorded_answer_fits_its_schema() {
    let place = Place::new();
    let mut checked = 0;
    for folder in fs::read_dir(repository().join("fixtures/scenarios")).unwrap() {
        let steps = fs::read_to_string(folder.unwrap().path().join("steps.json")).unwrap();
        for step in serde_json::from_str::<Vec<Value>>(&steps).unwrap() {
            let Some(answer) = step.get("answer") else { continue };
            let kind = step["expect"].as_str().unwrap();
            let schema = place.run(&["schema", kind, "--json"]).ok().json();
            validate(&schema, &schema, answer, kind).unwrap();
            // The validator is not lax: a field that nobody asked for is found.
            let mut extra = answer.clone();
            extra["surprise"] = json!(1);
            assert!(validate(&schema, &schema, &extra, kind).is_err(), "{kind}");
            checked += 1;
        }
    }
    assert!(checked >= 30, "{checked}");
}

#[test]
fn the_published_schemas_are_current() {
    let place = Place::new();
    let names = place.run(&["schema"]).ok().out;
    let folder = repository().join("docs/schemas");
    for name in names.lines() {
        let printed = place.run(&["schema", name, "--json"]).ok().json();
        let published = fs::read_to_string(folder.join(format!("{name}.json"))).unwrap();
        assert_eq!(serde_json::from_str::<Value>(&published).unwrap(), printed, "{name}");
    }
    assert_eq!(fs::read_dir(folder).unwrap().count(), names.lines().count());
}

// --- strict mode and the terminal -----------------------------------------------------------------------

#[test]
fn strict_mode_refuses_approvals_that_come_through_submit() {
    for stop in ["confirm-facts", "confirm-identity", "confirm-draft", "confirm-final"] {
        let place = stopped_at(stop);
        let task = open_task(&place);
        place.run(&["config", "--strict", "true"]).ok();
        let before = state(&place);
        let run = submit_bytes(&place, &task, recorded(stop).to_string().as_bytes());
        run.fails(5, "approve_in_terminal");
        assert!(state(&place) == before, "{stop}: the state changed");
        let step = place.run(&["next", "--json"]).ok().json();
        assert_eq!((&step["step"], &step["reason"]), (&json!("wait"), &json!("approve_in_terminal")));
        place.run(&["approve"]).fails(5, "terminal_needed");
        place.run(&["config", "--strict", "false"]).fails(5, "terminal_needed");
    }
}

/// `script` gives the program a terminal. The answers are typed ahead.
#[cfg(unix)]
fn in_terminal(place: &Place, args: &[&str], typed: &str) -> Option<Run> {
    use std::io::Write as _;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    if !Path::new("/usr/bin/script").is_file() {
        return None;
    }
    let program = place.command();
    let binary = program.get_program().to_str().unwrap().to_string();
    let mut script = Command::new("/usr/bin/script");
    if cfg!(target_os = "linux") {
        script.args(["-qec", &format!("{binary} {}", args.join(" ")), "/dev/null"]);
    } else {
        script.args(["-q", "/dev/null", &binary]).args(args);
    }
    for (name, value) in program.get_envs() {
        match value {
            Some(value) => script.env(name, value),
            None => script.env_remove(name),
        };
    }
    script.current_dir(place.work()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = script.spawn().unwrap();
    // Kept open until the program ends: its end would reach the program as the end of its input.
    let mut keyboard = child.stdin.take().unwrap();
    keyboard.write_all(typed.as_bytes()).unwrap();
    let started = Instant::now();
    while child.try_wait().unwrap().is_none() {
        if started.elapsed() > Duration::from_secs(20) {
            child.kill().unwrap();
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Some(finish(child.wait_with_output().unwrap()))
}

#[cfg(unix)]
#[test]
fn the_person_approves_in_a_terminal() {
    let place = stopped_at("confirm-voice");
    place.run(&["config", "--strict", "true"]).ok();
    // `--quiet` must not hide what is being approved.
    let Some(run) = in_terminal(&place, &["approve", "--quiet"], "y\n") else { return };
    let run = run.ok();
    assert!(run.out.contains("Va subito al punto"), "{}", run.out);
    assert!(run.out.contains("voice approved"), "{}", run.out);
    let career: Value = serde_json::from_str(&place.read(".career/career.json")).unwrap();
    assert_eq!(career["career"]["voice"]["decision"]["approval"]["channel"], "terminal");
}

// --- the rest of the commands ---------------------------------------------------------------------------

#[test]
fn the_clock_can_be_fixed() {
    let place = Place::started();
    let events = place.run(&["history", "--json"]).ok().json();
    assert_eq!(events["at"], "2026-12-22T10:00:00Z");
    let mut command = place.command();
    command.env("SOURCE_DATE_EPOCH", "not a number").args(["ingest", "cv.md"]);
    finish(command.output().unwrap()).ok();
    let history = place.run(&["history"]).ok().out;
    assert!(history.lines().count() == 2 && history.contains("ingest s1"), "{history}");
}

#[test]
fn completions_for_each_shell_and_capabilities() {
    let place = Place::new();
    for shell in ["bash", "zsh", "fish", "elvish", "powershell"] {
        let text = place.run(&["completions", shell]).ok().out;
        assert!(text.contains("curricle") && text.contains("export"), "{shell}");
        let value = place.run(&["completions", shell, "--json"]).ok().json();
        assert_eq!(value["shell"], shell);
        assert!(value["script"].as_str().unwrap().contains("curricle"));
    }
    place.run(&["completions", "tcsh"]).fails(2, "tcsh");
    let can = place.run(&["capabilities", "--json"]).ok().json();
    assert_eq!((&can["protocol"], &can["calls_models"]), (&json!(1), &json!(false)));
    let schemas = place.run(&["schema", "--json"]).ok().json();
    // `review` and the others, plus `career` and `step`.
    assert_eq!(can["tasks"].as_array().unwrap().len() + 2, schemas.as_array().unwrap().len());
}

#[test]
fn doctor_with_and_without_a_workspace() {
    let binary = Path::new(env!("CARGO_BIN_EXE_curricle")).parent().unwrap().to_path_buf();
    let check = |place: &Place, path: &Path, args: &[&str]| {
        finish(place.command().env("PATH", path).args(args).output().unwrap())
    };
    let empty = Place::new();
    let run = check(&empty, &binary, &["doctor"]).ok();
    assert!(run.out.contains("workspace: none here"), "{}", run.out);
    let place = Place::started();
    let run = check(&place, &binary, &["doctor"]).ok();
    assert!(run.out.contains("at revision 1") && run.out.contains("writable: yes"), "{}", run.out);
    // A failing check: the report is the one JSON document.
    let run = check(&place, &empty.work(), &["doctor", "--json"]);
    assert_eq!(run.code, 6, "{}", run.out);
    assert!(run.json().as_array().unwrap().iter().any(|c| c["check"] == "path" && c["ok"] == false));
    fs::write(place.work().join(".career/career.json"), "{").unwrap();
    check(&place, &binary, &["doctor"]).fails(6, "state_damaged");
}

// --- hostile characters ---------------------------------------------------------------------------------

fn assert_harmless(text: &str, what: &str) {
    let bad = |c: char| {
        c.is_control() && !matches!(c, '\n' | '\t')
            || matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{200E}' | '\u{200F}' | '\u{061C}')
    };
    assert!(!text.chars().any(bad), "{what}: {text:?}");
}

/// Also the strings inside JSON, which a program would print after decoding them.
fn assert_harmless_json(value: &Value, what: &str) {
    match value {
        Value::String(s) => assert_harmless(s, what),
        Value::Array(list) => list.iter().for_each(|v| assert_harmless_json(v, what)),
        Value::Object(map) => map.iter().for_each(|(k, v)| {
            assert_harmless(k, what);
            assert_harmless_json(v, what);
        }),
        _ => {}
    }
}

#[test]
fn control_characters_never_reach_the_terminal() {
    const EVIL: &str = "\u{1b}[31m\u{9b}2J\u{202E}\u{2066}\u{7f}\u{7}";
    // Windows refuses control characters in file names.
    let name = if cfg!(unix) { format!("cv{EVIL}.md") } else { "cv\u{202E}.md".to_string() };
    let place = Place::started();
    let body = format!(
        "# Giulia {EVIL}Esempio\n\n## Esperienza {EVIL}\n\n### Sviluppatrice, Studio Prova, Torino\n\
         - Sono una persona passionate {EVIL}team player con sinergia\n\n<!-- {EVIL} -->\n\n{}",
        // A file that is mostly control characters is refused as not text.
        "Ho curato i rilasci del portale.\n".repeat(40)
    );
    place.write(&name, &body);
    let missing = format!("no{EVIL}.pdf");
    let word = format!("x{EVIL}");
    let commands: Vec<Vec<&str>> = vec![
        vec!["ingest", &name, "--dry-run"],
        vec!["ingest", &name],
        vec!["normalize", &name],
        vec!["lint", &name],
        vec!["ats", &name],
        vec!["next"],
        vec!["extract", "s1"],
        vec!["job", "add", &name],
        vec!["job", "list"],
        vec!["status"],
        vec!["profile"],
        vec!["history"],
        vec!["validate"],
        vec!["forget", "s1", "--dry-run"],
        vec!["forget", "s1"],
        vec!["ingest", &missing],
        vec!["forget", &word],
        vec!["evidence", &word],
        vec!["schema", &word],
        vec![&word],
        vec!["status", &word],
        vec!["config", "--forbid", &word],
    ];
    for command in &commands {
        for extra in [&["--verbose"][..], &["--json"][..]] {
            let mut args = command.clone();
            args.extend(extra);
            let run = place.run(&args);
            let what = format!("{args:?}");
            assert_harmless(&run.out, &what);
            assert_harmless(&run.err, &what);
            if extra == ["--json"] {
                for line in run.out.lines() {
                    assert_harmless_json(&serde_json::from_str(line).unwrap(), &what);
                }
            }
        }
    }
    // The document did get in, as a source and as a posting.
    assert!(place.run(&["job", "list"]).ok().out.contains("a1"));
    assert!(place.run(&["history"]).ok().out.contains("ingest s1"));
}

#[test]
fn the_structure_of_a_markdown_file_is_not_reported_as_text() {
    let place = Place::new();
    place.write(
        "ok.md",
        "---\ntitle: CV\n---\n# Jane Example\n\n## Experience\n\n**Senior** developer of booking systems.\n\n\
         - Built the booking API in Python.\n- Ran the releases of *three* services.\n",
    );
    assert_eq!(place.run(&["lint", "ok.md", "--json"]).ok().json(), serde_json::json!([]));
    let cv = std::fs::read_to_string(common::scenario().join("cv.md")).unwrap();
    place.write("cv.md", &cv);
    place.run(&["lint", "cv.md"]).ok();
    // The number is the line of the file, also after a comment of several lines.
    place.write("bad.md", "# Jane\n\n<!--\nnote\n-->\n\n- As an AI, I built it.\n");
    let findings = place.run(&["lint", "bad.md", "--json"]).fails(6, "assistant-leftover").json();
    assert_eq!(findings[0]["passages"], serde_json::json!(["7"]), "{findings}");
}

#[test]
fn the_words_of_the_workspace_hold_for_any_file() {
    let place = Place::new();
    place.write("text.txt", "Built the booking platform in Python.\n");
    let findings =
        |place: &Place| place.run(&["lint", "text.txt", "--lang", "en", "--json"]).json().to_string();
    assert!(!findings(&place).contains("platform"));
    place.run(&["init"]).ok();
    place.run(&["config", "--forbid", "platform"]).ok();
    assert!(findings(&place).contains("platform"));
}

#[test]
fn a_blocked_step_says_what_was_refused() {
    let place = stopped_at("extract");
    let task = open_task(&place);
    for _ in 0..9 {
        submit_bytes(&place, &task, br#"{"surprise":1}"#).fails(3, "answer_refused");
    }
    let step = place.run(&["next"]).ok().out;
    assert!(step.starts_with("step: blocked") && step.contains("\nrefused: schema_invalid"), "{step}");
    assert!(!step.contains("\nanswer: "), "{step}");
}

#[test]
fn contacts_are_hidden_where_an_agent_looks_for_a_source() {
    let place = stopped_at("confirm-facts");
    let path = place.work().join(".career/career.json");
    let said = |place: &Place, args: &[&str]| place.run(args).ok().out;
    // The words of an answer, as a person writes them.
    let task = open_task(&place);
    let answer = json!({"reply": "all right, or call +39 333 000 0000", "approve_rest": true, "decisions":
        recorded("confirm-facts")["decisions"].clone()});
    submit_bytes(&place, &task, answer.to_string().as_bytes()).ok();
    assert!(fs::read_to_string(path).unwrap().contains("+39 333 000 0000"));
    let list = said(&place, &["profile", "--json"]);
    assert!(list.contains("[phone]") && !list.contains("333 000"), "{list}");
    let fact = serde_json::from_str::<Value>(&list).unwrap()["facts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["decision"]["status"] == "approved")
        .unwrap()["id"]
        .clone();
    let id = fact.as_str().unwrap();
    for args in [&["evidence", id][..], &["evidence", id, "--json"]] {
        let shown = said(&place, args);
        assert!(shown.contains("[phone]") && !shown.contains("333 000"), "{shown}");
    }
    assert!(said(&place, &["evidence", id]).contains("Approved with «"));
}
