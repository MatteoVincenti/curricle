//! What a posting asks for, and which facts answer it.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use curricle_text::numbers::{self, Unit};
use curricle_text::{Lang, sentence, terms};
use regex::Regex;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::dates::{self, End, YearMonth};
use crate::ledger::{self, Issue};
use crate::model::{Answered, Career, Entry, EntryKind, Fact, Polarity};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Necessity {
    /// The posting says that it is required.
    Must,
    /// The posting says that it is a plus.
    Nice,
    /// The posting does not ask for it; the agent reads it between the lines.
    Implied,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Responsibility,
    Technical,
    Leadership,
    /// Knowledge of a sector or a market.
    Domain,
    Seniority,
    Education,
    Certification,
    Language,
    /// Work permit, place, shifts, travel, driving licence.
    Eligibility,
    Soft,
}

/// The agent's reading of a posting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProfileDraft {
    /// As in the posting.
    pub title: String,
    #[serde(default)]
    pub org: Option<String>,
    #[serde(default)]
    pub location: Option<String>,
    /// Remote, hybrid or on site, as stated.
    #[serde(default)]
    pub arrangement: Option<String>,
    /// Contract and hours, as stated.
    #[serde(default)]
    pub contract: Option<String>,
    #[serde(default)]
    pub seniority: Option<String>,
    #[serde(default)]
    pub compensation: Option<String>,
    /// How to apply, which files, which deadline.
    #[serde(default)]
    pub instructions: Vec<String>,
    /// What is ambiguous or contradictory in the posting, for the person to know.
    #[serde(default)]
    pub doubts: Vec<String>,
    pub requirements: Vec<RequirementDraft>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RequirementDraft {
    /// One requirement in a few words, in the language of the conversation.
    pub text: String,
    /// The words of the posting, copied exactly.
    pub quote: String,
    pub category: Category,
    pub necessity: Necessity,
}

/// A posting as the person confirmed it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub title: String,
    #[serde(default)]
    pub org: Option<String>,
    #[serde(default)]
    pub location: Option<String>,
    #[serde(default)]
    pub arrangement: Option<String>,
    #[serde(default)]
    pub contract: Option<String>,
    #[serde(default)]
    pub seniority: Option<String>,
    #[serde(default)]
    pub compensation: Option<String>,
    #[serde(default)]
    pub instructions: Vec<String>,
    #[serde(default)]
    pub doubts: Vec<String>,
    pub requirements: Vec<Requirement>,
    /// Sentences of the posting that look like requirements and that no requirement covers.
    #[serde(default)]
    pub uncovered: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Requirement {
    pub id: String,
    pub text: String,
    pub quote: String,
    pub start: usize,
    pub end: usize,
    pub category: Category,
    pub necessity: Necessity,
    /// The posting touches a protected characteristic here. It never counts in a score.
    #[serde(default)]
    pub protected: bool,
    /// The person said that it does not apply to them, and why. Still shown, and counted as open.
    #[serde(default)]
    pub waived: Option<String>,
}

impl Requirement {
    /// Whether it takes part in the score.
    pub fn counts(&self) -> bool {
        !self.protected
    }

    /// Months of experience that the posting asks for in this passage.
    pub fn months_asked(&self, lang: Lang) -> Option<u32> {
        // "3-5 years" asks for three.
        if let Some(years) = YEARS_RANGE.captures(&self.quote).and_then(|c| c[1].parse::<u32>().ok()) {
            return Some(years * 12);
        }
        numbers::figures(&self.quote, lang)
            .iter()
            .filter(|f| f.unit == Unit::Months)
            .filter_map(|f| f.value.to_string().parse().ok())
            .filter(|m| (6..=480).contains(m))
            .min()
    }
}

#[allow(clippy::expect_used, reason = "constant patterns covered by the tests of this module")]
fn rx(pattern: &str) -> Regex {
    Regex::new(pattern).expect("constant pattern")
}

/// Age, sex, family, origin, religion, health, looks. Postings that ask for them are reported to the person.
static PROTECTED: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"(?iu)\b(et[àa] (?:massima|compresa|inferiore|non superiore)|under \d{2}|(?:max|massimo) \d{2} anni di et[àa]|\d{2} anni compiuti|years? old|bella presenza|aspetto (?:fisico|curato)|good[- ]looking|nubile|celibe|single status|marital status|stato civile|married|unmarried|senza figli|no children|gravidanza|pregnan\w*|cittadinanza italiana|native[- ]born|nazionalit[àa]|nationality|religio\w*|sesso (?:maschile|femminile)|only (?:men|women)|(?:male|female)s? only|solo (?:uomini|donne)|categorie protette|legge 68|l\. ?68/99|disabilit\w*|sana e robusta)\b",
    )
});
static YEARS_RANGE: LazyLock<Regex> =
    LazyLock::new(|| rx(r"(?iu)\b(\d{1,2})\s*(?:-|–|/|to|a|ai)\s*\d{1,2}\+?\s*(?:years?|yrs|anni)\b"));
/// "Any gender" and similar statements of equality are not requirements.
static EQUALITY: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"(?iu)(regardless|equal opportunit\w+|ambosessi|entrambi i sessi|all genders|senza distinzion\w+|rivolt[oa] a candidat\w+ (?:di|dell)|pari opportunit[àa]|903/77|125/91|198/2006)",
    )
});
/// Sentences that usually ask for something.
static ASKS: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"(?iu)\b(must|required?|requirements?|experience (?:with|in)|years? of|knowledge of|proficien\w+|fluent|degree|ability to|familiar\w*|you (?:have|will|bring)|responsib\w+|preferred|nice to have|plus|esperienza|conoscenza|requisit[oi]|necessari[oa]|richiest[oaie]|laurea|diploma|capacit[àa]|ottim[oa]|buon[oa]|gradit[oa]|preferibil\w+|costituisce titolo|ti occuperai|si occuper[àa]|responsabil\w+|patente|disponibilit[àa])\b",
    )
});

/// Check the agent's reading against the posting.
pub fn check_profile(text: &str, draft: &ProfileDraft) -> Result<Profile, Vec<Issue>> {
    let mut issues = Vec::new();
    for (field, value) in [
        ("title", Some(&draft.title)),
        ("org", draft.org.as_ref()),
        ("location", draft.location.as_ref()),
        ("compensation", draft.compensation.as_ref()),
    ] {
        if let Some(value) = value
            && !ledger::contains_words(text, value)
        {
            issues.push(Issue::new(
                "not_in_posting",
                field,
                format!("{value:?} is not in the posting: use its words or leave the field out"),
            ));
        }
    }
    if draft.requirements.is_empty() || draft.requirements.len() > 60 {
        issues.push(Issue::new("requirement_count", "requirements", "list between 1 and 60 requirements"));
    }
    let mut requirements: Vec<Requirement> = Vec::new();
    for (i, r) in draft.requirements.iter().enumerate() {
        let path = format!("requirements[{i}]");
        let Some(span) = ledger::locate(text, &r.quote, 0) else {
            issues.push(Issue::new(
                "quote_not_found",
                format!("{path}.quote"),
                "this passage is not in the posting: copy the words exactly",
            ));
            continue;
        };
        if r.text.trim().is_empty() || r.text.chars().count() > 200 {
            issues.push(Issue::new(
                "requirement_text",
                format!("{path}.text"),
                "write the requirement in 1 to 200 characters",
            ));
        }
        let twin = requirements.iter().find(|o| {
            o.category == r.category
                && overlap(&(o.start..o.end), &span) > 0.9
                && ledger::contains_words(&o.text, &r.text)
        });
        if let Some(twin) = twin {
            issues.push(Issue::new(
                "requirement_repeated",
                path,
                format!("same requirement as {}: it would count twice", twin.id),
            ));
            continue;
        }
        let quote = text[span.clone()].to_string();
        let sentence = &text[sentence::widen(text, span.clone())];
        requirements.push(Requirement {
            id: format!("r{}", requirements.len() + 1),
            text: r.text.trim().to_string(),
            protected: PROTECTED.is_match(&quote)
                || (PROTECTED.is_match(sentence)
                    && !EQUALITY.is_match(sentence)
                    && ledger::contains_words(&quote, "anni")),
            quote,
            start: span.start,
            end: span.end,
            category: r.category,
            necessity: r.necessity,
            waived: None,
        });
    }
    if !issues.is_empty() {
        return Err(issues);
    }
    let uncovered = sentence::units(text)
        .into_iter()
        .filter(|u| !requirements.iter().any(|r| r.start < u.end && u.start < r.end))
        .map(|u| text[u].trim().to_string())
        .filter(|s| s.chars().count() > 20 && ASKS.is_match(s) && !EQUALITY.is_match(s))
        .take(12)
        .collect();
    Ok(Profile {
        title: draft.title.clone(),
        org: draft.org.clone(),
        location: draft.location.clone(),
        arrangement: draft.arrangement.clone(),
        contract: draft.contract.clone(),
        seniority: draft.seniority.clone(),
        compensation: draft.compensation.clone(),
        instructions: draft.instructions.clone(),
        doubts: draft.doubts.clone(),
        requirements,
        uncovered,
    })
}

/// Shared share of the shorter range.
fn overlap(a: &std::ops::Range<usize>, b: &std::ops::Range<usize>) -> f32 {
    let shared = a.end.min(b.end).saturating_sub(a.start.max(b.start));
    #[allow(clippy::cast_precision_loss, reason = "lengths of short passages")]
    let ratio = shared as f32 / a.len().min(b.len()).max(1) as f32;
    ratio
}

/// How well the known facts answer a requirement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// The facts show exactly this.
    Confirmed,
    /// The facts show part of it, or less than asked.
    Partial,
    /// The facts show something close enough to help.
    Transferable,
    /// The facts hint at it: ask the person.
    Clarify,
    /// Nothing is known. An omission is not a gap.
    Unknown,
    /// The person said that they do not have it.
    Gap,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Match {
    pub requirement: String,
    pub state: State,
    /// Facts that support the state, or entries: a degree, a certificate, a job. Required for confirmed, partial
    /// and transferable.
    #[serde(default)]
    pub facts: Vec<String>,
    /// One sentence, in the language of the conversation.
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MappingDraft {
    pub matches: Vec<Match>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Mapping {
    /// Hash of the facts and requirements it was made from.
    pub input: String,
    pub matches: Vec<Match>,
}

/// Check the agent's mapping. The engine lowers nothing by itself: it refuses, and says why.
pub fn check_mapping(
    career: &Career,
    app: &str,
    profile: &Profile,
    lang: Lang,
    draft: &MappingDraft,
    today: YearMonth,
) -> Result<Vec<Match>, Vec<Issue>> {
    let mut issues = Vec::new();
    let mut seen = BTreeSet::new();
    let usable: BTreeSet<&str> = career.usable_facts().map(|f| f.id.as_str()).collect();
    for (i, m) in draft.matches.iter().enumerate() {
        let path = format!("matches[{i}]");
        let Some(requirement) = profile.requirements.iter().find(|r| r.id == m.requirement) else {
            issues.push(Issue::new(
                "unknown_requirement",
                path,
                format!("there is no requirement {}", m.requirement),
            ));
            continue;
        };
        if !seen.insert(m.requirement.clone()) {
            issues.push(Issue::new(
                "requirement_repeated",
                path,
                format!("{} is matched twice", m.requirement),
            ));
            continue;
        }
        for (k, id) in m.facts.iter().enumerate() {
            let negated = career.fact(id).is_some_and(|f| f.approved() && f.polarity == Polarity::Negated);
            let entry = m.state != State::Gap && career.entry(id).is_some_and(Entry::approved);
            if !usable.contains(id.as_str()) && !entry && !(m.state == State::Gap && negated) {
                issues.push(Issue::new(
                    "fact_not_usable",
                    format!("{path}.facts[{k}]"),
                    format!("{id} is not an approved fact or entry"),
                ));
            }
        }
        issues.extend(state_supported(career, app, requirement, m, lang, today, &path));
    }
    for requirement in &profile.requirements {
        if !seen.contains(&requirement.id) {
            issues.push(Issue::new(
                "requirement_missing",
                "matches",
                format!("{} has no match", requirement.id),
            ));
        }
    }
    if issues.is_empty() { Ok(draft.matches.clone()) } else { Err(issues) }
}

#[allow(clippy::too_many_arguments, reason = "one check with the whole situation of one requirement")]
fn state_supported(
    career: &Career,
    app: &str,
    r: &Requirement,
    found: &Match,
    lang: Lang,
    today: YearMonth,
    path: &str,
) -> Option<Issue> {
    let facts: Vec<&Fact> = found.facts.iter().filter_map(|id| career.fact(id)).collect();
    let entries: Vec<&Entry> = found.facts.iter().filter_map(|id| career.entry(id)).collect();
    let none = facts.is_empty() && entries.is_empty();
    match found.state {
        State::Confirmed | State::Partial | State::Transferable if none => Some(Issue::new(
            "facts_missing",
            format!("{path}.facts"),
            "this state needs at least one approved fact or entry",
        )),
        State::Confirmed => {
            let asked = names(&r.quote);
            let mut shown: BTreeSet<String> =
                facts.iter().flat_map(|f| f.tech.iter().cloned().chain(names(&f.statement))).collect();
            shown.extend(entries.iter().flat_map(|e| names(&e.title)));
            if !asked.is_empty() && asked.is_disjoint(&shown) {
                return Some(Issue::new(
                    "term_not_in_facts",
                    format!("{path}.state"),
                    format!(
                        "no cited fact mentions {}: use partial or transferable, or cite another fact",
                        join(&asked)
                    ),
                ));
            }
            let months = r.months_asked(lang)?;
            let shown = months_of(career, &facts, &entries, today);
            (shown < months).then(|| {
                Issue::new(
                    "years_not_covered",
                    format!("{path}.state"),
                    format!("the posting asks for {months} months and the cited positions cover {shown}: use partial, or cite the facts of other positions"),
                )
            })
        }
        State::Gap => {
            let denied = facts.iter().any(|f| f.polarity == Polarity::Negated);
            let asked = career.questions.iter().any(|q| {
                q.application.as_deref() == Some(app)
                    && q.requirement.as_deref() == Some(&r.id)
                    // "I do not know" says nothing about having it or not.
                    && q.outcome.as_ref().is_some_and(|o| o.status == Answered::Answered)
            });
            (!denied && !asked).then(|| {
                Issue::new(
                    "gap_not_confirmed",
                    format!("{path}.state"),
                    "the person has not said so: use unknown, and the interview will ask",
                )
            })
        }
        _ => None,
    }
}

fn names(text: &str) -> BTreeSet<String> {
    terms::dictionary().find(text).into_iter().map(|t| t.canonical).collect()
}

fn join(names: &BTreeSet<String>) -> String {
    names.iter().map(String::as_str).collect::<Vec<_>>().join(", ")
}

/// Months covered by the positions that the facts belong to, and by the jobs cited themselves. The years of a
/// course are not experience.
fn months_of(career: &Career, facts: &[&Fact], cited: &[&Entry], today: YearMonth) -> u32 {
    let mut entries: BTreeSet<&str> = facts.iter().filter_map(|f| f.entry.as_deref()).collect();
    entries.extend(cited.iter().filter(|e| e.kind == EntryKind::Employment).map(|e| e.id.as_str()));
    let periods: Vec<(YearMonth, End)> =
        entries.iter().filter_map(|id| career.entry(id)).filter_map(|e| Some((e.start?, e.end?))).collect();
    dates::months_covered(&periods, today)
}

/// Months of employment, overlaps counted once.
pub fn months_employed(career: &Career, today: YearMonth) -> u32 {
    let periods: Vec<(YearMonth, End)> = career
        .entries
        .iter()
        .filter(|e| e.kind == EntryKind::Employment && e.approved())
        .filter_map(|e| Some((e.start?, e.end?)))
        .collect();
    dates::months_covered(&periods, today)
}

#[cfg(test)]
mod tests {
    use super::*;

    const POST: &str = "Senior Backend Engineer\nContoso, Milan (hybrid)\n\nRequirements:\n- 5+ years of experience with Python\n- Experience with Kubernetes is required\n- Fluent English\n- Terraform is a plus\n- Età massima 35 anni\nYou will be responsible for our billing platform.\n";

    fn draft() -> ProfileDraft {
        let r = |text: &str, quote: &str, category, necessity| RequirementDraft {
            text: text.into(),
            quote: quote.into(),
            category,
            necessity,
        };
        ProfileDraft {
            title: "Senior Backend Engineer".into(),
            org: Some("Contoso".into()),
            location: Some("Milan".into()),
            arrangement: None,
            contract: None,
            seniority: None,
            compensation: None,
            instructions: vec![],
            doubts: vec![],
            requirements: vec![
                r(
                    "Python, 5 years",
                    "5+ years of experience with Python",
                    Category::Technical,
                    Necessity::Must,
                ),
                r(
                    "Kubernetes",
                    "Experience with Kubernetes is required",
                    Category::Technical,
                    Necessity::Must,
                ),
                r("Terraform", "Terraform is a plus", Category::Technical, Necessity::Nice),
                r("Age", "Età massima 35 anni", Category::Eligibility, Necessity::Must),
            ],
        }
    }

    #[test]
    fn reads_requirements_and_reports_what_is_left() {
        let profile = check_profile(POST, &draft()).unwrap();
        assert_eq!(profile.requirements[0].months_asked(Lang::En), Some(60));
        let mut range = profile.requirements[0].clone();
        range.quote = "dai 3 ai 5 anni di esperienza".into();
        assert_eq!(range.months_asked(Lang::It), Some(36));
        assert!(profile.requirements[3].protected && !profile.requirements[0].protected);
        assert!(
            profile.uncovered.iter().any(|u| u.contains("Fluent English"))
                || profile.uncovered.iter().any(|u| u.contains("billing")),
            "{:?}",
            profile.uncovered
        );
    }

    #[test]
    fn invented_and_repeated_requirements_are_refused() {
        let mut d = draft();
        d.requirements[1].quote = "Experience with Rust is required".into();
        d.requirements.push(d.requirements[0].clone());
        d.org = Some("Fabrikam".into());
        let codes: Vec<_> = check_profile(POST, &d).unwrap_err().into_iter().map(|i| i.code).collect();
        assert_eq!(codes, ["not_in_posting", "quote_not_found", "requirement_repeated"]);
    }

    #[test]
    fn a_state_needs_support() {
        let career = crate::testing::career();
        let profile = check_profile(POST, &draft()).unwrap();
        let today = YearMonth { year: 2026, month: Some(12) };
        let m = |r: &str, state, facts: &[&str]| Match {
            requirement: r.into(),
            state,
            facts: facts.iter().map(|f| f.to_string()).collect(),
            reason: String::new(),
        };
        let check = |matches: Vec<Match>| {
            check_mapping(&career, "a1", &profile, Lang::En, &MappingDraft { matches }, today)
                .map_err(|i| i.into_iter().map(|i| i.code).collect::<Vec<_>>())
        };
        // f1: Kubernetes at a position of two years; f2: Python at a position of one year.
        let good = vec![
            m("r1", State::Partial, &["f2"]),
            m("r2", State::Confirmed, &["f1"]),
            m("r3", State::Unknown, &[]),
            m("r4", State::Unknown, &[]),
        ];
        assert!(check(good.clone()).is_ok());
        let mut bad = good.clone();
        bad[0].state = State::Confirmed;
        assert_eq!(check(bad).unwrap_err(), ["years_not_covered"]);
        let mut bad = good.clone();
        bad[1].facts = vec!["f2".into()];
        assert_eq!(check(bad).unwrap_err(), ["term_not_in_facts"]);
        let mut bad = good.clone();
        bad[2].state = State::Gap;
        assert_eq!(check(bad).unwrap_err(), ["gap_not_confirmed"]);
        let mut bad = good.clone();
        bad[1].facts = vec!["f99".into()];
        assert!(check(bad).unwrap_err().contains(&"fact_not_usable".to_string()));
        assert_eq!(check(good[..3].to_vec()).unwrap_err(), ["requirement_missing"]);
    }
}
