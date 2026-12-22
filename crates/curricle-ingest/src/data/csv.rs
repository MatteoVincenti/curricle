//! CSV rows, with the files of a LinkedIn export written as resume blocks.

use super::Writer;
use crate::Error;

struct Row<'r> {
    headers: &'r [String],
    values: &'r csv::StringRecord,
}

impl Row<'_> {
    fn get(&self, column: &str) -> &str {
        let at = self.headers.iter().position(|h| h == column);
        at.and_then(|i| self.values.get(i)).unwrap_or_default().trim()
    }
}

#[derive(Clone, Copy)]
enum Kind {
    Positions,
    Education,
    Skills,
    Profile,
    Other,
}

fn recognise(name: &str, headers: &[String]) -> Kind {
    let has = |columns: &[&str]| columns.iter().all(|c| headers.iter().any(|h| h == c));
    let file = name.rsplit(['/', '\\']).next().unwrap_or_default().to_ascii_lowercase();
    if has(&["Company Name", "Title", "Started On"]) {
        Kind::Positions
    } else if has(&["School Name", "Degree Name"]) {
        Kind::Education
    } else if file == "skills.csv" && headers == ["Name"] {
        Kind::Skills
    } else if has(&["First Name", "Last Name", "Headline"]) {
        Kind::Profile
    } else {
        Kind::Other
    }
}

/// `Title, Company, start – end`, leaving out what is empty.
fn heading(title: &str, place: &str, start: &str, end: &str) -> String {
    let dates = match (start.is_empty(), end.is_empty()) {
        (false, false) => format!("{start} – {end}"),
        (false, true) => format!("{start} –"),
        _ => end.to_owned(),
    };
    [title, place, dates.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ")
}

pub(super) fn write(name: &str, source: &str, out: &mut Writer) -> Result<(), Error> {
    let first = source.lines().next().unwrap_or_default();
    let commas = first.matches(',').count();
    let delimiter =
        [';', '\t'].into_iter().find(|d| first.matches(*d).count() > commas).map_or(b',', |d| d as u8);
    let mut reader =
        csv::ReaderBuilder::new().delimiter(delimiter).flexible(true).from_reader(source.as_bytes());
    let corrupt = |e: csv::Error| Error::Corrupt(e.to_string());
    let headers: Vec<String> =
        reader.headers().map_err(corrupt)?.iter().map(|h| h.trim().to_owned()).collect();
    let kind = recognise(name, &headers);
    if matches!(kind, Kind::Skills) {
        out.line(0, "## Skills")?;
    }
    for record in reader.records() {
        let values = record.map_err(corrupt)?;
        let row = Row { headers: &headers, values: &values };
        match kind {
            Kind::Positions => {
                let dates = (row.get("Started On"), row.get("Finished On"));
                out.line(0, &heading(row.get("Title"), row.get("Company Name"), dates.0, dates.1))?;
                for column in ["Location", "Description"] {
                    if !row.get(column).is_empty() {
                        out.line(0, row.get(column))?;
                    }
                }
            }
            Kind::Education => {
                let dates = (row.get("Start Date"), row.get("End Date"));
                out.line(0, &heading(row.get("Degree Name"), row.get("School Name"), dates.0, dates.1))?;
                for column in ["Notes", "Activities"] {
                    if !row.get(column).is_empty() {
                        out.line(0, row.get(column))?;
                    }
                }
            }
            Kind::Skills => out.line(0, &format!("- {}", row.get("Name")))?,
            Kind::Profile => {
                out.line(0, format!("{} {}", row.get("First Name"), row.get("Last Name")).trim())?;
                for column in ["Headline", "Summary", "Industry", "Geo Location"] {
                    if !row.get(column).is_empty() {
                        out.line(0, row.get(column))?;
                    }
                }
            }
            Kind::Other => {
                for (i, value) in values.iter().enumerate().filter(|(_, v)| !v.trim().is_empty()) {
                    let label = headers.get(i).map_or("", String::as_str);
                    let line = if label.is_empty() { value.to_owned() } else { format!("{label}: {value}") };
                    out.line(0, &line)?;
                }
            }
        }
        if !matches!(kind, Kind::Skills) {
            out.blank();
        }
    }
    Ok(())
}
