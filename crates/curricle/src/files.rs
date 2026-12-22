//! Printing the resume and reading it back.

use std::collections::BTreeMap;
use std::path::PathBuf;

use curricle_core::ats::{self, Report, Status};
use curricle_core::document::Extracted;
use curricle_core::flow;
use curricle_core::model::{Application, hash_of, sha256};
use curricle_core::print::{PrintDoc, Template};
use curricle_core::resume::{self, Draft, Render, Stage};
use serde_json::json;

use crate::child;
use crate::out::{Exit, Failure, Out, Result};
use crate::workspace::{Workspace, shown, write};

pub(crate) const PDF: &str = "resume.pdf";
pub(crate) const DOCX: &str = "resume.docx";
pub(crate) const MARKDOWN: &str = "resume.md";

/// The application and the version that the person is working on.
pub(crate) fn current(ws: &Workspace) -> Result<(&Application, &Draft)> {
    let app = ws.career.application().ok_or_else(|| {
        Failure::new(Exit::Refused, "no_application", "there is no application yet: `curricle job add`")
    })?;
    let draft = flow::current_draft(app)
        .ok_or_else(|| Failure::new(Exit::Refused, "no_draft", "there is no resume yet: `curricle next`"))?;
    Ok((app, draft))
}

pub(crate) fn assembled(ws: &Workspace, stage: Stage) -> Result<PrintDoc> {
    let (app, draft) = current(ws)?;
    resume::assemble(&ws.career, app, draft, ws.today, stage).map_err(|issues| {
        Failure::issues(
            Exit::Refused,
            "not_approved",
            "the resume cannot be printed yet: `curricle next`",
            issues,
        )
    })
}

struct Printed {
    pages: usize,
    files: BTreeMap<String, Vec<u8>>,
    report: Report,
}

fn print(doc: &PrintDoc, max_pages: Option<u8>) -> Result<Printed> {
    let refuse = |e: curricle_render::Error| Failure::new(Exit::Refused, e.code(), e);
    let (pdf, docx) = std::thread::scope(|s| {
        let docx = s.spawn(|| curricle_render::docx(doc));
        (curricle_render::pdf(doc), docx.join())
    });
    let pdf = pdf.map_err(refuse)?;
    let docx = docx
        .map_err(|_| Failure::new(Exit::Internal, "render.docx", "the DOCX writer stopped"))?
        .map_err(refuse)?;
    // Read both files back the way someone else would.
    let (first, second, word) = std::thread::scope(|s| {
        let second = s.spawn(|| child::second(&pdf.bytes));
        let word = s.spawn(|| child::read(DOCX, &docx));
        (child::read(PDF, &pdf.bytes), second.join(), word.join())
    });
    let first = first?;
    let second = second.unwrap_or_else(|_| Err(Failure::new(Exit::Internal, "internal", "reader stopped")));
    let word: Option<Extracted> = word.ok().and_then(std::result::Result::ok);
    let readings = ats::Readings {
        pdf: &first,
        pdf_bytes: pdf.bytes.len(),
        second: second.as_deref().map_err(|f| f.message.as_str()),
        docx: word.as_ref(),
    };
    let report = ats::check(&curricle_render::reading_order(doc), readings, max_pages);
    let files = BTreeMap::from([
        (PDF.into(), pdf.bytes),
        (DOCX.into(), docx),
        (MARKDOWN.into(), doc.markdown().into_bytes()),
    ]);
    Ok(Printed { pages: pdf.pages, files, report })
}

/// `curricle render`.
pub(crate) fn render(mut ws: Workspace, out: Out) -> Result {
    let doc = assembled(&ws, Stage::Final)?;
    let (app, draft) = current(&ws)?;
    let id = draft.id.clone();
    let folder = ws.output_folder(&app.slug, &draft.variant);
    let printed = print(&doc, app.layout.max_pages)?;
    for (name, bytes) in &printed.files {
        write(&folder.join(name), bytes)?;
    }
    let record = Render {
        input: hash_of(&doc),
        at: ws.now.clone(),
        pages: printed.pages,
        files: printed.files.iter().map(|(n, b)| (n.clone(), sha256(b))).collect(),
        report: printed.report.clone(),
    };
    if let Some(d) = ws.career.application_mut().and_then(|a| a.drafts.iter_mut().find(|d| d.id == id)) {
        d.render = Some(record);
        d.exported = None;
    }
    ws.save("render", vec![id])?;
    let failed = !printed.report.passed();
    let text = format!(
        "pages: {}, in {}\n{}",
        printed.pages,
        shown(&folder),
        checks(&printed.report, out.verbose || failed)
    );
    out.result(text, &json!({ "folder": shown(&folder), "pages": printed.pages, "passed": !failed, "report": printed.report }))?;
    if failed {
        Err(Failure::new(Exit::Check, "file_check_failed", "the printed files did not pass their checks"))
    } else {
        Ok(())
    }
}

/// `curricle render --preview`: any template, not recorded, never exported.
pub(crate) fn preview(ws: &Workspace, template: Option<Template>, out: Out) -> Result {
    let mut doc = assembled(ws, Stage::Preview)?;
    let (app, draft) = current(ws)?;
    let folder = ws.output_folder(&app.slug, &draft.variant);
    let wanted = template
        .map_or_else(|| vec![Template::Classic, Template::Technical, Template::Executive], |t| vec![t]);
    let mut paths: Vec<PathBuf> = Vec::new();
    for t in wanted {
        doc.template = t;
        let pdf = curricle_render::pdf(&doc).map_err(|e| Failure::new(Exit::Refused, e.code(), e))?;
        let path = folder.join(format!("preview-{}.pdf", t.name()));
        write(&path, &pdf.bytes)?;
        paths.push(path);
    }
    let names: Vec<_> = paths.iter().map(|p| shown(p)).collect();
    out.result(format!("Previews, not approved:\n{}", names.join("\n")), &json!({ "previews": names }))
}

/// The checks as lines: what failed and what deserves a look, or everything.
pub(crate) fn checks(report: &Report, all: bool) -> String {
    let passed = report.checks.iter().filter(|c| c.status == Status::Pass).count();
    let mut text = format!(
        "{passed} of {} checks passed; every reader gave back {:.0}% of the text whole",
        report.checks.len(),
        report.recovered
    );
    for c in report.checks.iter().filter(|c| all || c.status != Status::Pass) {
        text += &format!("\n- {:?} {} ({:?}): {}", c.status, c.id, c.basis, c.detail).to_lowercase();
    }
    text
}

/// `curricle ats`: the report of the current files, or what readers see in any file.
pub(crate) fn ats(open: impl FnOnce() -> Result<Workspace>, file: Option<&str>, out: Out) -> Result {
    let Some(file) = file else {
        let ws = open()?;
        let (_, draft) = current(&ws)?;
        let render = draft.render.as_ref().ok_or_else(|| {
            Failure::new(Exit::Refused, "not_rendered", "nothing is printed yet: `curricle render`")
        })?;
        out.result(checks(&render.report, true), &render.report)?;
        return if render.report.passed() {
            Ok(())
        } else {
            Err(Failure::new(Exit::Check, "file_check_failed", "the files did not pass their checks"))
        };
    };
    let (name, _, bytes) = crate::import::fetch(file)?;
    let first = child::read(&name, &bytes)?;
    let second = bytes.starts_with(b"%PDF").then(|| child::second(&bytes));
    // Readers place spaces and line breaks in different ways: only the letters and their order are compared.
    let letters = |t: &str| t.chars().filter(|c| !c.is_whitespace()).collect::<String>();
    let agree = second.as_ref().map(|s| s.as_ref().is_ok_and(|s| letters(s) == letters(&first.text)));
    let mut text = String::new();
    for n in &first.notes {
        text += &format!("- {:?}: {}\n", n.kind, n.detail);
    }
    if let Some(agree) = agree {
        text += if agree {
            "Two independent readers give the same text in the same order.\n"
        } else {
            "Two independent readers disagree: some systems may read this file differently.\n"
        };
    }
    text += &format!(
        "pages: {}, images: {}\n\nThis is the text that a parser gets:\n\n{}",
        first.pages.len(),
        first.pages.iter().map(|p| p.images).sum::<u32>(),
        first.text
    );
    out.result(text, &json!({ "pages": first.pages.len(), "notes": first.notes, "readers_agree": agree, "links": first.links, "text": first.text }))
}
