//! Scores that a person can redo with a pencil. See `docs/scoring.md`.
//!
//! The weights and credits are conventions of this project, not measurements of how employers choose.

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::job::{Category, Mapping, Necessity, Profile, State};
use crate::model::{Career, Channel, SourceKind};

/// A share from 0 to 100, with the lowest and highest value that the open questions allow.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Range {
    pub low: f32,
    pub high: f32,
}

/// One requirement with its share of the result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ScoreLine {
    pub requirement: String,
    pub text: String,
    pub necessity: Necessity,
    pub category: Category,
    pub state: State,
    pub weight: f32,
    pub credit: Range,
    pub facts: Vec<String>,
    pub reason: String,
}

/// The alignment between a career and a posting.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Score {
    /// Weighted credit over all the requirements that count. `None` without requirements.
    pub alignment: Option<Range>,
    /// The same over the mandatory ones.
    pub mandatory: Option<Range>,
    /// Share of the requirements with at least one approved fact behind them.
    pub evidence_coverage: Option<f32>,
    /// How directly the cited facts reached the engine: 100 when every one comes from a document it read by itself.
    pub evidence_confidence: Option<f32>,
    pub lines: Vec<ScoreLine>,
    /// Open requirements, the ones that can move the result most first.
    pub open: Vec<String>,
    /// Requirements that the person set aside. They count as unmet here.
    pub waived: Vec<String>,
    /// Requirements that touch protected characteristics, left out of every number.
    pub protected: Vec<String>,
}

pub fn necessity_weight(necessity: Necessity) -> f32 {
    match necessity {
        Necessity::Must => 3.0,
        Necessity::Nice => 1.0,
        Necessity::Implied => 0.5,
    }
}

pub fn category_weight(category: Category) -> f32 {
    match category {
        // Every candidate claims them and no document proves them.
        Category::Soft => 0.5,
        _ => 1.0,
    }
}

/// Credit from the least to the most favourable reading.
pub fn credit(state: State) -> Range {
    let exact = |v| Range { low: v, high: v };
    match state {
        State::Confirmed => exact(1.0),
        State::Partial => exact(0.5),
        State::Transferable => exact(0.35),
        State::Clarify | State::Unknown => Range { low: 0.0, high: 1.0 },
        State::Gap => exact(0.0),
    }
}

/// How directly a fact reached the engine.
pub fn confidence(kind: SourceKind, channel: Channel) -> f32 {
    match (kind, channel) {
        (_, Channel::File | Channel::Url) => 1.0,
        (_, Channel::Terminal) => 0.9,
        (_, Channel::Relayed) => 0.7,
    }
}

/// Calculate the alignment.
pub fn score(career: &Career, profile: &Profile, mapping: &Mapping) -> Score {
    let mut lines = Vec::new();
    for requirement in profile.requirements.iter().filter(|r| r.counts()) {
        let found = mapping.matches.iter().find(|m| m.requirement == requirement.id);
        let state =
            if requirement.waived.is_some() { State::Gap } else { found.map_or(State::Unknown, |m| m.state) };
        lines.push(ScoreLine {
            requirement: requirement.id.clone(),
            text: requirement.text.clone(),
            necessity: requirement.necessity,
            category: requirement.category,
            state,
            weight: necessity_weight(requirement.necessity) * category_weight(requirement.category),
            credit: credit(state),
            facts: found.map(|m| m.facts.clone()).unwrap_or_default(),
            reason: requirement
                .waived
                .clone()
                .or_else(|| found.map(|m| m.reason.clone()))
                .unwrap_or_default(),
        });
    }
    let mut open: Vec<&ScoreLine> = lines.iter().filter(|l| l.credit.high > l.credit.low).collect();
    open.sort_by(|a, b| b.weight.total_cmp(&a.weight));
    let open = open.into_iter().map(|l| l.requirement.clone()).collect();
    let cited: BTreeSet<&String> = lines.iter().flat_map(|l| &l.facts).collect();
    let levels: Vec<f32> = cited
        .iter()
        .filter_map(|id| match career.fact(id) {
            Some(fact) => Some(&fact.evidence),
            None => career.entry(id)?.evidence.first(),
        })
        .filter_map(|e| career.source(&e.source))
        .map(|s| confidence(s.kind, s.channel))
        .collect();
    let backed: f32 =
        lines.iter().filter(|l| !l.facts.is_empty() && l.state != State::Gap).map(|l| l.weight).sum();
    let total: f32 = lines.iter().map(|l| l.weight).sum();
    Score {
        alignment: weighted(lines.iter()),
        mandatory: weighted(lines.iter().filter(|l| l.necessity == Necessity::Must)),
        evidence_coverage: (total > 0.0).then(|| percent(backed / total)),
        evidence_confidence: mean(&levels).map(percent),
        open,
        waived: profile.requirements.iter().filter(|r| r.waived.is_some()).map(|r| r.id.clone()).collect(),
        protected: profile.requirements.iter().filter(|r| r.protected).map(|r| r.id.clone()).collect(),
        lines,
    }
}

fn weighted<'a>(lines: impl Iterator<Item = &'a ScoreLine>) -> Option<Range> {
    let (mut low, mut high, mut total) = (0.0, 0.0, 0.0);
    for line in lines {
        low += line.weight * line.credit.low;
        high += line.weight * line.credit.high;
        total += line.weight;
    }
    (total > 0.0).then(|| Range { low: percent(low / total), high: percent(high / total) })
}

/// One decimal is all the precision that these conventions deserve.
pub fn percent(share: f32) -> f32 {
    (share * 1000.0).round() / 10.0
}

pub fn mean(values: &[f32]) -> Option<f32> {
    #[allow(clippy::cast_precision_loss, reason = "a few dozen values")]
    let count = values.len() as f32;
    (count > 0.0).then(|| values.iter().sum::<f32>() / count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::job::{Match, Requirement};

    fn requirement(id: &str, necessity: Necessity) -> Requirement {
        Requirement {
            id: id.into(),
            text: id.into(),
            quote: String::new(),
            start: 0,
            end: 0,
            category: Category::Technical,
            necessity,
            protected: false,
            waived: None,
        }
    }

    fn run(states: &[(&str, Necessity, State)], edit: impl Fn(&mut Vec<Requirement>)) -> Score {
        let mut requirements: Vec<_> = states.iter().map(|(id, n, _)| requirement(id, *n)).collect();
        edit(&mut requirements);
        let profile = Profile {
            title: String::new(),
            org: None,
            location: None,
            arrangement: None,
            contract: None,
            seniority: None,
            compensation: None,
            instructions: vec![],
            doubts: vec![],
            requirements,
            uncovered: vec![],
        };
        let matches = states
            .iter()
            .map(|(id, _, state)| Match {
                requirement: (*id).into(),
                state: *state,
                facts: vec![],
                reason: String::new(),
            })
            .collect();
        score(&crate::testing::career(), &profile, &Mapping { input: String::new(), matches })
    }

    #[test]
    fn the_formula_by_hand() {
        // (3×1 + 3×0.5 + 1×0) / 7 = 64.3
        let s = run(
            &[
                ("r1", Necessity::Must, State::Confirmed),
                ("r2", Necessity::Must, State::Partial),
                ("r3", Necessity::Nice, State::Gap),
            ],
            |_| {},
        );
        assert_eq!(s.alignment.unwrap(), Range { low: 64.3, high: 64.3 });
        assert_eq!(s.mandatory.unwrap(), Range { low: 75.0, high: 75.0 });
    }

    #[test]
    fn what_is_unknown_widens_the_range() {
        let s = run(
            &[
                ("r1", Necessity::Nice, State::Unknown),
                ("r2", Necessity::Must, State::Clarify),
                ("r3", Necessity::Must, State::Confirmed),
            ],
            |_| {},
        );
        assert_eq!(s.alignment.unwrap(), Range { low: 42.9, high: 100.0 });
        assert_eq!(s.open, ["r2", "r1"]);
    }

    #[test]
    fn protected_requirements_never_count_and_waived_ones_still_do() {
        let states = [("r1", Necessity::Must, State::Confirmed), ("r2", Necessity::Must, State::Unknown)];
        let s = run(&states, |r| r[1].protected = true);
        assert_eq!(s.alignment.unwrap(), Range { low: 100.0, high: 100.0 });
        let s = run(&states, |r| r[1].waived = Some("not relevant".into()));
        assert_eq!(s.alignment.unwrap(), Range { low: 50.0, high: 50.0 });
        assert_eq!(s.waived, ["r2"]);
    }

    #[test]
    fn no_requirements_no_score() {
        assert!(run(&[], |_| {}).alignment.is_none());
    }
}
