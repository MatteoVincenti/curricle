//! The resume: prose written by the agent, everything else inserted by the engine.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use curricle_text::lint::{self, Passage, Role};
use curricle_text::wording::{self, Level};
use curricle_text::{Lang, normalize, numbers, stems, terms};
use regex::Regex;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::contacts;
use crate::dates::{self, YearMonth};
use crate::job;
use crate::ledger::{self, Issue};
use crate::model::{Application, Attention, Career, Decision, Entry, EntryKind, Fact, FactKind, hash_of};
use crate::print::{Block, Contact, ContactKind, PrintDoc, Section, SectionKind};

/// A sentence with the facts that it states.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LineDraft {
    /// Prose in the language of the resume. `{{years:all}}` and `{{years:e3}}` become whole years, counted by
    /// the engine. Company names, job titles, dates and contacts do not belong here.
    pub text: String,
    /// Identifiers of the facts that the sentence states.
    pub facts: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SkillGroup {
    pub label: String,
    pub items: Vec<SkillItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SkillItem {
    /// The skill alone, without a degree.
    pub term: String,
    pub fact: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PositionDraft {
    pub entry: String,
    /// Most relevant first. An old position may have none.
    #[serde(default)]
    pub lines: Vec<LineDraft>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TitleDraft {
    pub entry: String,
    /// The title in the language of the resume, at the same rank as the original.
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Omitted {
    pub entry: String,
    /// Why the reader does not need it, for the person.
    pub reason: String,
}

/// What the agent hands in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ResumeDraft {
    /// One or two sentences for the person: what this version puts first, and why. Never printed.
    pub positioning: String,
    /// A line under the name. Leave it out when the latest job title says enough.
    #[serde(default)]
    pub headline: Option<LineDraft>,
    #[serde(default)]
    pub summary: Option<LineDraft>,
    #[serde(default)]
    pub skills: Vec<SkillGroup>,
    /// Positions, degrees, projects and the rest, by entry. The engine groups and sorts them.
    pub positions: Vec<PositionDraft>,
    /// One line for each spoken language.
    #[serde(default)]
    pub languages: Vec<LineDraft>,
    /// Translated titles, only for entries written in another language.
    #[serde(default)]
    pub titles: Vec<TitleDraft>,
    /// Entries left out. Every approved job must be either here or in `positions`.
    #[serde(default)]
    pub omitted: Vec<Omitted>,
    /// Order of the sections, when it differs from the usual one.
    #[serde(default)]
    pub order: Vec<SectionKind>,
}

/// A checked sentence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Line {
    pub id: String,
    pub text: String,
    pub facts: Vec<String>,
    /// Reasons why the person must approve this line by itself.
    #[serde(default)]
    pub attention: BTreeSet<Attention>,
    /// Words that are not in the cited facts, for the person and the reviewers.
    #[serde(default)]
    pub new_words: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Position {
    pub entry: String,
    pub lines: Vec<Line>,
}

/// A resume whose every line passed the checks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Resume {
    pub positioning: String,
    #[serde(default)]
    pub headline: Option<Line>,
    #[serde(default)]
    pub summary: Option<Line>,
    #[serde(default)]
    pub skills: Vec<SkillGroup>,
    pub positions: Vec<Position>,
    #[serde(default)]
    pub languages: Vec<Line>,
    #[serde(default)]
    pub titles: Vec<TitleDraft>,
    #[serde(default)]
    pub omitted: Vec<Omitted>,
    #[serde(default)]
    pub order: Vec<SectionKind>,
}

/// One version of the resume for one application.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Draft {
    pub id: String,
    /// The strategy that this version follows: `balanced`, `technical`, `leadership`.
    pub variant: String,
    pub created: String,
    /// Hash of the facts, the requirements and the voice that it was written from.
    pub input: String,
    pub resume: Resume,
    /// Rewrites asked by rules and reviewers.
    #[serde(default)]
    pub revisions: u8,
    #[serde(default)]
    pub findings: Vec<lint::Finding>,
    #[serde(default)]
    pub reviews: Vec<Review>,
    /// What the person asked to change, literally.
    #[serde(default)]
    pub notes: Vec<String>,
    #[serde(default)]
    pub decision: Decision,
    #[serde(default)]
    pub render: Option<Render>,
    #[serde(default)]
    pub final_decision: Decision,
    #[serde(default)]
    pub exported: Option<String>,
}

/// The reading of one reviewer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Review {
    pub role: String,
    pub verdict: Verdict,
    /// How separate the reviewer was from the writer, as the agent declares it.
    pub independence: Independence,
    pub summary: String,
    pub findings: Vec<ReviewFinding>,
    /// Hash of the resume that was read.
    pub resume: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Pass,
    Revise,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Independence {
    /// A subagent that saw only the packet.
    Subagent,
    /// The same conversation that wrote the resume, in another role.
    SameContext,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReviewFinding {
    /// The line concerned, such as `L4`; leave it out for the whole resume.
    #[serde(default)]
    pub line: Option<String>,
    pub weight: Weight,
    pub issue: String,
    #[serde(default)]
    pub suggestion: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Weight {
    Could,
    Should,
    Must,
}

/// Files produced from a draft.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Render {
    /// Hash of the printable resume.
    pub input: String,
    pub at: String,
    pub pages: usize,
    /// SHA-256 of each file, by name.
    pub files: BTreeMap<String, String>,
    pub report: crate::ats::Report,
}

/// Changes to a draft, so that a revision does not repeat the whole resume.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Revision {
    /// Lines to rewrite, by identifier.
    #[serde(default)]
    pub replace: Vec<Replacement>,
    /// Lines to drop, by identifier.
    #[serde(default)]
    pub remove: Vec<String>,
    /// New lines at the end of a position.
    #[serde(default)]
    pub add: Vec<PositionDraft>,
    /// A new set of skill groups, when it changes.
    #[serde(default)]
    pub skills: Option<Vec<SkillGroup>>,
    /// Findings that you did not follow, and why.
    #[serde(default)]
    pub declined: Vec<Declined>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Replacement {
    pub line: String,
    pub text: String,
    pub facts: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Declined {
    pub finding: String,
    pub reason: String,
}

#[allow(clippy::expect_used, reason = "constant patterns covered by the tests of this module")]
fn rx(pattern: &str) -> Regex {
    Regex::new(pattern).expect("constant pattern")
}

static PLACEHOLDER: LazyLock<Regex> = LazyLock::new(|| rx(r"\{\{\s*([a-z]+)\s*:\s*([a-z0-9]+)\s*\}\}"));
static LEGAL_FORM: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"(?i)[,\s]+(s\.?\s?r\.?\s?l\.?s?|s\.?\s?p\.?\s?a\.?|s\.?\s?n\.?\s?c\.?|s\.?\s?a\.?\s?s\.?|ltd\.?|inc\.?|llc|gmbh|corp\.?|plc|s\.?a\.?|b\.?v\.?|soc\. coop\.?)\s*$",
    )
});

/// Where a sentence stands decides which facts it may cite.
#[derive(Clone, Copy)]
enum Scope<'a> {
    Position(&'a Entry),
    Whole(Attention),
    Language,
}

struct Checker<'a> {
    career: &'a Career,
    app: &'a Application,
    today: YearMonth,
    issues: Vec<Issue>,
    lines: usize,
}

impl<'a> Checker<'a> {
    fn issue(&mut self, code: &str, path: &str, message: impl Into<String>) {
        self.issues.push(Issue::new(code, path, message));
    }

    fn cited(&mut self, ids: &[String], path: &str) -> Vec<&'a Fact> {
        let mut out = Vec::new();
        for id in ids {
            match self.career.usable_facts().find(|f| &f.id == id) {
                Some(fact) => out.push(fact),
                None => self.issue(
                    "fact_not_usable",
                    path,
                    format!("{id} is not an approved fact that can be printed"),
                ),
            }
        }
        out
    }

    /// Check a sentence and give it an identifier. `None` when the facts cannot even be read.
    fn line(&mut self, draft: &LineDraft, scope: Scope<'_>, path: &str) -> Option<Line> {
        self.lines += 1;
        let id = format!("L{}", self.lines);
        let facts = self.cited(&draft.facts, path);
        if facts.is_empty() {
            self.issue("facts_missing", path, "cite at least one approved fact");
            return None;
        }
        let normal = normalize::normalize(&draft.text);
        let text = normal.text.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.is_empty() || text.chars().count() > 900 {
            self.issue("line_length", path, "write between 1 and 900 characters");
        }
        if !contacts::find(&text).is_empty() {
            self.issue("contact_in_prose", path, "contacts are inserted by the engine");
        }
        let mut attention = BTreeSet::new();
        match scope {
            Scope::Position(entry) => {
                for fact in &facts {
                    if fact.entry.as_deref() != Some(entry.id.as_str()) {
                        self.issue(
                            "fact_from_elsewhere",
                            path,
                            format!("{} does not belong to {}: a line under a position can state only its own facts", fact.id, entry.id),
                        );
                    }
                }
                if facts.len() > 1 {
                    attention.insert(Attention::JoinsFacts);
                }
            }
            Scope::Whole(reason) => {
                attention.insert(reason);
            }
            Scope::Language => {
                if facts.iter().any(|f| f.kind != FactKind::Language) {
                    self.issue("not_a_language", path, "cite facts about spoken languages here");
                }
            }
        }
        // The engine fills the placeholders, so the figures inside them need no fact.
        let bare = PLACEHOLDER.replace_all(&text, " ").into_owned();
        self.placeholders(&text, path);
        self.figures(&bare, &facts, path);
        self.names(&bare, &facts, scope, path, &mut attention);
        self.wording(&bare, &facts, path, &mut attention);
        let new_words = self.new_words(&bare, &facts, &mut attention);
        Some(Line { id, text, facts: draft.facts.clone(), attention, new_words })
    }

    fn placeholders(&mut self, text: &str, path: &str) {
        if let Err(message) = fill(text, self.career, self.today) {
            self.issue("placeholder", path, message);
        }
    }

    fn figures(&mut self, text: &str, facts: &[&Fact], path: &str) {
        let known: Vec<_> = facts
            .iter()
            .flat_map(|f| {
                let mut all = numbers::figures(&f.evidence.context, f.lang);
                all.extend(numbers::figures(&f.statement, f.lang));
                all
            })
            .collect();
        for figure in numbers::unsupported(&numbers::figures(text, self.app.lang), &known) {
            self.issue(
                "number_not_in_facts",
                path,
                format!("{:?} is not in the cited facts with the same unit", &text[figure.span.clone()]),
            );
        }
    }

    fn names(
        &mut self,
        text: &str,
        facts: &[&Fact],
        scope: Scope<'_>,
        path: &str,
        attention: &mut BTreeSet<Attention>,
    ) {
        let dictionary = terms::dictionary();
        let entries: Vec<&Entry> =
            facts.iter().filter_map(|f| self.career.entry(f.entry.as_deref()?)).collect();
        let mut around: Vec<&str> =
            facts.iter().flat_map(|f| [f.statement.as_str(), f.evidence.context.as_str()]).collect();
        around.extend(facts.iter().flat_map(|f| f.tech.iter().map(String::as_str)));
        for e in &entries {
            around.push(&e.title);
            around.extend(e.org.as_deref());
            around.extend(e.location.as_deref());
        }
        let around = around.join("\n");
        let known: BTreeSet<_> = dictionary.find(&around).into_iter().map(|t| t.canonical).collect();
        let mut covered = Vec::new();
        for term in dictionary.find(text) {
            let word = text[term.span].to_string();
            if !known.contains(&term.canonical) {
                self.issue("name_not_in_facts", path, format!("{word:?} is not in the cited facts"));
            }
            covered.push(word);
        }
        for name in terms::proper_names(text) {
            if !covered.iter().any(|c| c.contains(&name)) && !ledger::contains_words(&around, &name) {
                attention.insert(Attention::UnknownName);
            }
        }
        let cited: BTreeSet<&str> = entries.iter().map(|e| e.id.as_str()).collect();
        for other in self.career.entries.iter().filter(|e| !cited.contains(e.id.as_str())) {
            if let Some(org) = other.org.as_deref().map(short_name)
                && org.chars().count() > 3
                && ledger::contains_words(text, &org)
                && !ledger::contains_words(&around, &org)
            {
                self.issue(
                    "other_employer",
                    path,
                    format!("{org:?} belongs to {}, which no cited fact comes from", other.id),
                );
            }
        }
        if let Some(org) = self.app.profile.as_ref().and_then(|p| p.org.as_deref()).map(short_name)
            && org.chars().count() > 3
            && ledger::contains_words(text, &org)
            && !ledger::contains_words(&around, &org)
        {
            self.issue(
                "names_the_employer",
                path,
                format!("{org:?} is the company of the posting: a resume does not address it"),
            );
        }
        if matches!(scope, Scope::Language) {
            attention.remove(&Attention::UnknownName);
        }
    }

    fn wording(&mut self, text: &str, facts: &[&Fact], path: &str, attention: &mut BTreeSet<Attention>) {
        let highest = facts.iter().map(|f| f.level).max().unwrap_or(Level::Contributed);
        let claimed = wording::claimed(text);
        if claimed > highest {
            self.issue(
                "level_above_facts",
                path,
                format!("the sentence claims {claimed:?} and the cited facts reach {highest:?}: use a plainer verb").to_lowercase(),
            );
        }
        // Without a verb of helping, a sentence claims the whole work.
        if highest == Level::Contributed && claimed == Level::Executed {
            self.issue("level_above_facts", path, "the person contributed to this work: say so");
        }
        let known: BTreeSet<_> = facts
            .iter()
            .flat_map(|f| wording::proficiency(&f.evidence.context))
            .map(|w| wording::degree(&w))
            .collect();
        for word in wording::proficiency(text) {
            if !known.contains(wording::degree(&word)) {
                self.issue("degree_not_in_facts", path, format!("no cited fact says {word:?}"));
            }
        }
        if wording::negated(text) && !facts.iter().any(|f| wording::negated(&f.evidence.context)) {
            attention.insert(Attention::AddedNegation);
        }
        if let Some(found) = Lang::detect(text)
            && found != self.app.lang
        {
            self.issue("wrong_language", path, format!("this resume is written in {}", self.app.lang.code()));
        }
    }

    fn new_words(&self, text: &str, facts: &[&Fact], attention: &mut BTreeSet<Attention>) -> Vec<String> {
        // Stems of two languages cannot be compared; the person reads the source beside the translation.
        if facts.iter().any(|f| f.lang != self.app.lang) {
            return Vec::new();
        }
        let sources: Vec<&str> =
            facts.iter().flat_map(|f| [f.statement.as_str(), f.evidence.context.as_str()]).collect();
        let (words, share) = stems::new_words(text, &sources, self.app.lang);
        if share > 0.5 && words.len() >= 4 {
            attention.insert(Attention::NewWords);
        }
        words
    }

    fn skills(&mut self, groups: &[SkillGroup]) {
        let mut seen = BTreeSet::new();
        for (g, group) in groups.iter().enumerate() {
            for (i, item) in group.items.iter().enumerate() {
                let path = format!("skills[{g}].items[{i}]");
                let facts = self.cited(std::slice::from_ref(&item.fact), &path);
                let Some(fact) = facts.first() else { continue };
                if !seen.insert(item.term.to_lowercase()) {
                    self.issue("skill_repeated", &path, format!("{:?} is listed twice", item.term));
                }
                if !wording::proficiency(&item.term).is_empty() {
                    self.issue("degree_in_skill", &path, "name the skill without a degree");
                }
                let canonical = terms::dictionary().canonical(&item.term);
                let known = canonical.is_some_and(|c| fact.tech.iter().any(|t| t == c))
                    || fact.tech.iter().any(|t| t.eq_ignore_ascii_case(&item.term))
                    || ledger::contains_words(&fact.statement, &item.term)
                    || ledger::contains_words(&fact.evidence.context, &item.term);
                // A translated skill ("gestione fornitori") cannot be compared word by word; its names can.
                if !known && (fact.lang == self.app.lang || canonical.is_some()) {
                    self.issue("skill_not_in_fact", &path, format!("{:?} is not in {}", item.term, fact.id));
                }
            }
        }
    }

    fn titles(&mut self, titles: &[TitleDraft]) {
        for (i, title) in titles.iter().enumerate() {
            let path = format!("titles[{i}]");
            let Some(entry) = self.career.entry(&title.entry) else {
                self.issue("unknown_entry", &path, format!("there is no entry {}", title.entry));
                continue;
            };
            if entry.lang == self.app.lang {
                self.issue("title_not_foreign", &path, "this title is already in the language of the resume");
            } else if wording::rank(&title.title) > wording::rank(&entry.title) {
                self.issue("title_raised", &path, format!("{:?} ranks above {:?}", title.title, entry.title));
            }
        }
    }

    fn coverage(&mut self, draft: &ResumeDraft) {
        let shown: Vec<&str> = draft.positions.iter().map(|p| p.entry.as_str()).collect();
        let omitted: BTreeSet<&str> = draft.omitted.iter().map(|o| o.entry.as_str()).collect();
        let mut seen = BTreeSet::new();
        for (i, id) in shown.iter().enumerate() {
            if !self.career.entry(id).is_some_and(Entry::approved) {
                self.issue(
                    "unknown_entry",
                    &format!("positions[{i}]"),
                    format!("{id} is not an approved entry"),
                );
            }
            if !seen.insert(*id) {
                self.issue("entry_repeated", &format!("positions[{i}]"), format!("{id} appears twice"));
            }
        }
        for entry in self.career.entries.iter().filter(|e| e.kind == EntryKind::Employment && e.approved()) {
            if !seen.contains(entry.id.as_str()) && !omitted.contains(entry.id.as_str()) {
                self.issue(
                    "job_missing",
                    "positions",
                    format!(
                        "{} is neither shown nor in `omitted`: the person must know what is left out",
                        entry.id
                    ),
                );
            }
        }
    }
}

/// `Fabbrica Demo S.r.l.` → `Fabbrica Demo`.
fn short_name(org: &str) -> String {
    LEGAL_FORM.replace(org, "").trim().to_string()
}

/// Replace the placeholders with figures calculated from the approved entries.
pub fn fill(text: &str, career: &Career, today: YearMonth) -> Result<String, String> {
    let mut problem = None;
    let out = PLACEHOLDER.replace_all(text, |c: &regex::Captures<'_>| {
        let months = match (&c[1], &c[2]) {
            ("years", "all") => job::months_employed(career, today),
            ("years", id) => {
                match career.entry(id).filter(|e| e.approved()).and_then(|e| Some((e.start?, e.end?))) {
                    Some(period) => dates::months_covered(&[period], today),
                    None => {
                        problem = Some(format!("{id} is not an approved entry with a start and an end"));
                        0
                    }
                }
            }
            (other, _) => {
                problem = Some(format!("unknown placeholder {other:?}: only years exists"));
                0
            }
        };
        if months < 12 && problem.is_none() {
            problem = Some("less than one full year: leave the duration out".to_string());
        }
        (months / 12).to_string()
    });
    match problem {
        Some(problem) => Err(problem),
        None if out.contains("{{") || out.contains("}}") => Err("malformed placeholder".to_string()),
        None => Ok(out.into_owned()),
    }
}

/// Check a whole draft. Either every line is supported, or nothing is stored.
pub fn check(
    career: &Career,
    app: &Application,
    draft: &ResumeDraft,
    today: YearMonth,
) -> Result<Resume, Vec<Issue>> {
    let mut c = Checker { career, app, today, issues: Vec::new(), lines: 0 };
    let headline =
        draft.headline.as_ref().and_then(|l| c.line(l, Scope::Whole(Attention::Summary), "headline"));
    if draft.headline.as_ref().is_some_and(|h| h.text.chars().count() > 120) {
        c.issue("line_length", "headline", "keep the headline under 120 characters");
    }
    let summary = draft.summary.as_ref().and_then(|l| c.line(l, Scope::Whole(Attention::Summary), "summary"));
    c.skills(&draft.skills);
    c.titles(&draft.titles);
    c.coverage(draft);
    let mut positions = Vec::new();
    for (p, position) in draft.positions.iter().enumerate() {
        let Some(entry) = career.entry(&position.entry) else { continue };
        let lines = position
            .lines
            .iter()
            .enumerate()
            .filter_map(|(l, line)| {
                c.line(line, Scope::Position(entry), &format!("positions[{p}].lines[{l}]"))
            })
            .collect();
        positions.push(Position { entry: position.entry.clone(), lines });
    }
    let languages = draft
        .languages
        .iter()
        .enumerate()
        .filter_map(|(i, l)| c.line(l, Scope::Language, &format!("languages[{i}]")))
        .collect();
    if !c.issues.is_empty() {
        return Err(c.issues);
    }
    Ok(Resume {
        positioning: draft.positioning.clone(),
        headline,
        summary,
        skills: draft.skills.clone(),
        positions,
        languages,
        titles: draft.titles.clone(),
        omitted: draft.omitted.clone(),
        order: draft.order.clone(),
    })
}

impl Resume {
    pub fn hash(&self) -> String {
        hash_of(self)
    }

    /// Every line with the entry that it stands under.
    pub fn lines(&self) -> impl Iterator<Item = (Option<&str>, &Line)> {
        self.headline
            .iter()
            .chain(&self.summary)
            .map(|l| (None, l))
            .chain(self.positions.iter().flat_map(|p| p.lines.iter().map(|l| (Some(p.entry.as_str()), l))))
            .chain(self.languages.iter().map(|l| (None, l)))
    }

    /// Back to the form that the agent writes, to be checked again or revised.
    pub fn draft(&self) -> ResumeDraft {
        let line = |l: &Line| LineDraft { text: l.text.clone(), facts: l.facts.clone() };
        ResumeDraft {
            positioning: self.positioning.clone(),
            headline: self.headline.as_ref().map(line),
            summary: self.summary.as_ref().map(line),
            skills: self.skills.clone(),
            positions: self
                .positions
                .iter()
                .map(|p| PositionDraft { entry: p.entry.clone(), lines: p.lines.iter().map(line).collect() })
                .collect(),
            languages: self.languages.iter().map(line).collect(),
            titles: self.titles.clone(),
            omitted: self.omitted.clone(),
            order: self.order.clone(),
        }
    }

    /// Apply a revision and return the whole draft, unchecked.
    pub fn revised(&self, revision: &Revision) -> Result<ResumeDraft, Vec<Issue>> {
        let known: BTreeSet<&str> = self.lines().map(|(_, l)| l.id.as_str()).collect();
        let unknown: Vec<Issue> = revision
            .replace
            .iter()
            .map(|r| &r.line)
            .chain(&revision.remove)
            .filter(|id| !known.contains(id.as_str()))
            .map(|id| Issue::new("unknown_line", id, format!("there is no line {id}")))
            .collect();
        if !unknown.is_empty() {
            return Err(unknown);
        }
        let edit = |l: &Line| -> Option<LineDraft> {
            if revision.remove.contains(&l.id) {
                return None;
            }
            Some(match revision.replace.iter().find(|r| r.line == l.id) {
                Some(r) => LineDraft { text: r.text.clone(), facts: r.facts.clone() },
                None => LineDraft { text: l.text.clone(), facts: l.facts.clone() },
            })
        };
        let mut out = self.draft();
        out.headline = self.headline.as_ref().and_then(edit);
        out.summary = self.summary.as_ref().and_then(edit);
        out.languages = self.languages.iter().filter_map(edit).collect();
        for (position, new) in self.positions.iter().zip(&mut out.positions) {
            new.lines = position.lines.iter().filter_map(edit).collect();
        }
        for addition in &revision.add {
            match out.positions.iter_mut().find(|p| p.entry == addition.entry) {
                Some(position) => position.lines.extend(addition.lines.iter().cloned()),
                None => {
                    out.omitted.retain(|o| o.entry != addition.entry);
                    out.positions.push(addition.clone());
                }
            }
        }
        if let Some(skills) = &revision.skills {
            out.skills.clone_from(skills);
        }
        Ok(out)
    }

    /// Run the editorial rules on the text as it will be printed.
    pub fn lint(&self, career: &Career, app: &Application, today: YearMonth) -> Vec<lint::Finding> {
        let texts: Vec<(String, Role, String, String)> = self
            .lines()
            .map(|(entry, l)| {
                let role = if self.headline.as_ref().is_some_and(|h| h.id == l.id) {
                    Role::Headline
                } else if self.summary.as_ref().is_some_and(|s| s.id == l.id) {
                    Role::Summary
                } else if entry.is_some() {
                    Role::Bullet
                } else {
                    Role::Other
                };
                let text = fill(&l.text, career, today).unwrap_or_else(|_| l.text.clone());
                (l.id.clone(), role, entry.unwrap_or_default().to_string(), text)
            })
            .collect();
        let passages: Vec<Passage<'_>> =
            texts.iter().map(|(id, role, group, text)| Passage { id, role: *role, group, text }).collect();
        lint::lint(&passages, app.lang, &voice_rules(career))
    }
}

/// The person's own rules, with the words to avoid from the approved guide.
pub fn voice_rules(career: &Career) -> lint::Config {
    let mut rules = career.voice.rules.clone();
    if let Some(guide) = &career.voice.guide {
        rules.forbidden.extend(guide.avoid.iter().cloned());
        rules.allowed.extend(guide.prefer.iter().cloned());
    }
    rules
}

/// Hash that ties the approval of one line to its words and to the facts behind it.
pub fn line_hash(career: &Career, lang: Lang, line: &Line) -> String {
    let facts: Vec<_> = line.facts.iter().filter_map(|id| career.fact(id)).map(Fact::hash).collect();
    hash_of(&(lang, &line.text, facts))
}

/// Lines that still need their own approval.
pub fn open_lines<'a>(career: &Career, app: &Application, resume: &'a Resume) -> Vec<&'a Line> {
    resume
        .lines()
        .map(|(_, l)| l)
        .filter(|l| !l.attention.is_empty())
        .filter(|l| {
            let hash = line_hash(career, app.lang, l);
            app.approved_lines.get(&hash).is_none_or(|a| a.hash != hash)
        })
        .collect()
}

/// Translated titles that still need their own approval.
pub fn open_titles<'a>(career: &Career, app: &Application, resume: &'a Resume) -> Vec<&'a TitleDraft> {
    resume
        .titles
        .iter()
        .filter(|t| {
            career.entry(&t.entry).is_none_or(|e| {
                let hash = e.translation_hash(app.lang, &t.title);
                e.translations
                    .get(app.lang.code())
                    .is_none_or(|k| k.title != t.title || k.approval.hash != hash)
            })
        })
        .collect()
}

/// How far the resume has come when it is assembled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// To be read by the person before the approval.
    Preview,
    /// To be sent: every approval must be there and still valid.
    Final,
}

/// Build the printable resume. Every check runs again on the stored data, so an edit made outside the engine
/// cannot reach a document.
pub fn assemble(
    career: &Career,
    app: &Application,
    draft: &Draft,
    today: YearMonth,
    stage: Stage,
) -> Result<PrintDoc, Vec<Issue>> {
    let resume = check(career, app, &draft.resume.draft(), today)?;
    let mut issues = Vec::new();
    if stage == Stage::Final {
        if !career.identity.approved() {
            issues.push(Issue::new("identity_open", "identity", "name and contacts are not confirmed"));
        }
        if !draft.decision.approved(&draft.resume.hash()) {
            issues.push(Issue::new("resume_open", &draft.id, "the person has not approved this text"));
        }
        issues.extend(
            open_lines(career, app, &resume)
                .iter()
                .map(|l| Issue::new("line_open", &l.id, "this line needs its own approval")),
        );
        issues.extend(
            open_titles(career, app, &resume)
                .iter()
                .map(|t| Issue::new("title_open", &t.entry, "this translated title needs its own approval")),
        );
    }
    if !issues.is_empty() {
        return Err(issues);
    }
    let text = |l: &Line| fill(&l.text, career, today).map_err(|m| vec![Issue::new("placeholder", &l.id, m)]);
    let mut sections = Vec::new();
    if let Some(summary) = &resume.summary {
        sections.push(section(SectionKind::Summary, app.lang, vec![Block::Text { text: text(summary)? }]));
    }
    if !resume.skills.is_empty() {
        let blocks = resume
            .skills
            .iter()
            .filter(|g| !g.items.is_empty())
            .map(|g| Block::Keywords {
                label: g.label.trim().trim_end_matches(':').to_string(),
                items: g.items.iter().map(|i| i.term.trim().to_string()).collect(),
            })
            .collect();
        sections.push(section(SectionKind::Skills, app.lang, blocks));
    }
    sections.extend(entry_sections(career, app, &resume, stage, &text)?);
    if !resume.languages.is_empty() {
        let items = resume.languages.iter().map(&text).collect::<Result<_, _>>()?;
        sections.push(section(
            SectionKind::Languages,
            app.lang,
            vec![Block::Keywords { label: String::new(), items }],
        ));
    }
    let order = if resume.order.is_empty() { default_order(app) } else { resume.order.clone() };
    sections.sort_by_key(|s| order.iter().position(|k| *k == s.kind).unwrap_or(usize::MAX));
    Ok(PrintDoc {
        lang: app.lang,
        paper: app.layout.paper,
        template: app.layout.template,
        name: career.identity.name.clone().unwrap_or_default(),
        headline: resume.headline.as_ref().map(text).transpose()?,
        contacts: contact_line(career),
        sections,
        footer: app.layout.footer.clone(),
        created: draft.created.clone(),
    })
}

fn section(kind: SectionKind, lang: Lang, blocks: Vec<Block>) -> Section {
    Section { kind, title: kind.title(lang).to_string(), blocks }
}

fn entry_sections(
    career: &Career,
    app: &Application,
    resume: &Resume,
    stage: Stage,
    text: &dyn Fn(&Line) -> Result<String, Vec<Issue>>,
) -> Result<Vec<Section>, Vec<Issue>> {
    let mut by_kind: BTreeMap<EntryKind, Vec<(&Entry, &Position)>> = BTreeMap::new();
    for position in &resume.positions {
        if let Some(entry) = career.entry(&position.entry) {
            by_kind.entry(entry.kind).or_default().push((entry, position));
        }
    }
    let mut out = Vec::new();
    for (kind, mut entries) in by_kind {
        entries.sort_by_key(|(e, _)| std::cmp::Reverse((sort_end(e), e.start)));
        let mut blocks = Vec::new();
        for (entry, position) in entries {
            let proposed =
                resume.titles.iter().find(|t| t.entry == entry.id).filter(|_| stage == Stage::Preview);
            blocks.push(Block::Entry {
                title: proposed.map_or_else(|| entry.title_in(app.lang).to_string(), |t| t.title.clone()),
                org: entry.org.clone(),
                location: entry.location.clone(),
                dates: dates::print_period(entry.start, entry.end, app.lang),
                bullets: position.lines.iter().map(text).collect::<Result<_, _>>()?,
            });
        }
        out.push(section(kind.section(), app.lang, blocks));
    }
    Ok(out)
}

/// Current positions first, then the most recent end.
fn sort_end(entry: &Entry) -> (bool, Option<YearMonth>) {
    match entry.end {
        Some(dates::End::Present) => (true, None),
        Some(dates::End::On(date)) => (false, Some(date)),
        None => (false, entry.start),
    }
}

fn default_order(app: &Application) -> Vec<SectionKind> {
    use SectionKind::{
        Awards, Certifications, Education, Experience, Languages, Other, Projects, Publications, Skills,
        Summary, Volunteering,
    };
    match app.layout.template {
        crate::print::Template::Technical => {
            vec![
                Summary,
                Skills,
                Experience,
                Projects,
                Certifications,
                Education,
                Publications,
                Awards,
                Languages,
                Volunteering,
                Other,
            ]
        }
        _ => vec![
            Summary,
            Experience,
            Projects,
            Education,
            Certifications,
            Skills,
            Languages,
            Publications,
            Awards,
            Volunteering,
            Other,
        ],
    }
}

fn contact_line(career: &Career) -> Vec<Contact> {
    let id = &career.identity;
    let mut out = Vec::new();
    if let Some(location) = &id.location {
        out.push(Contact { kind: ContactKind::Location, text: location.clone(), href: None });
    }
    if let Some(phone) = &id.phone {
        let digits: String = phone.chars().filter(|c| c.is_ascii_digit() || *c == '+').collect();
        out.push(Contact {
            kind: ContactKind::Phone,
            text: phone.clone(),
            href: Some(format!("tel:{digits}")),
        });
    }
    if let Some(email) = &id.email {
        out.push(Contact {
            kind: ContactKind::Email,
            text: email.clone(),
            href: Some(format!("mailto:{email}")),
        });
    }
    for link in &id.links {
        let text =
            link.trim_start_matches("https://").trim_start_matches("www.").trim_end_matches('/').to_string();
        out.push(Contact { kind: ContactKind::Link, text, href: Some(link.clone()) });
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::testing::{self, NOW, TODAY};

    pub(crate) fn line(text: &str, facts: &[&str]) -> LineDraft {
        LineDraft { text: text.into(), facts: facts.iter().map(|f| (*f).to_string()).collect() }
    }

    pub(crate) fn good() -> ResumeDraft {
        ResumeDraft {
            positioning: "Puts the platform work first.".into(),
            headline: None,
            summary: Some(line(
                "Developer with {{years:all}} years of work on cloud platforms and APIs.",
                &["f1", "f2"],
            )),
            skills: vec![SkillGroup {
                label: "Platforms".into(),
                items: vec![SkillItem { term: "Kubernetes".into(), fact: "f1".into() }],
            }],
            positions: vec![
                PositionDraft {
                    entry: "e1".into(),
                    lines: vec![
                        line("Led 5 people in the move of 40 services to Kubernetes", &["f1"]),
                        line("Cut cloud costs by 30%", &["f3"]),
                    ],
                },
                PositionDraft {
                    entry: "e2".into(),
                    lines: vec![
                        line("Developed REST APIs in Python for the booking platform", &["f2"]),
                        line("Helped the sales team with SQL reports", &["f5"]),
                    ],
                },
            ],
            languages: vec![line("English C1", &["f4"])],
            titles: vec![],
            omitted: vec![],
            order: vec![],
        }
    }

    fn app() -> Application {
        testing::application("t-post")
    }

    fn codes(draft: &ResumeDraft) -> Vec<String> {
        check(&testing::career(), &app(), draft, TODAY)
            .err()
            .unwrap_or_default()
            .into_iter()
            .map(|i| i.code)
            .collect()
    }

    fn with_line(entry: usize, text: &str, facts: &[&str]) -> ResumeDraft {
        let mut d = good();
        d.positions[entry].lines[0] = line(text, facts);
        d
    }

    pub(crate) fn draft_of(resume: Resume) -> Draft {
        Draft {
            id: "d1".into(),
            variant: "balanced".into(),
            created: NOW.into(),
            input: String::new(),
            decision: testing::approved(&resume.hash()),
            resume,
            revisions: 0,
            findings: vec![],
            reviews: vec![],
            notes: vec![],
            render: None,
            final_decision: Decision::default(),
            exported: None,
        }
    }

    #[test]
    fn a_supported_resume_passes() {
        let resume = check(&testing::career(), &app(), &good(), TODAY).unwrap();
        assert_eq!(resume.lines().count(), 6);
        let open = open_lines(&testing::career(), &app(), &resume);
        assert_eq!(open.len(), 1, "only the summary: {open:?}");
    }

    #[test]
    fn invented_claims_never_pass() {
        for (entry, text, facts, code) in [
            (0, "Led 12 people in the move to Kubernetes", &["f1"][..], "number_not_in_facts"),
            (0, "Led 5 people in the move to Kubernetes on AWS", &["f1"], "name_not_in_facts"),
            (0, "Developed REST APIs in Python", &["f2"], "fact_from_elsewhere"),
            (1, "Led the development of REST APIs in Python", &["f2"], "level_above_facts"),
            (1, "Built SQL reports for the sales team", &["f5"], "level_above_facts"),
            (1, "Expert in Python and REST APIs", &["f2"], "degree_not_in_facts"),
            (1, "Developed REST APIs in Python, as at Fabbrica Demo", &["f2"], "other_employer"),
            (0, "Cut cloud costs by 30 people", &["f3"], "number_not_in_facts"),
            (0, "Moved services to Kubernetes", &["f77"], "fact_not_usable"),
            (0, "Moved services to Kubernetes", &[], "facts_missing"),
            (0, "Write to me@example.com about Kubernetes", &["f1"], "contact_in_prose"),
            (
                0,
                "Ha guidato 5 persone nella migrazione dei servizi verso Kubernetes",
                &["f1"],
                "wrong_language",
            ),
        ] {
            let found = codes(&with_line(entry, text, facts));
            assert!(found.contains(&code.to_string()), "{text}: {found:?}");
        }
    }

    #[test]
    fn years_come_from_the_engine() {
        let career = testing::career();
        assert_eq!(fill("{{years:all}} years", &career, TODAY).unwrap(), "3 years");
        assert_eq!(fill("{{years:e1}} years", &career, TODAY).unwrap(), "2 years");
        assert!(fill("{{years:e9}}", &career, TODAY).is_err());
        assert!(fill("{{salary:all}}", &career, TODAY).is_err());
        let mut d = good();
        d.summary = Some(line("Developer with 10 years of work on cloud platforms.", &["f1"]));
        assert!(codes(&d).contains(&"number_not_in_facts".to_string()));
    }

    #[test]
    fn a_job_cannot_disappear_in_silence() {
        let mut d = good();
        d.positions.pop();
        assert_eq!(codes(&d), ["job_missing"]);
        d.omitted.push(Omitted { entry: "e2".into(), reason: "Too old".into() });
        assert!(codes(&d).is_empty());
    }

    #[test]
    fn joined_facts_and_translated_titles_wait_for_the_person() {
        let mut career = testing::career();
        let mut d = with_line(
            0,
            "Led 5 people moving 40 services to Kubernetes and cut cloud costs by 30%",
            &["f1", "f3"],
        );
        d.positions[0].lines.truncate(1);
        let resume = check(&career, &app(), &d, TODAY).unwrap();
        assert!(resume.positions[0].lines[0].attention.contains(&Attention::JoinsFacts));

        career.entries[0].lang = Lang::It;
        career.entries[0].title = "Sviluppatrice Senior".into();
        career.entries[0].decision = testing::approved(&career.entries[0].hash());
        let mut d = good();
        d.titles = vec![TitleDraft { entry: "e1".into(), title: "Head of Development".into() }];
        assert_eq!(check(&career, &app(), &d, TODAY).unwrap_err()[0].code, "title_raised");
        d.titles[0].title = "Senior Developer".into();
        let resume = check(&career, &app(), &d, TODAY).unwrap();
        assert_eq!(open_titles(&career, &app(), &resume).len(), 1);
    }

    #[test]
    fn nothing_prints_without_the_approvals() {
        let career = testing::career();
        let mut app = app();
        let resume = check(&career, &app, &good(), TODAY).unwrap();
        let mut draft = draft_of(resume.clone());
        assert!(assemble(&career, &app, &draft, TODAY, Stage::Preview).is_ok());
        assert_eq!(assemble(&career, &app, &draft, TODAY, Stage::Final).unwrap_err()[0].code, "line_open");
        for l in open_lines(&career, &app.clone(), &resume) {
            let hash = line_hash(&career, app.lang, l);
            app.approved_lines.insert(hash.clone(), testing::approval(&hash));
        }
        let doc = assemble(&career, &app, &draft, TODAY, Stage::Final).unwrap();
        assert_eq!(
            doc.sections.iter().map(|s| s.kind).collect::<Vec<_>>(),
            [SectionKind::Summary, SectionKind::Experience, SectionKind::Skills, SectionKind::Languages]
        );
        assert!(doc.markdown().contains("Developer with 3 years of work"));

        // A line changed on disk after the approval.
        draft.resume.positions[0].lines[1].text = "Cut cloud costs by 80%".into();
        assert_eq!(
            assemble(&career, &app, &draft, TODAY, Stage::Final).unwrap_err()[0].code,
            "number_not_in_facts"
        );
        draft.resume.positions[0].lines[1].text = "Cut costs by 30%".into();
        assert_eq!(assemble(&career, &app, &draft, TODAY, Stage::Final).unwrap_err()[0].code, "resume_open");
    }

    #[test]
    fn a_fact_changed_after_its_approval_blocks_the_resume() {
        let mut career = testing::career();
        let resume = check(&career, &app(), &good(), TODAY).unwrap();
        career.facts[2].statement = "Cut cloud costs by 80%".into();
        let issues = assemble(&career, &app(), &draft_of(resume), TODAY, Stage::Preview).unwrap_err();
        assert_eq!(issues[0].code, "fact_not_usable");
    }

    #[test]
    fn a_revision_changes_only_what_it_names() {
        let resume = check(&testing::career(), &app(), &good(), TODAY).unwrap();
        let id = resume.positions[0].lines[1].id.clone();
        let revision = Revision {
            replace: vec![Replacement {
                line: id,
                text: "Lowered cloud costs by 30%".into(),
                facts: vec!["f3".into()],
            }],
            remove: vec![resume.positions[1].lines[1].id.clone()],
            add: vec![],
            skills: None,
            declined: vec![],
        };
        let new = resume.revised(&revision).unwrap();
        assert_eq!(new.positions[0].lines[1].text, "Lowered cloud costs by 30%");
        assert_eq!(new.positions[1].lines.len(), 1);
        assert_eq!(new.positions[0].lines[0], good().positions[0].lines[0]);
        let unknown = Revision {
            remove: vec!["L99".into()],
            ..Revision { replace: vec![], remove: vec![], add: vec![], skills: None, declined: vec![] }
        };
        assert_eq!(resume.revised(&unknown).unwrap_err()[0].code, "unknown_line");
    }
}
