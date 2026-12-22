//! Export in the JSON Resume format (schema 1.0.0). It holds what the printed resume holds, and nothing else.

use serde_json::{Map, Value, json};

use crate::dates::{End, YearMonth};
use crate::ledger::Issue;
use crate::model::{Application, Career, Entry, EntryKind};
use crate::resume::{self, Draft, Position, Stage, fill};

const SCHEMA: &str = "https://raw.githubusercontent.com/jsonresume/resume-schema/v1.0.0/schema.json";

/// Build the file for a version that could also be printed.
pub fn export(
    career: &Career,
    app: &Application,
    draft: &Draft,
    today: YearMonth,
) -> Result<Value, Vec<Issue>> {
    // The same gate as the printed files: no line without its approvals.
    resume::assemble(career, app, draft, today, Stage::Final)?;
    let text = |t: &str| fill(t, career, today).unwrap_or_else(|_| t.to_string());
    let r = &draft.resume;
    let id = &career.identity;
    let mut basics = Map::new();
    let mut put = |key: &str, value: Option<String>| {
        if let Some(value) = value {
            basics.insert(key.into(), value.into());
        }
    };
    put("name", id.name.clone());
    put("label", r.headline.as_ref().map(|l| text(&l.text)));
    put("email", id.email.clone());
    put("phone", id.phone.clone());
    put("url", id.links.first().cloned());
    put("summary", r.summary.as_ref().map(|l| text(&l.text)));
    if let Some(place) = &id.location {
        basics.insert("location".into(), json!({ "city": place }));
    }
    let section = |kind: EntryKind, build: &dyn Fn(&Entry, &Position) -> Value| -> Vec<Value> {
        r.positions
            .iter()
            .filter_map(|p| Some((career.entry(&p.entry)?, p)))
            .filter(|(e, _)| e.kind == kind)
            .map(|(e, p)| build(e, p))
            .collect()
    };
    let lines = |p: &Position| p.lines.iter().map(|l| text(&l.text)).collect::<Vec<_>>();
    let work = |e: &Entry, p: &Position| {
        with_dates(
            e,
            json!({ "name": e.org, "position": e.title_in(app.lang), "location": e.location, "highlights": lines(p) }),
        )
    };
    let languages: Vec<Value> = r
        .languages
        .iter()
        .map(|l| {
            let whole = text(&l.text);
            let (name, level) = whole.split_once([' ', ':']).unwrap_or((&whole, ""));
            json!({ "language": name.trim_end_matches(':'), "fluency": level.trim() })
        })
        .collect();
    let mut out = json!({
        "$schema": SCHEMA,
        "basics": basics,
        "work": section(EntryKind::Employment, &work),
        "volunteer": section(EntryKind::Volunteering, &|e, p| with_dates(e, json!({ "organization": e.org, "position": e.title_in(app.lang), "highlights": lines(p) }))),
        "education": section(EntryKind::Education, &|e, p| with_dates(e, json!({ "institution": e.org, "area": e.title_in(app.lang), "courses": lines(p) }))),
        "projects": section(EntryKind::Project, &|e, p| with_dates(e, json!({ "name": e.title_in(app.lang), "entity": e.org, "highlights": lines(p) }))),
        "certificates": section(EntryKind::Certification, &|e, _| json!({ "name": e.title_in(app.lang), "issuer": e.org, "date": date(e) })),
        "awards": section(EntryKind::Award, &|e, _| json!({ "title": e.title_in(app.lang), "awarder": e.org, "date": date(e) })),
        "publications": section(EntryKind::Publication, &|e, _| json!({ "name": e.title_in(app.lang), "publisher": e.org, "releaseDate": date(e) })),
        "skills": r.skills.iter().map(|g| json!({ "name": g.label, "keywords": g.items.iter().map(|i| &i.term).collect::<Vec<_>>() })).collect::<Vec<_>>(),
        "languages": languages,
        "meta": { "version": "v1.0.0" },
    });
    prune(&mut out);
    Ok(out)
}

fn date(e: &Entry) -> Option<String> {
    match (e.end, e.start) {
        (Some(End::On(d)), _) | (_, Some(d)) => Some(d.to_string()),
        _ => None,
    }
}

fn with_dates(e: &Entry, mut value: Value) -> Value {
    if let Some(map) = value.as_object_mut() {
        map.insert("startDate".into(), e.start.map(|d| d.to_string()).into());
        if let Some(End::On(d)) = e.end {
            map.insert("endDate".into(), d.to_string().into());
        }
    }
    value
}

/// Drop what is empty: the format has no nulls.
fn prune(value: &mut Value) {
    match value {
        Value::Object(map) => {
            map.values_mut().for_each(prune);
            map.retain(|_, v| {
                !(v.is_null()
                    || v.as_array().is_some_and(Vec::is_empty)
                    || v.as_str().is_some_and(str::is_empty))
            });
        }
        Value::Array(list) => list.iter_mut().for_each(prune),
        _ => {}
    }
}
