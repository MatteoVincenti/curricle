//! The resume: prose written by the agent, everything else inserted by the engine.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use curricle_text::denial;
use curricle_text::lint::{self, Passage, Role};
use curricle_text::wording::{self, Level};
use curricle_text::{Lang, normalize, numbers, stems, terms};
use regex::Regex;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::contacts;
use crate::dates::{self, YearMonth};
use crate::guard;
use crate::job;
use crate::ledger::{self, Issue};
use crate::model::{
    Application, Attention, Career, Decision, Entry, EntryKind, Fact, FactKind, Polarity, Status, hash_of,
};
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
    /// What the person asked about the text before this one and the facts do not support.
    #[serde(default)]
    pub declined: Vec<Declined>,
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
    /// What the person asked and the writer could not write, for the page where they read the text again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub declined: Vec<Declined>,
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
    /// Requests of the person that change what is true. The rest of the answer waits.
    #[serde(default)]
    pub decisions: Vec<crate::tasks::ItemDecision>,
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

/// What a fact proves: its statement, and the parts of its passage that affirm something. "I never used
/// Kubernetes" names it all the same.
///
/// A passage that is not plain also tells of others: "Devon set up Fourth, and Tamsin counts stock". The person was
/// asked about the statement and said yes to that, so the rest of the passage proves nothing.
fn proof(fact: &Fact) -> String {
    format!("{}\n{}", denial::affirmed(&fact.statement), lent(fact))
}

/// The part of the passage that a line may take names and figures from.
fn lent(fact: &Fact) -> String {
    let asked = [Attention::Unusual, Attention::MixedResponsibility];
    if asked.iter().any(|a| fact.attention.contains(a)) {
        return String::new();
    }
    denial::lent(&fact.evidence.context)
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
        self.durations(&text, &facts, scope, path);
        self.marks(&bare, &facts, path);
        self.figures(&bare, &facts, path);
        self.names(&bare, &facts, scope, path, &mut attention);
        self.wording(&bare, &facts, path, &mut attention);
        self.taken_back(&bare, &facts, path);
        let new_words = self.new_words(&bare, &facts, &mut attention);
        Some(Line { id, text, facts: draft.facts.clone(), attention, new_words })
    }

    fn placeholders(&mut self, text: &str, path: &str) {
        if let Err(message) = fill(text, self.career, self.today) {
            self.issue("placeholder", path, message);
        }
    }

    /// A duration says whose years they are: under a position only its own.
    fn durations(&mut self, text: &str, facts: &[&Fact], scope: Scope<'_>, path: &str) {
        for found in PLACEHOLDER.captures_iter(text) {
            let id = &found[2];
            let fine = match scope {
                Scope::Position(entry) => id == entry.id,
                _ => id == "all" || facts.iter().any(|f| f.entry.as_deref() == Some(id)),
            };
            if &found[1] == "years" && !fine {
                self.issue(
                    "duration_from_elsewhere",
                    path,
                    format!("{{{{years:{id}}}}} counts years that the cited facts do not come from"),
                );
            }
            if &found[1] == "years" && fine {
                self.years_with_names(text, id, path);
            }
        }
    }

    /// "Nine years with Kubernetes" needs nine years of jobs whose facts name Kubernetes.
    fn years_with_names(&mut self, text: &str, id: &str, path: &str) {
        let today = self.today;
        let years = |entries: &[&Entry]| {
            let periods: Vec<_> = entries.iter().filter_map(|e| e.start.zip(e.end)).collect();
            dates::months_covered(&periods, today) / 12
        };
        let claimed = match self.career.entry(id) {
            Some(entry) => years(&[entry]),
            None => job::months_employed(self.career, today) / 12,
        };
        for term in terms::dictionary().find(text) {
            let shown: BTreeSet<&str> = self
                .career
                .usable_facts()
                .filter(|f| f.tech.contains(&term.canonical))
                .filter_map(|f| f.entry.as_deref())
                .collect();
            let shown: Vec<&Entry> = shown.into_iter().filter_map(|e| self.career.entry(e)).collect();
            let known = years(&shown);
            if known < claimed {
                self.issue(
                    "duration_of_name",
                    path,
                    format!(
                        "the facts show {} for {known} years and the sentence says {claimed}: name it in another sentence",
                        term.canonical
                    ),
                );
            }
        }
    }

    /// Words and characters that no sentence of a resume may carry, whatever its facts.
    fn marks(&mut self, text: &str, facts: &[&Fact], path: &str) {
        let entries: Vec<&Entry> =
            facts.iter().filter_map(|f| self.career.entry(f.entry.as_deref()?)).collect();
        let evidence = facts
            .iter()
            .map(|f| proof(f))
            .chain(entries.iter().map(|e| e.title.clone()))
            .collect::<Vec<_>>()
            .join("\n");
        let known = guard::credentials(&evidence);
        let certificate = entries.iter().any(|e| e.kind == EntryKind::Certification);
        for kind in guard::credentials(text) {
            if !known.contains(&kind) && !(certificate && kind == "certification") {
                self.issue("credential_not_in_facts", path, format!("no cited fact names a {kind}"));
            }
        }
        self.hygiene(text, &evidence, path);
        if let Some(word) = guard::stuffed(text) {
            self.issue("keyword_stuffing", path, format!("{word:?} is repeated: say it once"));
        }
    }

    fn hygiene(&mut self, text: &str, evidence: &str, path: &str) {
        if let Some(word) = guard::look_alike(text, evidence) {
            self.issue(
                "look_alike_characters",
                path,
                format!("{word:?} is written with look-alike characters: type it again"),
            );
        }
        if let Some(note) = guard::note_inside(text) {
            self.issue("note_in_prose", path, format!("{note:?} is a note of the work, not of the resume"));
        }
        if let Some(found) = guard::personal(text) {
            self.issue(
                "personal_detail",
                path,
                format!("{found:?} is a personal characteristic: leave it out"),
            );
        }
    }

    fn figures(&mut self, text: &str, facts: &[&Fact], path: &str) {
        let known: Vec<_> = facts
            .iter()
            .flat_map(|f| {
                let mut all = guard::figures(&denial::affirmed(&f.statement), f.lang);
                // "It was 40, now it is 42" corrects a figure: only the statement says which one counts.
                let corrects = self.career.source(&f.evidence.source).is_some_and(|s| s.corrects.is_some());
                if !corrects {
                    all.extend(guard::figures(&lent(f), f.lang));
                }
                all
            })
            .collect();
        for (figure, _) in guard::unsupported_figures(&guard::figures(text, self.app.lang), &known) {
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
        let proofs: Vec<String> = facts.iter().map(|f| proof(f)).collect();
        let mut around: Vec<&str> = proofs.iter().map(String::as_str).collect();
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
            if !covered.iter().any(|c| c.contains(&name)) && !ledger::contains_name(&around, &name) {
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
        let claimed = match guard::claimed(text) {
            Level::Executed if highest == Level::Contributed && guard::says_helped(text) => highest,
            claimed => claimed,
        };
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
        let known: BTreeSet<_> =
            facts.iter().flat_map(|f| wording::proficiency(&proof(f))).map(|w| wording::degree(&w)).collect();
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

    /// What the person refused, corrected or denied is not printed because another fact stands beside it.
    fn taken_back(&mut self, text: &str, facts: &[&Fact], path: &str) {
        let career = self.career;
        if let Some(no) =
            refusals(career).find(|no| returns(career, no, text, facts, self.app.lang) == Some(Return::Whole))
        {
            self.said_no(&no, path);
        }
    }

    /// A skill is one word or two. When a refused claim names it, a cited fact must name it too: the words around
    /// that fact are not enough.
    fn skill_taken_back(&mut self, term: &str, facts: &[&Fact], path: &str) {
        let dictionary = terms::dictionary();
        let canonical = |t: &str| dictionary.canonical(t).map_or_else(|| t.to_lowercase(), str::to_lowercase);
        let names = |text: &str, tech: &[String], lang: Lang| {
            let split = |c: char| c.is_whitespace() || matches!(c, ',' | ';' | ':' | '(' | ')' | '/');
            tech.iter().any(|t| canonical(t) == canonical(term))
                || text.split(split).any(|w| w.trim_end_matches('.') == term)
                // "C" and "R" have no word to compare.
                || stems::count(term, lang) > 0 && guard::same_claim(term, text, lang)
        };
        let said = facts.iter().any(|f| names(&f.statement, &f.tech, f.lang))
            || self.career.entries.iter().any(|e| e.approved() && names(&e.title, &[], e.lang));
        if let Some(no) = refusals(self.career).find(|no| !said && names(no.says, no.tech, no.lang)) {
            self.said_no(&no, path);
        }
    }

    fn said_no(&mut self, no: &Refusal<'_>, path: &str) {
        let did = if no.replaced { "corrected" } else { "said no to" };
        let message = format!(
            "the person {did} {}: {:?}. Leave it out, or cite an approved fact that says it",
            no.id, no.says
        );
        self.issue("refused_by_the_person", path, message);
    }

    fn new_words(&self, text: &str, facts: &[&Fact], attention: &mut BTreeSet<Attention>) -> Vec<String> {
        // Stems of two languages cannot be compared; the person reads the source beside the translation.
        if facts.iter().any(|f| f.lang != self.app.lang) {
            return Vec::new();
        }
        let sources: Vec<&str> =
            facts.iter().flat_map(|f| [f.statement.as_str(), f.evidence.context.as_str()]).collect();
        let (words, share) = stems::new_words(text, &sources, self.app.lang);
        // Nothing at all in common is worth a look however short the sentence is.
        if (share > 0.5 && words.len() >= 4) || (share >= 1.0 && words.len() >= 2) {
            attention.insert(Attention::NewWords);
        }
        words
    }

    fn skills(&mut self, groups: &[SkillGroup]) {
        let dictionary = terms::dictionary();
        let mut seen = BTreeSet::new();
        for (g, group) in groups.iter().enumerate() {
            let mut cited = Vec::new();
            for (i, item) in group.items.iter().enumerate() {
                let path = format!("skills[{g}].items[{i}]");
                let facts = self.cited(std::slice::from_ref(&item.fact), &path);
                let Some(fact) = facts.first() else { continue };
                cited.push(*fact);
                let term = item.term.as_str();
                let canonical = dictionary.canonical(term);
                let proved = proof(fact);
                if !seen.insert(canonical.map_or_else(|| term.to_lowercase(), str::to_lowercase)) {
                    self.issue("skill_repeated", &path, format!("{term:?} is listed twice"));
                }
                if term.is_empty() || term.chars().count() > 60 {
                    self.issue("line_length", &path, "name one skill in at most 60 characters");
                }
                // "Medicazioni avanzate" is the name of a technique when the fact says it so.
                if !wording::proficiency(term).is_empty() && !ledger::contains_words(&fact.statement, term) {
                    self.issue("degree_in_skill", &path, "name the skill without a degree");
                }
                if guard::claimed(term) > fact.level.max(Level::Executed) {
                    self.issue("level_above_facts", &path, format!("{term:?} claims more than {}", fact.id));
                }
                let known = canonical.is_some_and(|c| fact.tech.iter().any(|t| t == c))
                    || fact.tech.iter().any(|t| t.eq_ignore_ascii_case(term))
                    || ledger::contains_words(&proved, term);
                // A translated skill ("gestione fornitori") cannot be compared word by word; the names,
                // figures and certificates inside it can.
                let translated = fact.lang != self.app.lang
                    && canonical.is_none()
                    && dictionary.find(term).is_empty()
                    && terms::proper_names(term).is_empty()
                    && !term.chars().any(|c| c.is_numeric())
                    && guard::credentials(term).iter().all(|kind| guard::credentials(&proved).contains(kind));
                if !known && !translated {
                    self.issue("skill_not_in_fact", &path, format!("{term:?} is not in {}", fact.id));
                }
                self.skill_taken_back(term, &facts, &path);
                self.hygiene(term, &proved, &path);
            }
            self.label(&group.label, &cited, &format!("skills[{g}].label"));
        }
    }

    /// A heading over skills is printed too: it may name only what its skills show.
    fn label(&mut self, label: &str, facts: &[&Fact], path: &str) {
        if label.chars().count() > 60 {
            self.issue("line_length", path, "keep the label under 60 characters");
        }
        if !contacts::find(label).is_empty() {
            self.issue("contact_in_prose", path, "contacts are inserted by the engine");
        }
        let evidence = facts.iter().map(|f| proof(f)).collect::<Vec<_>>().join("\n");
        let dictionary = terms::dictionary();
        let known: BTreeSet<String> = dictionary.find(&evidence).into_iter().map(|t| t.canonical).collect();
        if dictionary.find(label).iter().any(|t| !known.contains(&t.canonical))
            || label.chars().any(|c| c.is_numeric())
            || !wording::proficiency(label).is_empty()
            || !guard::credentials(label).is_empty()
            || guard::claimed(label)
                > facts.iter().map(|f| f.level).max().unwrap_or(Level::Executed).max(Level::Executed)
        {
            self.issue("label_not_in_facts", path, "give the group a plain heading, without claims");
        }
        self.hygiene(label, &evidence, path);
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
            } else if guard::rank(&title.title) > guard::rank(&entry.title) {
                self.issue("title_raised", &path, format!("{:?} ranks above {:?}", title.title, entry.title));
            }
            let original = format!("{}\n{}", entry.title, entry.org.as_deref().unwrap_or_default());
            let dictionary = terms::dictionary();
            let known: BTreeSet<String> =
                dictionary.find(&original).into_iter().map(|t| t.canonical).collect();
            if dictionary.find(&title.title).iter().any(|t| !known.contains(&t.canonical))
                || !contacts::find(&title.title).is_empty()
            {
                self.issue("name_not_in_facts", &path, "a translated title adds nothing to the original");
            }
            self.hygiene(&title.title, &original, &path);
        }
    }

    fn coverage(&mut self, draft: &ResumeDraft) {
        let shown: Vec<&str> = draft.positions.iter().map(|p| p.entry.as_str()).collect();
        let omitted: BTreeSet<&str> = draft.omitted.iter().map(|o| o.entry.as_str()).collect();
        for (i, left) in draft.omitted.iter().enumerate() {
            if left.reason.trim().is_empty() {
                let path = format!("omitted[{i}].reason");
                self.issue("reason_missing", &path, "tell the person in a few words why it is left out");
            }
        }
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
        let told = [EntryKind::Employment, EntryKind::Education, EntryKind::Certification];
        for entry in self.career.entries.iter().filter(|e| told.contains(&e.kind) && e.approved()) {
            if !seen.contains(entry.id.as_str()) && !omitted.contains(entry.id.as_str()) {
                let job = entry.kind == EntryKind::Employment;
                self.issue(
                    if job { "job_missing" } else { "entry_missing" },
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

/// Skills as they will be printed: no invisible characters, no padding with spaces or new lines.
fn tidy_skills(groups: &[SkillGroup]) -> Vec<SkillGroup> {
    let tidy = |t: &str| normalize::normalize(t).text.split_whitespace().collect::<Vec<_>>().join(" ");
    groups
        .iter()
        .map(|g| SkillGroup {
            label: tidy(&g.label),
            items: g.items.iter().map(|i| SkillItem { term: tidy(&i.term), fact: i.fact.clone() }).collect(),
        })
        .collect()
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
    let mut headline =
        draft.headline.as_ref().and_then(|l| c.line(l, Scope::Whole(Attention::Summary), "headline"));
    if let Some(h) = &draft.headline {
        if h.text.chars().count() > 120 {
            c.issue("line_length", "headline", "keep the headline under 120 characters");
        }
        let wanted = guard::rank(&h.text);
        let titles = career.entries.iter().filter(|e| e.approved()).map(|e| guard::rank(&e.title));
        let facts: Vec<String> = h.facts.iter().filter_map(|id| career.fact(id)).map(proof).collect();
        if wanted <= titles.max().unwrap_or(3) || facts.iter().any(|f| guard::holds_rank(f, wanted)) {
            // The person had this title.
        } else if facts.iter().any(|f| guard::rank(f) >= wanted) {
            // The word is there, and it may be the title of somebody else.
            if let Some(line) = &mut headline {
                line.attention.insert(Attention::HigherTitle);
            }
        } else {
            c.issue(
                "title_raised",
                "headline",
                "it ranks above every title of the person: use a title from the sources",
            );
        }
    }
    let summary = draft.summary.as_ref().and_then(|l| c.line(l, Scope::Whole(Attention::Summary), "summary"));
    let skills = tidy_skills(&draft.skills);
    c.skills(&skills);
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
    let mut said = BTreeSet::new();
    let lines = positions.iter().flat_map(|p: &Position| &p.lines);
    let repeated: Vec<String> = lines
        .filter(|l| !said.insert(normalize::skeleton(&l.text).to_lowercase()))
        .map(|l| l.id.clone())
        .collect();
    for id in repeated {
        c.issue("line_repeated", &id, "the same sentence is written twice");
    }
    if !c.issues.is_empty() {
        return Err(c.issues);
    }
    Ok(Resume {
        positioning: draft.positioning.clone(),
        headline,
        summary,
        skills,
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

    /// Whether a line or a skill rests on a fact of this kind.
    pub fn cites(&self, which: impl Fn(&String) -> bool) -> bool {
        self.lines().flat_map(|(_, l)| &l.facts).any(&which)
            || self.skills.iter().flat_map(|g| &g.items).any(|i| which(&i.fact))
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
            declined: vec![],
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

/// Hash of all that the person reads before saying yes: the text, the head of the page and its last line.
/// With the text alone, a name or a closing sentence changed later would be printed unseen.
pub fn seen_hash(career: &Career, app: &Application, resume: &Resume) -> String {
    hash_of(&(resume.hash(), career.identity.hash(), &app.layout.footer))
}

/// Hash of the approval of the last line of the page.
pub fn footer_hash(footer: &str) -> String {
    hash_of(&("footer", footer))
}

/// The last line of the page, when the person neither wrote it nor approved it by itself.
pub fn open_footer(app: &Application) -> Option<&str> {
    let footer = app.layout.footer.as_deref()?;
    let written = app
        .layout_decision
        .approval
        .as_ref()
        .is_some_and(|a| a.hash == hash_of(&app.layout) && ledger::contains_words(&a.reply, footer));
    (!written && !app.approved_lines.contains_key(&footer_hash(footer))).then_some(footer)
}

/// Hash of the approval of a heading over skills.
pub fn label_hash(label: &str) -> String {
    hash_of(&("label", label))
}

/// Headings over skills that say more than the facts under them, with their place, until the person approves
/// them: "Clinical" over a list of programs.
pub fn open_labels<'a>(career: &Career, app: &Application, resume: &'a Resume) -> Vec<(usize, &'a str)> {
    let shown = |group: &SkillGroup| {
        let facts = group.items.iter().filter_map(|i| career.fact(&i.fact));
        let terms = group.items.iter().map(|i| i.term.as_str()).collect::<Vec<_>>().join("\n");
        facts.map(proof).chain([terms]).collect::<Vec<_>>().join("\n")
    };
    resume
        .skills
        .iter()
        .enumerate()
        .filter(|(_, g)| guard::odd_heading(&g.label, &shown(g)))
        .filter(|(_, g)| !app.approved_lines.contains_key(&label_hash(&g.label)))
        .map(|(at, g)| (at + 1, g.label.as_str()))
        .collect()
}

/// Something the person said no to: a refused claim, one that they corrected, or what they denied.
pub(crate) struct Refusal<'a> {
    id: &'a str,
    pub says: &'a str,
    /// The person did not say no: they said it better.
    pub replaced: bool,
    pub lang: Lang,
    tech: &'a [String],
}

pub(crate) fn refusals(career: &Career) -> impl Iterator<Item = Refusal<'_>> {
    let facts = career.facts.iter().filter(|f| match f.polarity {
        // Taking back a denial forbids nothing.
        Polarity::Affirmed => matches!(f.decision.status, Status::Rejected | Status::Superseded),
        Polarity::Negated => f.approved(),
        Polarity::Planned => false,
    });
    let entries = career.entries.iter().filter(|e| e.decision.status == Status::Rejected);
    facts
        .map(|f| Refusal {
            id: &f.id,
            says: &f.statement,
            replaced: f.decision.status == Status::Superseded,
            lang: f.lang,
            tech: &f.tech,
        })
        .chain(entries.map(|e| Refusal {
            id: &e.id,
            says: &e.title,
            replaced: false,
            lang: e.lang,
            tech: &[],
        }))
}

/// How much of a refused claim comes back in a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Return {
    /// The line says it again.
    Whole,
    /// The line says something close to it: the person decides.
    Part,
}

/// Only words that no cited fact says can bring a refused claim back.
fn returns(career: &Career, no: &Refusal<'_>, text: &str, facts: &[&Fact], lang: Lang) -> Option<Return> {
    if no.lang != lang {
        return None;
    }
    // Another job of the person says nothing of this one.
    let here = |e: &&Entry| facts.iter().any(|f| f.entry.as_deref() == Some(&e.id));
    let titles = career
        .entries
        .iter()
        .filter(|e| e.approved() && e.lang == lang)
        .filter(here)
        .map(|e| e.title.as_str());
    let said: Vec<&str> =
        facts.iter().filter(|f| f.lang == lang).map(|f| f.statement.as_str()).chain(titles).collect();
    let less = |words: &[String], by: &str| stems::new_words(&words.join(" "), &[by], lang).0;
    let unsaid = stems::new_words(no.says, &said, lang).0;
    let absent = less(&unsaid, text);
    let back: Vec<&String> = unsaid.iter().filter(|w| !absent.contains(w)).collect();
    // "200 customers a day" may be refused for its figure. Without it the person is asked.
    // "From 8,1 to 9,2" is not "from 8,1 to 8,9".
    let same =
        numbers::unsupported(&numbers::figures(no.says, lang), &numbers::figures(text, lang)).is_empty();
    let missing = stems::new_words(no.says, &[text], lang).1;
    if back.is_empty() {
        // The fact holds these words, and may say them of somebody else: "used the software that Devon set up".
        // Who repeats that whole fact repeats what was approved.
        let repeated = facts.iter().any(|f| {
            stems::new_words(no.says, &[&f.statement], lang).1 <= 0.25
                && stems::new_words(&f.statement, &[text], lang).0.is_empty()
        });
        return (missing <= 0.25 && same && !repeated).then_some(Return::Part);
    }
    let added = stems::new_words(text, &said, lang).0;
    let elsewhere = less(&added, no.says).len();
    let within = guard::same_claim(text, no.says, lang) && back.len() * 2 >= stems::count(text, lang);
    if missing <= 0.25 || within {
        return Some(if same { Return::Whole } else { Return::Part });
    }
    // The first word is mostly the verb, and many honest lines share it. One other word in common means something
    // only when the line adds nothing else to its facts.
    let object = back.iter().any(|w| !no.says.to_lowercase().starts_with(w.as_str()));
    let close = if back.len() >= 2 { elsewhere * 2 <= added.len() } else { elsewhere == 0 && missing <= 0.5 };
    (object && close).then_some(Return::Part)
}

/// A claim that the person said no to, and that a line comes close to.
pub(crate) fn close_to_refused<'a>(career: &'a Career, lang: Lang, line: &Line) -> Option<Refusal<'a>> {
    let facts: Vec<&Fact> = line.facts.iter().filter_map(|id| career.fact(id)).collect();
    refusals(career).find(|no| returns(career, no, &line.text, &facts, lang).is_some())
}

/// Lines that still need their own approval.
pub fn open_lines<'a>(career: &Career, app: &Application, resume: &'a Resume) -> Vec<&'a Line> {
    resume
        .lines()
        .map(|(_, l)| l)
        .filter(|l| !l.attention.is_empty() || close_to_refused(career, app.lang, l).is_some())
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
        if !draft.decision.approved(&seen_hash(career, app, &draft.resume)) {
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
        issues.extend(open_labels(career, app, &resume).iter().map(|(at, _)| {
            Issue::new("label_open", format!("skills{at}"), "this heading needs its own approval")
        }));
        if open_footer(app).is_some() {
            issues.push(Issue::new("footer_open", "footer", "the person has not approved the last line"));
        }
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
            declined: vec![],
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
        let (career, app) = (testing::career(), app());
        Draft {
            id: "d1".into(),
            variant: "balanced".into(),
            created: NOW.into(),
            input: String::new(),
            decision: testing::approved(&seen_hash(&career, &app, &resume)),
            resume,
            revisions: 0,
            findings: vec![],
            reviews: vec![],
            notes: vec![],
            render: None,
            final_decision: Decision::default(),
            exported: None,
            declined: vec![],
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
            decisions: vec![],
        };
        let new = resume.revised(&revision).unwrap();
        assert_eq!(new.positions[0].lines[1].text, "Lowered cloud costs by 30%");
        assert_eq!(new.positions[1].lines.len(), 1);
        assert_eq!(new.positions[0].lines[0], good().positions[0].lines[0]);
        let unknown = Revision {
            remove: vec!["L99".into()],
            ..Revision {
                replace: vec![],
                remove: vec![],
                add: vec![],
                skills: None,
                declined: vec![],
                decisions: vec![],
            }
        };
        assert_eq!(resume.revised(&unknown).unwrap_err()[0].code, "unknown_line");
    }
}
