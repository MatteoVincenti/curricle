//! A small world of one invented person, built through the checks of the ledger.
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    dead_code,
    unreachable_pub,
    missing_debug_implementations,
    reason = "test code; each test file uses a part"
)]

pub mod replay;

use curricle_core::dates::{End, YearMonth};
use curricle_core::document::Format;
use curricle_core::ledger::{self, EntryDraft, FactDraft, Issue, Texts};
pub use curricle_core::model::Career;
use curricle_core::model::*;
use curricle_core::resume::{self, Draft, LineDraft, PositionDraft, Resume, ResumeDraft, Stage};
use curricle_core::tasks::{self, Context, Task, TaskKind};
use curricle_text::Lang;
use curricle_text::wording::Level;
use serde_json::Value;

pub const NOW: &str = "2026-12-22T10:00:00Z";
pub const TODAY: YearMonth = YearMonth { year: 2026, month: Some(12) };

pub const ENGLISH: &str = "Senior Developer, Fabbrica Demo S.r.l., Milan\nJanuary 2023 – December 2024\n\
- Led a team of 5 people moving about 40 services to Kubernetes\n\
- Cut cloud costs by 30%\n\
- Helped the sales team with SQL reports\n\
- We shipped the new checkout in 2 weeks\n\
- I did not manage the department budget\n\n\
Developer, Studio Prova, Turin\nJanuary 2022 – December 2022\n\
- Developed REST APIs in Python for the booking platform\n";

pub fn approval(hash: &str) -> Approval {
    Approval { hash: hash.into(), channel: Channel::Terminal, reply: "ok".into(), at: NOW.into() }
}

pub fn approved(hash: &str) -> Decision {
    Decision { status: Status::Approved, approval: Some(approval(hash)) }
}

pub fn line(text: &str, facts: &[&str]) -> LineDraft {
    LineDraft { text: text.into(), facts: facts.iter().map(|f| (*f).to_string()).collect() }
}

fn date(text: &str) -> Option<YearMonth> {
    YearMonth::try_from(text.to_string()).ok()
}

pub struct World {
    pub career: Career,
    pub texts: Texts,
    /// Language of the resume.
    pub lang: Lang,
}

impl World {
    /// One document and nothing read from it yet.
    pub fn of(text: &str) -> Self {
        let mut world = Self { career: Career::new(Lang::En), texts: Texts::default(), lang: Lang::En };
        world.add_source(text, SourceKind::Own);
        world
    }

    /// Two positions (`e1`, `e2`), five approved facts (`f1` to `f5`) and confirmed contacts.
    pub fn english() -> Self {
        let mut w = Self::of(ENGLISH);
        w.position("e1", "Senior Developer", "Fabbrica Demo S.r.l.", Some(("2023-01", "2024-12")));
        w.position("e2", "Developer", "Studio Prova", Some(("2022-01", "2022-12")));
        w.fact_in(
            "e1",
            "Led a team of 5 people moving 40 services to Kubernetes",
            "Led a team of 5",
            Level::Led,
        );
        w.fact_in("e1", "Cut cloud costs by 30%", "Cut cloud costs by 30%", Level::Executed);
        w.fact_in(
            "e1",
            "Helped the sales team with SQL reports",
            "Helped the sales team",
            Level::Contributed,
        );
        w.fact_in("e1", "Shipped the new checkout in 2 weeks", "shipped the new checkout", Level::Executed);
        w.fact_in(
            "e2",
            "Developed REST APIs in Python for the booking platform",
            "REST APIs",
            Level::Executed,
        );
        w.career.identity.name = Some("Giulia Esempio".into());
        w.career.identity.email = Some("giulia@example.com".into());
        w.career.identity.decision = approved(&w.career.identity.hash());
        w.career.settings.sources_complete = true;
        w
    }

    pub fn add_source(&mut self, text: &str, kind: SourceKind) {
        let text = curricle_text::normalize::normalize(text).text;
        let hash = sha256(text.as_bytes());
        let id = self.career.new_id("s");
        self.career.sources.push(Source {
            id,
            kind,
            name: "cv.md".into(),
            format: Format::Markdown,
            channel: Channel::File,
            original: hash.clone(),
            text: hash.clone(),
            added: NOW.into(),
            lang: Lang::detect(&text).unwrap_or(Lang::En),
            extracted: true,
            notes: vec![],
            question: None,
            corrects: None,
        });
        self.texts.0.insert(hash, text);
    }

    /// An approved position, taken as given: the checks of entries have their own tests.
    pub fn position(&mut self, id: &str, title: &str, org: &str, period: Option<(&str, &str)>) {
        let mut entry = Entry {
            id: id.into(),
            kind: EntryKind::Employment,
            title: title.into(),
            org: Some(org.into()),
            location: None,
            start: period.and_then(|p| date(p.0)),
            end: period.and_then(|p| date(p.1)).map(End::On),
            lang: self.career.sources[0].lang,
            evidence: vec![],
            translations: Default::default(),
            attention: Default::default(),
            decision: Decision::default(),
        };
        // A title in Italian must count as foreign in an English resume.
        if self.lang == Lang::En && self.career.sources[0].name == "cv.md" && !title.is_ascii() {
            entry.lang = Lang::It;
        }
        if ["Sviluppatrice", "Consulente", "Vicepresidente", "Stagista", "Impiegata"].contains(&title) {
            entry.lang = Lang::It;
        }
        entry.decision = approved(&entry.hash());
        self.career.entries.push(entry);
    }

    pub fn draft(&self, statement: &str, quote: &str, level: Level) -> FactDraft {
        FactDraft {
            entry: None,
            kind: FactKind::Work,
            statement: statement.into(),
            level,
            polarity: Polarity::Affirmed,
            tech: vec![],
            metrics: vec![],
            source: "s1".into(),
            quote: quote.into(),
        }
    }

    pub fn entry_draft(&self, title: &str, quote: &str, start: &str) -> EntryDraft {
        EntryDraft {
            key: "A".into(),
            same_as: None,
            kind: EntryKind::Employment,
            title: title.into(),
            org: None,
            location: None,
            start: date(start),
            end: None,
            source: "s1".into(),
            quotes: vec![quote.into()],
        }
    }

    pub fn try_fact(&self, draft: &FactDraft) -> Result<Fact, Vec<Issue>> {
        ledger::check_fact(&self.career, &self.texts, draft, None, &[], "facts[0]")
    }

    /// Put a checked fact into the ledger as the person approved it.
    pub fn keep(&mut self, draft: &FactDraft, entry: Option<&str>) {
        let mut fact = self.try_fact(draft).unwrap_or_else(|e| panic!("{}: {e:?}", draft.statement));
        fact.id = self.career.new_id("f");
        fact.entry = entry.map(str::to_string);
        fact.decision = approved(&fact.hash());
        self.career.facts.push(fact);
    }

    pub fn fact_in(&mut self, entry: &str, statement: &str, quote: &str, level: Level) {
        let draft = self.draft(statement, quote, level);
        self.keep(&draft, Some(entry));
    }

    /// An application for an English or Italian posting, or a general one.
    pub fn app(&self) -> Application {
        self.career
            .applications
            .first()
            .cloned()
            .unwrap_or_else(|| Application::new("a1", "application", NOW, None, self.lang))
    }

    pub fn post(&mut self, text: &str) {
        let hash = sha256(text.as_bytes());
        self.texts.0.insert(hash.clone(), text.to_string());
        let post = Post {
            name: "posting.txt".into(),
            channel: Channel::File,
            original: hash.clone(),
            text: hash,
            lang: self.lang,
            notes: vec![],
        };
        self.career.applications = vec![Application::new("a1", "application", NOW, Some(post), self.lang)];
        self.career.active = Some("a1".into());
    }

    /// A draft that shows no position and leaves every job out with a reason.
    pub fn empty_resume(&self) -> ResumeDraft {
        ResumeDraft {
            positioning: "p".into(),
            headline: None,
            summary: None,
            skills: vec![],
            positions: vec![],
            languages: vec![],
            titles: vec![],
            omitted: self
                .career
                .entries
                .iter()
                .map(|e| resume::Omitted { entry: e.id.clone(), reason: "r".into() })
                .collect(),
            order: vec![],
            declined: vec![],
        }
    }

    pub fn resume_with(&self, entry: &str, text: &str, facts: &[&str]) -> ResumeDraft {
        let mut draft = self.empty_resume();
        draft.omitted.retain(|o| o.entry != entry);
        draft.positions = vec![PositionDraft { entry: entry.into(), lines: vec![line(text, facts)] }];
        draft
    }

    pub fn check(&self, draft: &ResumeDraft) -> Result<Resume, Vec<Issue>> {
        resume::check(&self.career, &self.app(), draft, TODAY)
    }

    pub fn draft_of(&self, resume: Resume) -> Draft {
        Draft {
            id: "d1".into(),
            variant: "balanced".into(),
            created: NOW.into(),
            input: String::new(),
            decision: approved(&resume::seen_hash(&self.career, &self.app(), &resume)),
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

    /// Why a resume with an approved text still cannot be sent.
    pub fn final_codes(&self, resume: &Resume) -> Vec<String> {
        resume::assemble(&self.career, &self.app(), &self.draft_of(resume.clone()), TODAY, Stage::Final)
            .err()
            .unwrap_or_default()
            .into_iter()
            .map(|i| i.code)
            .collect()
    }

    pub fn open(&mut self, kind: TaskKind) {
        let id = self.career.new_id("t");
        let input = tasks::input_hash(&self.career, &kind);
        // The step that the engine would hand out is this one.
        self.career.requests = vec![kind.clone()];
        self.career.task =
            Some(Task { id, kind, input, refused: 0, malformed: 0, created: NOW.into(), issues: vec![] });
    }

    pub fn submit(&mut self, answer: &Value) -> Result<String, Vec<Issue>> {
        let cx = Context { now: NOW.into(), today: TODAY, channel: Channel::Relayed };
        tasks::submit(&mut self.career, &mut self.texts, &answer.to_string(), &cx)
    }
}
