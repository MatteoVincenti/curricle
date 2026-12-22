//! What leaves the workspace: the application package, backups, and deletions.

use std::fs;
use std::path::{Path, PathBuf};

use curricle_core::forget;
use curricle_core::model::{SCHEMA, hash_of, sha256};
use curricle_core::resume::Stage;
use curricle_core::{jsonresume, report};
use curricle_text::Lang;
use serde::Serialize;
use serde_json::{Value, json};

use crate::files::{self, DOCX, MARKDOWN, PDF};
use crate::out::{Exit, Failure, Out, Result, prompt};
use crate::workspace::{FOLDER, Workspace, private_folder, shown, write};

/// Everything in this folder is for the person.
const PRIVATE: &str = "private";

/// `curricle export`.
pub(crate) fn export(mut ws: Workspace, to: Option<&Path>, dry: bool, out: Out) -> Result {
    let (app, draft) = files::current(&ws)?;
    let audit = report::audit(&ws.career, &ws.texts, app, draft, ws.today);
    if !audit.passed {
        let open: Vec<_> =
            audit.gates.iter().filter(|g| !g.passed).map(|g| format!("{}: {}", g.id, g.detail)).collect();
        return Err(Failure::new(Exit::Check, "audit_failed", open.join("; ")));
    }
    let doc = files::assembled(&ws, Stage::Final)?;
    let Some(render) = &draft.render else {
        return Err(Failure::new(Exit::Check, "audit_failed", "not rendered"));
    };
    let printed = ws.output_folder(&app.slug, &draft.variant);
    let read = |name: &str| -> Result<Vec<u8>> {
        let bytes = fs::read(printed.join(name))?;
        if render.files.get(name) == Some(&sha256(&bytes)) {
            Ok(bytes)
        } else {
            Err(Failure::new(
                Exit::Check,
                "file_changed",
                format!("{name} is not the file that was approved: run `curricle render`"),
            ))
        }
    };
    let stem = file_stem(&doc.name, app.lang);
    let posting = app.post.as_ref().map(|p| format!("Source: {}\n\n{}", p.name, ws.texts.get(&p.text)));
    let score = report::scored(&ws.career, app);
    let measures = report::measures(&ws.career, app, Some(draft), ws.career.settings.language);
    let editorial =
        json!({ "findings": draft.resume.lint(&ws.career, app, ws.today), "voice": ws.career.voice.guide });
    let manifest = json!({
        "engine": env!("CARGO_PKG_VERSION"),
        "schema": SCHEMA,
        "template": { "name": doc.template.name(), "version": env!("CARGO_PKG_VERSION"), "paper": doc.paper },
        "variant": draft.variant,
        "language": app.lang.code(),
        "inputs": {
            "resume": draft.resume.hash(),
            "document": hash_of(&doc),
            "knowledge": ws.career.knowledge_hash(),
            "posting": app.post.as_ref().map(|p| &p.original),
            "sources": ws.career.sources.iter().map(|s| (&s.id, &s.original)).collect::<std::collections::BTreeMap<_, _>>(),
        },
        "approvals": { "text": draft.decision.approval, "files": draft.final_decision.approval },
        "files": render.files,
        "created": ws.now,
    });
    let mut package: Vec<(PathBuf, Vec<u8>)> =
        vec![(format!("{stem}.pdf").into(), read(PDF)?), (format!("{stem}.docx").into(), read(DOCX)?)];
    let mut private = |name: &str, bytes: Vec<u8>| package.push((Path::new(PRIVATE).join(name), bytes));
    private(MARKDOWN, read(MARKDOWN)?);
    let json_resume = jsonresume::export(&ws.career, app, draft, ws.today)
        .map_err(|i| Failure::issues(Exit::Refused, "not_approved", "not approved", i))?;
    private("resume.json", pretty(&json_resume)?);
    if let Some(text) = posting {
        private("job-original.md", text.into_bytes());
        private("job-profile.json", pretty(&app.profile)?);
        private("match-report.json", pretty(&json!({ "measures": measures, "requirements": score }))?);
        private("match-report.md", report::match_page(&ws.career, app, Some(draft)).into_bytes());
    }
    private("interview-summary.md", report::interview_page(&ws.career, app).into_bytes());
    private("evidence-report.json", pretty(&report::evidence(&ws.career, app, draft, ws.today))?);
    private("editorial-report.json", pretty(&editorial)?);
    private("ats-report.json", pretty(&render.report)?);
    private("recruiter-review.md", report::review_page(draft).into_bytes());
    private("audit-report.md", report::audit_page(&audit, Some(&render.report)).into_bytes());
    private("manifest.json", pretty(&manifest)?);

    let home = ws.root.parent().unwrap_or(Path::new(".")).join("applications");
    let folder = to.map_or_else(|| home.join(format!("{}-{}", app.slug, draft.variant)), Path::to_path_buf);
    let names: Vec<_> = package.iter().map(|(p, _)| p.display().to_string().replace('\\', "/")).collect();
    let value = json!({ "folder": shown(&folder), "files": names, "dry_run": dry });
    if dry {
        return out.result(format!("Would write to {}:\n{}", shown(&folder), names.join("\n")), &value);
    }
    if to.is_none() && !home.join(".gitignore").exists() {
        write(&home.join(".gitignore"), b"*\n")?;
    }
    for (name, bytes) in &package {
        write(&folder.join(name), bytes)?;
    }
    let id = draft.id.clone();
    let place = shown(&folder);
    if let Some(d) = ws.career.application_mut().and_then(|a| a.drafts.iter_mut().find(|d| d.id == id)) {
        d.exported = Some(place.clone());
    }
    ws.save("export", vec![id])?;
    let text = format!(
        "{place}\n  to send: {stem}.pdf, {stem}.docx\n  for the person only: {PRIVATE}/\nCurricle does not send applications: the person does."
    );
    out.result(text, &value)
}

fn pretty<T: Serialize>(value: &T) -> Result<Vec<u8>> {
    let mut bytes = serde_json::to_vec_pretty(value)?;
    bytes.push(b'\n');
    Ok(bytes)
}

/// `Giulia-Esempio-CV`: recruiters see this name in their folders.
fn file_stem(name: &str, lang: Lang) -> String {
    let words = crate::import::ascii_words(name);
    let kind = if lang == Lang::It { "CV" } else { "Resume" };
    if words.is_empty() { kind.into() } else { format!("{}-{kind}", words.join("-")) }
}

/// `curricle forget`.
pub(crate) fn forget(mut ws: Workspace, id: &str, yes: bool, dry: bool, out: Out) -> Result {
    let removal = forget::plan(&ws.career, id)
        .ok_or_else(|| Failure::new(Exit::Refused, "unknown_source", format!("there is no source {id}")))?;
    let name = ws.career.source(id).map(|s| s.name.clone()).unwrap_or_default();
    let list = |what: &str, ids: &[String]| {
        if ids.is_empty() { String::new() } else { format!("\n  {what}: {}", ids.join(" ")) }
    };
    let text = format!(
        "{id} {name}{}{}{}{}{}",
        list("answers about it", &removal.sources.iter().filter(|s| *s != id).cloned().collect::<Vec<_>>()),
        list("entries", &removal.entries),
        list("facts", &removal.facts),
        list("versions of a resume", &removal.drafts),
        list("questions", &removal.questions),
    );
    let outside = outside(&ws);
    if dry {
        return out.result(
            format!("Would delete:\n{text}\n{outside}"),
            &json!({ "dry_run": true, "removal": removal }),
        );
    }
    confirm(&format!("This deletes, with no way back:\n{text}\n"), yes)?;
    let folders: Vec<PathBuf> = ws
        .career
        .applications
        .iter()
        .flat_map(|a| {
            a.drafts
                .iter()
                .filter(|d| removal.drafts.contains(&format!("{}/{}", a.id, d.id)))
                .map(|d| ws.output_folder(&a.slug, &d.variant))
        })
        .collect();
    forget::apply(&mut ws.career, &removal);
    ws.texts.0.retain(|h, _| {
        ws.career.sources.iter().any(|s| s.text == *h)
            || ws.career.applications.iter().any(|a| a.post.as_ref().is_some_and(|p| p.text == *h))
    });
    // The history keeps the fact that something was deleted, and nothing about it.
    ws.save("forget", vec![id.to_string()])?;
    ws.sweep()?;
    ws.drop_packets(None);
    for folder in folders {
        let _ = fs::remove_dir_all(folder);
    }
    out.result(format!("Deleted:\n{text}\n{outside}"), &json!({ "removal": removal }))
}

/// Copies that no command can reach.
fn outside(ws: &Workspace) -> String {
    let packages: Vec<_> =
        ws.career.applications.iter().flat_map(|a| &a.drafts).filter_map(|d| d.exported.clone()).collect();
    let mut text = String::from(
        "Not touched: your original files, your backups, and the conversations that your AI agent keeps.",
    );
    if !packages.is_empty() {
        text += &format!(" Exported packages stay where they are: {}.", packages.join(", "));
    }
    text
}

fn confirm(text: &str, yes: bool) -> Result {
    use std::io::IsTerminal as _;
    if yes {
        return Ok(());
    }
    if !std::io::stdin().is_terminal() {
        return Err(Failure::new(
            Exit::Person,
            "confirmation_needed",
            format!("{text}Repeat with --yes only if the person agreed."),
        ));
    }
    if prompt(&format!("{text}Write \"delete\" to go on: "))? == "delete" {
        Ok(())
    } else {
        Err(Failure::new(Exit::Person, "cancelled", "nothing was deleted"))
    }
}

/// `curricle delete`.
pub(crate) fn delete(ws: Workspace, yes: bool, dry: bool, out: Out) -> Result {
    let folder = shown(&ws.root);
    let outside = outside(&ws);
    if dry {
        return out.result(
            format!("Would delete {folder} with all its contents.\n{outside}"),
            &json!({ "dry_run": true, "folder": folder }),
        );
    }
    confirm(
        &format!("This deletes {folder} with every document, answer and resume in it. {outside}\n"),
        yes,
    )?;
    let root = ws.root.clone();
    // The lock file is inside the folder: Windows refuses to delete an open file.
    drop(ws);
    fs::remove_dir_all(&root)?;
    out.result(format!("Deleted {folder}.\n{outside}"), &json!({ "deleted": folder }))
}

/// Copy what cannot be written again. Packets and printed files can.
fn copy(from: &Path, to: &Path) -> Result {
    for name in ["career.json", "PROFILE.md", ".gitignore"] {
        if let Ok(bytes) = fs::read(from.join(name)) {
            write(&to.join(name), &bytes)?;
        }
    }
    for folder in ["originals", "texts"] {
        for entry in fs::read_dir(from.join(folder)).into_iter().flatten().flatten() {
            write(&to.join(folder).join(entry.file_name()), &fs::read(entry.path())?)?;
        }
    }
    Ok(())
}

/// `curricle backup`: a plain copy, readable without Curricle.
pub(crate) fn backup(ws: &Workspace, to: &Path, out: Out) -> Result {
    if to.exists() {
        return Err(Failure::new(Exit::Input, "target_exists", format!("{} already exists", to.display())));
    }
    private_folder(to)?;
    copy(&ws.root, &to.join(FOLDER))?;
    // A backup that does not open is worse than none.
    Workspace::open(Some(to))?;
    out.result(
        format!("Copied to {}. It holds personal data in clear text.", to.display()),
        &json!({ "backup": to.display().to_string() }),
    )
}

/// `curricle restore`.
pub(crate) fn restore(from: &Path, into: &Path, out: Out) -> Result {
    let target = into.join(FOLDER);
    if target.exists() {
        return Err(Failure::new(
            Exit::Workspace,
            "workspace_exists",
            format!("{} already holds a workspace: move it away first", into.display()),
        ));
    }
    let rev = {
        let saved = Workspace::open(Some(from))?;
        copy(&saved.root, &target)?;
        saved.career.rev
    };
    Workspace::open(Some(into))?;
    out.result(format!("Restored revision {rev} from {}.", from.display()), &json!({ "rev": rev }))
}

/// Used by the audit command and by `doctor`.
pub(crate) fn audit(ws: &Workspace, out: Out) -> Result {
    let (app, draft) = files::current(ws)?;
    let audit = report::audit(&ws.career, &ws.texts, app, draft, ws.today);
    let ats = draft.render.as_ref().map(|r| &r.report);
    let value: Value = json!({ "audit": audit, "ats": ats });
    out.result(report::audit_page(&audit, ats), &value)?;
    if audit.passed {
        Ok(())
    } else {
        Err(Failure::new(Exit::Check, "audit_failed", "something is still open"))
    }
}
