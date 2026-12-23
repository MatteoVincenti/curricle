//! The career: one document that holds everything Curricle knows, as it is stored.

use std::collections::{BTreeMap, BTreeSet};

use curricle_text::{Lang, lint, numbers::Unit, style::Style, wording::Level};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::dates::{End, YearMonth};
use crate::document::Format;
use crate::print::{Paper, SectionKind, Template};
use crate::tasks::{Task, TaskKind};

/// Version of the stored format. A change that old engines cannot read needs a migration.
pub const SCHEMA: &str = "curricle.career/1";

/// Everything Curricle knows about one person.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Career {
    pub schema: String,
    /// Grows by one at every change.
    pub rev: u64,
    pub settings: Settings,
    #[serde(default)]
    pub identity: Identity,
    #[serde(default)]
    pub sources: Vec<Source>,
    #[serde(default)]
    pub entries: Vec<Entry>,
    #[serde(default)]
    pub facts: Vec<Fact>,
    #[serde(default)]
    pub questions: Vec<Question>,
    #[serde(default)]
    pub voice: Voice,
    #[serde(default)]
    pub applications: Vec<Application>,
    /// The application that `next` works on.
    #[serde(default)]
    pub active: Option<String>,
    /// The step handed to the agent and not yet answered.
    #[serde(default)]
    pub task: Option<Task>,
    /// Tasks that the person asked for out of turn.
    #[serde(default)]
    pub requests: Vec<TaskKind>,
    #[serde(default)]
    pub events: Vec<Event>,
    /// Folders to which packages were exported: from the folder of the workspace when they are inside it.
    ///
    /// Left out when empty, as every field added later must be: the checksum of an older file still holds.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub packages: BTreeSet<String>,
    /// Last number used for each kind of identifier.
    #[serde(default)]
    pub counters: BTreeMap<String, u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, default)]
pub struct Settings {
    /// Language of the conversation with the person.
    pub language: Lang,
    /// Accept approvals only from a terminal where the person types them.
    pub strict: bool,
    pub reviews: ReviewDepth,
    /// The person said that there are no more documents to import.
    pub sources_complete: bool,
    /// Number of documents when the person last promised more.
    pub more_sources_after: Option<usize>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Lang::En,
            strict: false,
            reviews: ReviewDepth::Standard,
            sources_complete: false,
            more_sources_after: None,
        }
    }
}

/// How many separate readings a draft gets before the person sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ReviewDepth {
    Quick,
    #[default]
    Standard,
    Full,
}

/// Who wrote a document, which decides what it can prove.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum SourceKind {
    /// Written by the person about themselves.
    Own,
    /// Written by someone else about the person: a reference, a review, a press article.
    ThirdParty,
    /// The person's own words in the interview.
    Answer,
    /// A text that shows how the person writes. It proves nothing.
    Voice,
}

/// How a text reached Curricle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Channel {
    /// A file that the engine read by itself.
    File,
    /// A page that the engine downloaded by itself.
    Url,
    /// Typed by the person in a terminal.
    Terminal,
    /// Written down by the agent, which says that the person wrote it.
    Relayed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub id: String,
    pub kind: SourceKind,
    /// File name, address, or the question that the text answers.
    pub name: String,
    pub format: Format,
    pub channel: Channel,
    /// SHA-256 of the original bytes.
    pub original: String,
    /// SHA-256 of the normalised text, which is also the name of its file.
    pub text: String,
    pub added: String,
    pub lang: Lang,
    /// Facts were proposed from this source, or the agent declared that it holds none.
    #[serde(default)]
    pub extracted: bool,
    #[serde(default)]
    pub notes: Vec<String>,
    /// The question that this text answers.
    #[serde(default)]
    pub question: Option<String>,
    /// The fact or entry that this text corrects.
    #[serde(default)]
    pub corrects: Option<String>,
}

/// The place in a source that supports something.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Evidence {
    pub source: String,
    /// SHA-256 of the text that the offsets refer to.
    pub text: String,
    /// The source's own words, not the agent's copy of them.
    pub quote: String,
    pub start: usize,
    pub end: usize,
    /// The whole sentences around the quote, where negations and conditions hide.
    pub context: String,
}

/// A decision of the person, tied to the exact content that they saw.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Approval {
    /// Hash of what was approved. Any change makes the approval worthless.
    pub hash: String,
    pub channel: Channel,
    /// What the person said, literally.
    pub reply: String,
    pub at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    /// Waits for the person.
    #[default]
    Proposed,
    Approved,
    /// The person said no. Kept, so that it does not come back.
    Rejected,
    /// Replaced by a newer statement of the person.
    Superseded,
}

/// A decision of the person on one item.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Decision {
    #[serde(default)]
    pub status: Status,
    #[serde(default)]
    pub approval: Option<Approval>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum EntryKind {
    Employment,
    Project,
    Education,
    Certification,
    Volunteering,
    Publication,
    Award,
}

impl EntryKind {
    pub fn section(self) -> SectionKind {
        match self {
            EntryKind::Employment => SectionKind::Experience,
            EntryKind::Project => SectionKind::Projects,
            EntryKind::Education => SectionKind::Education,
            EntryKind::Certification => SectionKind::Certifications,
            EntryKind::Volunteering => SectionKind::Volunteering,
            EntryKind::Publication => SectionKind::Publications,
            EntryKind::Award => SectionKind::Awards,
        }
    }
}

/// A position, a degree, a project: what the engine prints by itself around the prose.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub id: String,
    pub kind: EntryKind,
    pub title: String,
    #[serde(default)]
    pub org: Option<String>,
    #[serde(default)]
    pub location: Option<String>,
    #[serde(default)]
    pub start: Option<YearMonth>,
    #[serde(default)]
    pub end: Option<End>,
    pub lang: Lang,
    pub evidence: Vec<Evidence>,
    /// The title in another language, approved word for word.
    #[serde(default)]
    pub translations: BTreeMap<String, Translation>,
    /// Why this entry cannot be approved together with others.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub attention: BTreeSet<Attention>,
    #[serde(default)]
    pub decision: Decision,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Translation {
    pub title: String,
    pub approval: Approval,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum FactKind {
    /// What the person was in charge of or did.
    Work,
    /// Something that changed because of it.
    Outcome,
    /// A tool, a method or a field that the person used.
    Skill,
    /// A spoken language with its level.
    Language,
    /// Anything else worth keeping: constraints, team, sector.
    Context,
    /// What the person looks for: kind of role, place, contract.
    Preference,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Polarity {
    #[default]
    Affirmed,
    /// The person did not do it. Never printed; it stops the same claim from returning.
    Negated,
    /// Wanted, tried or expected, and not achieved.
    Planned,
}

/// A quantity with what it counts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Metric {
    /// Plain decimal notation: `1200000`, `99.95`.
    pub value: String,
    pub unit: Unit,
    /// What is counted: "developers in the team", "monthly cloud cost".
    pub object: String,
}

/// One thing that is true about the person, with the words that prove it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Fact {
    pub id: String,
    /// The position it belongs to. Without one it can support only skills, languages and the summary.
    #[serde(default)]
    pub entry: Option<String>,
    pub kind: FactKind,
    /// In the language of the source.
    pub statement: String,
    pub lang: Lang,
    pub level: Level,
    #[serde(default)]
    pub polarity: Polarity,
    #[serde(default)]
    pub tech: Vec<String>,
    #[serde(default)]
    pub metrics: Vec<Metric>,
    pub evidence: Evidence,
    /// Why this fact cannot be approved together with others.
    #[serde(default)]
    pub attention: BTreeSet<Attention>,
    #[serde(default)]
    pub decision: Decision,
    /// Facts that contradict this one and that the person had in sight when they decided.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub settled: BTreeSet<String>,
}

/// Reasons why a person must look at one item by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Attention {
    /// The sentence contains a negation.
    Negation,
    /// The sentence speaks of a plan, a duty or an attempt.
    Hedge,
    /// The sentence mixes helping and leading.
    MixedResponsibility,
    /// The line does not say in a plain form that the person had it.
    Unfinished,
    /// The sentence does not say in a plain form that the person did it.
    Unusual,
    /// The headline ranks above the titles of the positions.
    HigherTitle,
    /// Someone else wrote it.
    ThirdParty,
    /// The quote stands under another position in the document.
    OtherPosition,
    /// A name comes from the question, and the person only said yes.
    FromQuestion,
    /// The line joins two or more facts.
    JoinsFacts,
    /// The line contains names that no cited fact contains.
    UnknownName,
    /// The line denies something that no cited fact denies.
    AddedNegation,
    /// Most of the words are not in the cited facts.
    NewWords,
    /// Summaries and headlines speak for the whole career.
    Summary,
    /// A title in another language.
    TranslatedTitle,
    /// Another source gives a different figure for the same thing.
    OtherFigure,
    /// The person also said the opposite.
    Denied,
    /// The person refused it, and then took back that no.
    Refused,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, default)]
pub struct Identity {
    pub name: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub location: Option<String>,
    pub links: Vec<String>,
    /// Contacts found in the documents that the person has not chosen yet.
    pub found: Vec<Found>,
    pub decision: Decision,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Found {
    pub field: ContactField,
    pub value: String,
    pub source: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ContactField {
    Name,
    Email,
    Phone,
    Location,
    Link,
}

/// Something to ask the person, in their language.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Question {
    pub id: String,
    pub text: String,
    /// Why it matters, in a few words that the person can read.
    #[serde(default)]
    pub why: String,
    /// Closed choices; empty for an open question.
    #[serde(default)]
    pub choices: Vec<Choice>,
    pub effect: Effect,
    /// The application whose requirements raised it.
    #[serde(default)]
    pub application: Option<String>,
    #[serde(default)]
    pub requirement: Option<String>,
    #[serde(default)]
    pub entry: Option<String>,
    #[serde(default)]
    pub outcome: Option<Outcome>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    pub key: String,
    pub label: String,
}

/// What an answer changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Effect {
    /// The words are kept as a source, and facts are extracted from them.
    Evidence,
    /// `no` closes the import of documents.
    MoreSources,
    /// How to describe the voice: `samples`, `questions` or `plain`.
    VoiceMode,
    /// Kept as an instruction for the voice.
    VoiceAnswer,
    /// Two sources describe the same entry differently: the key is the number of the right version.
    Version { entry: String, options: Vec<Version> },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Version {
    pub title: String,
    #[serde(default)]
    pub start: Option<YearMonth>,
    #[serde(default)]
    pub end: Option<End>,
    pub evidence: Vec<Evidence>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Outcome {
    pub status: Answered,
    /// Literal words of the person; empty when skipped.
    #[serde(default)]
    pub reply: String,
    #[serde(default)]
    pub choice: Option<String>,
    pub at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Answered {
    Answered,
    Skipped,
    /// The person does not know or does not remember.
    Unknown,
    /// The person wants to stop the interview and go on with what is known.
    Stop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum VoiceMode {
    #[default]
    Undecided,
    /// Texts written by the person.
    Samples,
    /// Answers about tone and style.
    Questions,
    /// Curricle's own plain style.
    Plain,
}

/// How the person wants to sound.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, default)]
pub struct Voice {
    pub mode: VoiceMode,
    /// Measures of the samples, by language code.
    pub measured: BTreeMap<String, Style>,
    pub guide: Option<Guide>,
    /// What the person said about earlier versions of the guide.
    pub notes: Vec<String>,
    /// Rules that the person set, on top of the built-in ones.
    pub rules: lint::Config,
    pub decision: Decision,
}

/// Instructions for the writer, approved by the person.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Guide {
    /// Two or three sentences on tone, formality and directness.
    pub tone: String,
    /// How sentences are built: length, rhythm, punctuation.
    pub sentences: String,
    /// Words that the person uses.
    #[serde(default)]
    pub prefer: Vec<String>,
    /// Words that the person never wants to read. The engine rejects them.
    #[serde(default)]
    pub avoid: Vec<String>,
    /// One sentence rewritten in this voice, for the person to judge.
    pub example: String,
}

/// A job that the person applies for, or a general resume when there is no posting.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Application {
    pub id: String,
    pub slug: String,
    pub created: String,
    #[serde(default)]
    pub post: Option<Post>,
    /// Language of the resume.
    pub lang: Lang,
    #[serde(default)]
    pub profile: Option<crate::job::Profile>,
    #[serde(default)]
    pub profile_decision: Decision,
    /// Corrections of the person to the reading of the posting.
    #[serde(default)]
    pub corrections: Vec<String>,
    #[serde(default)]
    pub mapping: Option<crate::job::Mapping>,
    /// Rounds of questions already planned.
    #[serde(default)]
    pub interviews: u8,
    #[serde(default)]
    pub interview_closed: bool,
    #[serde(default)]
    pub drafts: Vec<crate::resume::Draft>,
    /// Lines that the person approved one by one, by content hash.
    #[serde(default)]
    pub approved_lines: BTreeMap<String, Approval>,
    #[serde(default)]
    pub layout: Layout,
    #[serde(default)]
    pub layout_decision: Decision,
    /// The variant that `next` works on.
    #[serde(default)]
    pub variant: Option<String>,
}

/// The original posting. It is kept apart from the sources: it can never prove anything about the person.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Post {
    pub name: String,
    pub channel: Channel,
    pub original: String,
    pub text: String,
    pub lang: Lang,
    #[serde(default)]
    pub notes: Vec<String>,
}

/// How the resume looks.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, default)]
pub struct Layout {
    pub template: Template,
    pub paper: Paper,
    /// The person's limit; the engine reports a longer resume.
    pub max_pages: Option<u8>,
    /// A last line in the person's own words, such as a consent.
    pub footer: Option<String>,
}

/// A line of the history, without personal data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Event {
    pub at: String,
    pub what: String,
    #[serde(default)]
    pub items: Vec<String>,
}

/// SHA-256 in lower-case hexadecimal.
pub fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// Hash of a value through its JSON form. Field order is the declaration order, and maps are sorted.
pub fn hash_of<T: Serialize>(value: &T) -> String {
    // Every hashed type is plain data: serialisation cannot fail. An empty input would still give a hash that
    // matches no approval.
    sha256(&serde_json::to_vec(value).unwrap_or_default())
}

impl Decision {
    pub fn approved(&self, hash: &str) -> bool {
        self.status == Status::Approved && self.approval.as_ref().is_some_and(|a| a.hash == hash)
    }
}

impl Entry {
    /// Hash of everything that an approval covers. The evidence is left out: another document that says the same
    /// must not void the decision of the person. `ledger::integrity` checks it separately.
    pub fn hash(&self) -> String {
        hash_of(&(self.kind, &self.title, &self.org, &self.location, self.start, self.end))
    }

    pub fn approved(&self) -> bool {
        self.decision.approved(&self.hash())
    }

    /// Hash of a translated title, tied to the original one.
    pub fn translation_hash(&self, lang: Lang, title: &str) -> String {
        hash_of(&(&self.title, lang, title))
    }

    /// The title to print in a language: the original one, or a translation that the person approved.
    pub fn title_in(&self, lang: Lang) -> &str {
        self.translations
            .get(lang.code())
            .filter(|t| t.approval.hash == self.translation_hash(lang, &t.title))
            .map_or(&self.title, |t| &t.title)
    }
}

impl Fact {
    pub fn hash(&self) -> String {
        hash_of(&(
            curricle_text::normalize::VERSION,
            &self.entry,
            self.kind,
            &self.statement,
            self.level,
            self.polarity,
            &self.tech,
            &self.metrics,
            &self.evidence.text,
            &self.evidence.quote,
        ))
    }

    pub fn approved(&self) -> bool {
        self.decision.approved(&self.hash())
    }

    /// Approved, true, and therefore usable in a resume.
    pub fn usable(&self) -> bool {
        self.approved() && self.polarity == Polarity::Affirmed
    }
}

impl Application {
    pub fn new(id: &str, slug: &str, created: &str, post: Option<Post>, lang: Lang) -> Self {
        Self {
            id: id.to_string(),
            slug: slug.to_string(),
            created: created.to_string(),
            post,
            lang,
            profile: None,
            profile_decision: Decision::default(),
            corrections: Vec::new(),
            mapping: None,
            interviews: 0,
            interview_closed: false,
            drafts: Vec::new(),
            approved_lines: BTreeMap::new(),
            layout: Layout::default(),
            layout_decision: Decision::default(),
            variant: None,
        }
    }
}

impl Identity {
    pub fn hash(&self) -> String {
        hash_of(&(&self.name, &self.email, &self.phone, &self.location, &self.links))
    }

    pub fn approved(&self) -> bool {
        self.decision.approved(&self.hash())
    }
}

impl Career {
    pub fn new(language: Lang) -> Self {
        Self {
            schema: SCHEMA.to_string(),
            rev: 0,
            settings: Settings { language, ..Settings::default() },
            identity: Identity::default(),
            sources: Vec::new(),
            entries: Vec::new(),
            facts: Vec::new(),
            questions: Vec::new(),
            voice: Voice::default(),
            applications: Vec::new(),
            active: None,
            task: None,
            requests: Vec::new(),
            events: Vec::new(),
            packages: BTreeSet::new(),
            counters: BTreeMap::new(),
        }
    }

    /// A new identifier such as `f12`. Numbers are never reused, so an old reference cannot point at something new.
    pub fn new_id(&mut self, prefix: &str) -> String {
        let counter = self.counters.entry(prefix.to_string()).or_insert(0);
        *counter += 1;
        format!("{prefix}{counter}")
    }

    pub fn source(&self, id: &str) -> Option<&Source> {
        self.sources.iter().find(|s| s.id == id)
    }

    /// The facts that a source corrects: the last version first, then what that one corrected.
    pub fn corrected<'a>(&'a self, source: &'a Source) -> impl Iterator<Item = &'a Fact> {
        let before = |source: &Source| source.corrects.as_deref().and_then(|id| self.fact(id));
        std::iter::successors(before(source), move |f| self.source(&f.evidence.source).and_then(before))
            .take(20)
    }

    pub fn entry(&self, id: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }

    pub fn fact(&self, id: &str) -> Option<&Fact> {
        self.facts.iter().find(|f| f.id == id)
    }

    pub fn application(&self) -> Option<&Application> {
        let id = self.active.as_deref()?;
        self.applications.iter().find(|a| a.id == id)
    }

    pub fn application_mut(&mut self) -> Option<&mut Application> {
        let id = self.active.clone()?;
        self.applications.iter_mut().find(|a| a.id == id)
    }

    /// Facts that may appear in a resume.
    pub fn usable_facts(&self) -> impl Iterator<Item = &Fact> {
        self.facts.iter().filter(|f| {
            f.usable() && f.entry.as_deref().is_none_or(|e| self.entry(e).is_some_and(Entry::approved))
        })
    }

    /// Hash of the knowledge that matching and writing depend on.
    pub fn knowledge_hash(&self) -> String {
        let facts: Vec<_> = self.usable_facts().map(Fact::hash).collect();
        let entries: Vec<_> = self.entries.iter().filter(|e| e.approved()).map(Entry::hash).collect();
        hash_of(&(facts, entries))
    }

    pub fn log(&mut self, at: &str, what: &str, items: Vec<String>) {
        self.events.push(Event { at: at.to_string(), what: what.to_string(), items });
    }
}
