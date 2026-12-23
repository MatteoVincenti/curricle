//! What leaves the workspace: the application package, backups, and deletions.

use std::fs::{self, File};
use std::path::{Path, PathBuf};

use curricle_core::forget;
use curricle_core::model::{Career, SCHEMA, hash_of, sha256};
use curricle_core::resume::Stage;
use curricle_core::{contacts, jsonresume, report};
use curricle_text::Lang;
use serde::Serialize;
use serde_json::{Value, json};

use crate::files::{self, DOCX, MARKDOWN, PDF};
use crate::out::{Exit, Failure, Out, Result, prompt};
use crate::overwrite::{self, MANIFEST, Targets};
use crate::workspace::{self, FOLDER, Workspace, private_folder, shown, write};

/// Everything in this folder is for the person.
const PRIVATE: &str = "private";

/// `curricle export`.
pub(crate) fn export(mut ws: Workspace, to: Option<&Path>, replace: bool, dry: bool, out: Out) -> Result {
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
        match fs::read(printed.join(name)) {
            Ok(bytes) if render.files.get(name) == Some(&sha256(&bytes)) => Ok(bytes),
            Ok(_) => Err(Failure::new(
                Exit::Check,
                "file_changed",
                format!("{name} is not the file that was approved: run `curricle render`"),
            )),
            Err(_) => Err(Failure::new(
                Exit::Check,
                "file_missing",
                format!("{name} is not in the workspace any more: run `curricle render`"),
            )),
        }
    };
    let stem = file_stem(&doc.name, app.lang);
    let posting = app.post.as_ref().map(|p| format!("Source: {}\n\n{}", p.name, ws.texts.get(&p.text)));
    let score = report::scored(&ws.career, app);
    let measures = report::measures(&ws.career, app, Some(draft), ws.career.settings.language);
    let editorial =
        json!({ "findings": draft.resume.lint(&ws.career, app, ws.today), "voice": ws.career.voice.guide });
    let mut manifest = json!({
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
    let mut package: Vec<(String, Vec<u8>)> =
        vec![(format!("{stem}.pdf"), read(PDF)?), (format!("{stem}.docx"), read(DOCX)?)];
    let mut private = |name: &str, bytes: Vec<u8>| package.push((format!("{PRIVATE}/{name}"), bytes));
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

    // The default folder is below the folder of the workspace, and every part of the way there is checked.
    if to.is_some_and(|to| within(to, &ws.root)) {
        let message =
            format!("{FOLDER} is the workspace, and `curricle delete` removes it: choose another folder");
        return Err(Failure::new(Exit::Workspace, "target_blocked", message));
    }
    let holder = ws.root.parent().unwrap_or(Path::new("."));
    let (base, below) = match to {
        Some(to) => (to.to_path_buf(), PathBuf::new()),
        None => {
            (holder.to_path_buf(), Path::new("applications").join(format!("{}-{}", app.slug, draft.variant)))
        }
    };
    let folder = if below.as_os_str().is_empty() { base.clone() } else { base.join(&below) };
    let last = overwrite::last(&base, &below);
    if let Some(manifest) = manifest.as_object_mut() {
        // Files of an earlier package that this one does not have stay known as written by Curricle.
        let mut written = last.written.clone();
        written.extend(package.iter().map(|(name, bytes)| (name.clone(), sha256(bytes))));
        manifest.insert("written".into(), json!(written));
        overwrite::seal(manifest);
    }
    package.push((MANIFEST.into(), pretty(&manifest)?));

    let mut targets = overwrite::targets(&base, &below, &package, &last);
    // A folder that the person chose may hold what they have already sent, and that stays as it was.
    let other_version = to.is_some() && last.files.as_ref().is_some_and(|f| *f != json!(render.files));
    if other_version {
        targets.refused.append(&mut targets.replaced);
    }
    if replace {
        targets.forced.append(&mut targets.refused);
    }
    let names: Vec<_> = package.iter().map(|(name, _)| name.as_str()).collect();
    let replaced = [&targets.replaced[..], &targets.forced[..]].concat();
    let value = json!({
        "folder": shown(&folder), "files": names, "dry_run": dry, "new": targets.new,
        "replaced": replaced, "equal": targets.equal, "refused": targets.refused,
        "linked": targets.linked, "blocked": targets.blocked,
    });
    if dry {
        return out.result(format!("Would write to {}:{}", shown(&folder), listed(&targets)), &value);
    }
    allowed(&targets, &shown(&folder), other_version)?;
    if to.is_none() {
        let ignore = holder.join("applications").join(".gitignore");
        if !ignore.exists() {
            write(&ignore, b"*\n")?;
        }
    }
    for (name, bytes) in package.iter().filter(|(name, _)| !targets.equal.contains(name)) {
        write(&folder.join(name), bytes)?;
    }
    let id = draft.id.clone();
    let place = shown(&folder);
    if let Some(d) = ws.career.application_mut().and_then(|a| a.drafts.iter_mut().find(|d| d.id == id)) {
        d.exported = Some(place.clone());
    }
    let kept = folder.canonicalize().unwrap_or_else(|_| folder.clone());
    let home = holder.canonicalize().unwrap_or_else(|_| holder.to_path_buf());
    let kept = kept.strip_prefix(&home).unwrap_or(&kept).display().to_string();
    ws.career.packages.insert(if kept.is_empty() { ".".into() } else { kept });
    ws.save("export", vec![id])?;
    let text = format!(
        "{place}\n  to send: {stem}.pdf, {stem}.docx\n  for the person only: {PRIVATE}/\nCurricle does not send applications: the person does."
    );
    out.result(text, &value)
}

/// Whether a folder, which may not exist yet, is the other one or stands in it.
fn within(folder: &Path, other: &Path) -> bool {
    let there = folder.ancestors().find_map(|f| f.canonicalize().ok());
    there.zip(other.canonicalize().ok()).is_some_and(|(folder, other)| folder.starts_with(other))
}

/// What a dry run says about each file.
fn listed(targets: &Targets) -> String {
    let groups = [
        ("new", &targets.new),
        ("replaced", &targets.replaced),
        ("replaced, although it is not from this version", &targets.forced),
        ("equal, left as it is", &targets.equal),
        ("refused, not what Curricle wrote there for this version", &targets.refused),
        ("refused, a symbolic link", &targets.linked),
        ("refused, it cannot be written", &targets.blocked),
    ];
    let lines = |(what, names): (&str, &Vec<String>)| {
        names.iter().map(|name| format!("\n{name} ({what})")).collect::<String>()
    };
    groups.into_iter().map(lines).collect()
}

/// Stop before the first write when a file of the person would be lost.
fn allowed(targets: &Targets, folder: &str, other_version: bool) -> Result {
    if !targets.blocked.is_empty() {
        return Err(Failure::new(
            Exit::Workspace,
            "target_blocked",
            format!(
                "in {folder} a folder or a protected place stands where these must be written, so nothing was \
                 written: {}. Export to another folder with --to",
                targets.blocked.join(", ")
            ),
        ));
    }
    if !targets.linked.is_empty() {
        return Err(Failure::new(
            Exit::Refused,
            "linked_folder",
            format!(
                "in {folder} these go through a symbolic link, so nothing was written: {}. Export to another \
                 folder with --to",
                targets.linked.join(", ")
            ),
        ));
    }
    if !targets.refused.is_empty() {
        let what = if other_version {
            "belong to another version, which the person may have sent"
        } else {
            "are not what Curricle wrote there"
        };
        return Err(Failure::new(
            Exit::Workspace,
            "would_overwrite",
            format!(
                "these files in {folder} {what}, so nothing was written: {}. \
                 Export to another folder with --to FOLDER, or, if the person agrees, repeat with --replace \
                 to overwrite them",
                targets.refused.join(", ")
            ),
        ));
    }
    Ok(())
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
    let removal = forget::plan(&ws.career, &ws.texts, id)
        .or_else(|| forget::take_back(&ws.career, id))
        .ok_or_else(|| {
            let message = format!("there is no source and no approved fact {id}");
            Failure::new(Exit::Refused, "unknown_source", message)
        })?;
    let name = match ws.career.fact(id) {
        Some(fact) => contacts::mask(&fact.statement),
        None => ws.career.source(id).map(|s| contacts::mask(&s.name)).unwrap_or_default(),
    };
    let list = |what: &str, ids: &[String]| {
        if ids.is_empty() { String::new() } else { format!("\n  {what}: {}", ids.join(" ")) }
    };
    let text = format!(
        "{id} {name}{}{}{}{}{}{}{}",
        list("answers about it", &removal.sources.iter().filter(|s| *s != id).cloned().collect::<Vec<_>>()),
        list("entries", &removal.entries),
        list("facts", &removal.facts.iter().filter(|f| *f != id).cloned().collect::<Vec<_>>()),
        list("versions of a resume", &removal.drafts),
        list("questions", &removal.questions),
        list(
            "contacts",
            &removal.contacts.iter().map(|c| curricle_core::contacts::mask(c)).collect::<Vec<_>>()
        ),
        if removal.voice { "\n  the guide to the voice: it will be written again" } else { "" },
    );
    // A page edited by hand is normally left alone, but it can quote the source that must go.
    let edited = ws.profile_edited();
    let text = if edited {
        format!("{text}\n  PROFILE.md, edited by hand: written again without this source")
    } else {
        text
    };
    let outside = outside(&ws.root, Some(&ws.career));
    // A fact stays in the workspace as refused, so that it does not return by itself.
    let fact = ws.career.fact(id).is_some();
    let (would, asks, done) = if fact {
        ("Would take back", "This takes back your yes, and the versions that use it", "Taken back")
    } else {
        ("Would delete", "This deletes, with no way back", "Deleted")
    };
    if dry {
        return out
            .result(format!("{would}:\n{text}\n{outside}"), &json!({ "dry_run": true, "removal": removal }));
    }
    confirm(&format!("{asks}:\n{text}\n{outside}\n"), yes)?;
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
    forget::apply(&mut ws.career, &ws.texts, &removal);
    ws.texts.0.retain(|h, _| {
        ws.career.sources.iter().any(|s| s.text == *h)
            || ws.career.applications.iter().any(|a| a.post.as_ref().is_some_and(|p| p.text == *h))
    });
    if edited {
        fs::remove_file(ws.root.join("PROFILE.md"))?;
    }
    // The history keeps the fact that something was deleted, and nothing about it.
    ws.save("forget", vec![id.to_string()])?;
    ws.sweep()?;
    ws.drop_packets(None);
    for folder in folders {
        let _ = fs::remove_dir_all(folder);
    }
    out.result(format!("{done}:\n{text}\n{outside}"), &json!({ "removal": removal }))
}

/// Copies that no command can reach. A workspace that does not load cannot tell where its packages went.
fn outside(root: &Path, career: Option<&Career>) -> String {
    let holder = root.parent().unwrap_or(Path::new("."));
    let kept = career.into_iter().flat_map(|c| &c.packages).map(|p| holder.join(p));
    let packages: Vec<_> = kept.filter(|p| p.is_dir()).map(|p| shown(&p)).collect();
    let aside: Vec<_> = fs::read_dir(holder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.starts_with(&format!("{FOLDER}-damaged-")) || name.starts_with(DELETED)
        })
        .map(|e| shown(&e.path()))
        .collect();
    let mut text = String::from(
        "Not touched: your original files, your backups, and the conversations that your AI agent keeps.",
    );
    if career.is_none() {
        text += " Packages that you exported stay where they are.";
    } else if !packages.is_empty() {
        text += &format!(" Exported packages stay where they are: {}.", packages.join(", "));
    }
    if !aside.is_empty() {
        text += &format!(
            " Older workspaces that were moved aside also hold personal data: {}. Delete these folders by hand.",
            aside.join(", ")
        );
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
pub(crate) fn delete(chosen: Option<&Path>, yes: bool, dry: bool, out: Out) -> Result {
    let (root, lock) = workspace::hold(chosen)?;
    let folder = shown(&root);
    let outside = outside(&root, workspace::load(&root).ok().as_ref());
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
    let gone = set_aside(&root, lock, DELETED)?;
    fs::remove_dir_all(&gone)
        .map_err(|e| Failure::new(Exit::Internal, "io", format!("{}: {e}", gone.display())))?;
    out.result(format!("Deleted {folder}.\n{outside}"), &json!({ "deleted": folder }))
}

/// Where a workspace goes for the moment in which it is deleted.
const DELETED: &str = ".career-deleted";

/// Rename a workspace to a free name beside it, while its lock is held: from that moment no other command
/// can find it or write into it.
fn set_aside(root: &Path, lock: Option<File>, stem: &str) -> Result<PathBuf> {
    let names = (1..).map(|n| if n == 1 { stem.to_string() } else { format!("{stem}-{n}") });
    let free = names.map(|name| root.with_file_name(name)).find(|p| fs::symlink_metadata(p).is_err());
    let aside = free.ok_or_else(|| Failure::new(Exit::Internal, "io", "there is no free name"))?;
    // Windows renames no folder that holds an open file.
    let held = lock.filter(|_| !cfg!(windows));
    fs::rename(root, &aside)?;
    drop(held);
    Ok(aside)
}

/// Copy what cannot be written again. Packets and printed files can.
fn copy(from: &Path, to: &Path) -> Result {
    for folder in ["originals", "texts"] {
        for entry in fs::read_dir(from.join(folder)).into_iter().flatten().flatten() {
            write(&to.join(folder).join(entry.file_name()), &fs::read(entry.path())?)?;
        }
    }
    // The approved files too: printed again by another version, they may not be the same.
    copy_tree(&from.join("applications"), &to.join("applications"))?;
    // The state goes last: a copy that stops halfway is not taken for a workspace.
    for name in ["PROFILE.md", ".gitignore", "career.json"] {
        if let Ok(bytes) = fs::read(from.join(name)) {
            write(&to.join(name), &bytes)?;
        }
    }
    Ok(())
}

/// Files and folders, without following links out of the workspace.
fn copy_tree(from: &Path, to: &Path) -> Result {
    for entry in fs::read_dir(from).into_iter().flatten().flatten() {
        let (kind, target) = (entry.file_type()?, to.join(entry.file_name()));
        if kind.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else if kind.is_file() {
            write(&target, &fs::read(entry.path())?)?;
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

/// What a workspace says when it does not load, and can therefore be moved out of the way.
const DAMAGE: [&str; 5] =
    ["no_workspace", "state_damaged", "state_modified_externally", "text_missing", "text_changed"];

/// Whether a damaged workspace is in the way. A working one is never touched.
fn damaged(into: &Path, target: &Path) -> Result<bool> {
    let Ok(meta) = fs::symlink_metadata(target) else { return Ok(false) };
    if meta.is_dir() {
        match Workspace::open(Some(into)) {
            Err(f) if DAMAGE.contains(&f.code.as_str()) => return Ok(true),
            Err(f) if f.code == "workspace_busy" => return Err(f),
            _ => {}
        }
    }
    Err(Failure::new(
        Exit::Workspace,
        "workspace_exists",
        format!("{} already holds a workspace: move it away first", into.display()),
    ))
}

/// `curricle restore`.
pub(crate) fn restore(from: &Path, into: &Path, out: Out) -> Result {
    let target = into.join(FOLDER);
    let damaged = damaged(into, &target)?;
    let (rev, moved) = {
        // The backup is opened first: nothing is moved for one that cannot take the place.
        let saved = Workspace::open(Some(from))?;
        let moved = if damaged {
            let stem = format!("{FOLDER}-damaged-{}", &workspace::clock().0[..10]);
            Some(set_aside(&target, workspace::lock(&target)?, &stem)?)
        } else {
            None
        };
        copy(&saved.root, &target)?;
        (saved.career.rev, moved.map(|p| shown(&p)))
    };
    Workspace::open(Some(into))?;
    let mut text = format!("Restored revision {rev} from {}.", from.display());
    if let Some(moved) = &moved {
        text += &format!(
            " The damaged workspace was moved to {moved}: nothing in it was deleted. Delete that folder \
             when you no longer need it."
        );
    }
    out.result(text, &json!({ "rev": rev, "moved": moved }))
}

/// Used by the audit command and by `doctor`.
pub(crate) fn audit(ws: &Workspace, out: Out) -> Result {
    let (app, draft) = files::current(ws)?;
    let audit = report::audit(&ws.career, &ws.texts, app, draft, ws.today);
    let ats = draft.render.as_ref().map(|r| &r.report);
    let value: Value = json!({ "audit": audit, "ats": ats });
    out.result(report::audit_page(&audit, ats), &value)?;
    if audit.passed { Ok(()) } else { Err(Failure::after_report("audit_failed", "something is still open")) }
}
