# How the numbers are made

`curricle match --json` lists each requirement with its weight, credit and facts: alignment, mandatory coverage and evidence coverage can be redone by hand from it. The other numbers need more:

- evidence confidence: `curricle evidence f3` shows how the document behind a fact reached the engine;
- resume coverage: after `curricle export`, `private/evidence-report.json` lists the facts of each line and skill;
- editorial quality: `private/editorial-report.json` lists the findings and the lines they concern;
- parsing compatibility: `curricle ats` shows what each reader gave back.

The weights are conventions of this project. They do not measure how employers choose, and no number here predicts an interview.

## Alignment

Each requirement of the posting has a weight and a credit.

weight = necessity × category

| Necessity | | Category | |
|---|---|---|---|
| mandatory | 3 | soft skill | 0.5 |
| preferred | 1 | everything else | 1 |
| implied | 0.5 | | |

| State of the requirement | Credit |
|---|---|
| confirmed by approved facts | 1 |
| partial | 0.5 |
| transferable | 0.35 |
| gap, or set aside by the person | 0 |
| to clarify, unknown | from 0 to 1 |

alignment = Σ (weight × credit) ÷ Σ weight, in percent, one decimal.

The result is a **range**. The low value counts each open question as a gap, the high value as confirmed. The interview narrows it. An unknown is never a gap: only a denied fact or an answer of the person makes one.

Requirements about protected characteristics are shown to the person and left out of every number. A requirement that the person sets aside stays in the sum as unmet, so that setting things aside cannot raise the score. The person can set a requirement aside by rejecting it, with their reason; it is then shown as missing and still counts.

### Example

| Requirement | Weight | State | Low | High |
|---|---|---|---|---|
| Python, mandatory | 3 | confirmed | 3 | 3 |
| Kafka, mandatory | 3 | unknown | 0 | 3 |
| German, preferred | 1 | gap | 0 | 0 |

Alignment: 3 ÷ 7 = 42.9 to 6 ÷ 7 = 85.7.

## The eight measures

They answer different questions, so they are never averaged into one.

| Measure | Question | Source |
|---|---|---|
| requirement-alignment | How much of the posting is supported? | formula above |
| mandatory-coverage | The same, for mandatory requirements | formula above |
| evidence-coverage | How much of the posting has at least one approved fact? | weight of those requirements ÷ all |
| evidence-confidence | How directly did the facts reach the engine? | mean over cited facts: file or page 100, typed in a terminal 90, reported by the agent 70 |
| resume-coverage | Do the facts that support the posting appear in this version? | weight of supported requirements in the text ÷ all supported |
| parsing-compatibility | Do readers get the text back? | lowest share of printed texts recovered by the readers |
| editorial-quality | How many lines have no warning of the writing rules? | lines without warnings ÷ all lines |
| recruiter-assessment | What does a separate reading say? | words, never a number |

Who judges what: the agent proposes the state of each requirement and must cite the facts. The engine refuses `confirmed` when a duration, a level or a tool in the requirement is not covered by those facts. The engine alone does the arithmetic.

`parsing-compatibility` is about our readers and our files. It is not an "ATS score": products differ, few publish how they read, and none of them certifies this check. What is known, with sources, is in [research/ats.md](research/ats.md).
