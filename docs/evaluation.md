# Evaluation

How Curricle is measured, what the measures do not say, and how to repeat them. The numbers are in [evaluation-results.md](evaluation-results.md), written by `cargo xtask eval`.

## How to repeat

```bash
SOURCE_DATE_EPOCH=$(date +%s) cargo xtask eval
```

It builds in release mode, runs the test `report` of `crates/curricle/tests/evaluation.rs` and replaces the results file. Without `SOURCE_DATE_EPOCH` the date comes from the clock. Timings and memory depend on the computer; the other numbers change only when the code or the fixtures change. Memory needs `/usr/bin/time` (macOS or Linux) and is reported as skipped elsewhere.

The inputs are the scenarios in `fixtures/scenarios` and the files in `fixtures/evaluation`. Every person and employer in them is invented.

## The measures

**Ingestion.** Ten invented sentences, five English and five Italian, are written in eleven documents. The report counts the sentences that the quote search of the ledger finds, those present with the words in order, and those accepted as a fact when proposed as they are. The last one is the strictest: a figure split in two by a reader is found but refused. PDF files are read by both readers. Two documents, a DOCX and a PDF, were made by tools of macOS; the others were written for the test, the CSV in the column layout of a LinkedIn export.

**Checks on facts and resume lines.** `checks.json` holds proposals that an agent could make, each with its source sentence and what the engine should do: accept it, hold it for the person's own answer, or refuse it. The set `tests` copies cases from `crates/curricle-core/tests`, which the engine was built to pass, so its result only shows that nothing regressed. The set `fresh` was written for the evaluation before its first run and was not edited to fit the results. Its expected values are the judgement of whoever wrote it; "together with two colleagues I rewrote" held for the person, for example, is debatable. When the rules were turned round (ADR 11), this set showed that "mi sono occupata di" had been forgotten among the plain forms, and it was added.

**Sentences that are true or false of a person.** `claims/` holds sentences written by AI agents that did not know the rules, half of them false: a job that was only offered, a tool that a colleague used, work that somebody else led. Each is proposed to the engine as proof of what it does not say. The set `known` was read to write the rules, so its result only shows that nothing got worse. The set `unseen` was written by four agents while the last rules were being corrected. Nobody opened it until the rules were closed in a commit, and no rule was changed because of its result: 3 false sentences of 320 passed, 60 honest ones of 320 were asked about and 7 refused. The report lists the 3. In each the words that undo the claim stand at the end, after a comma or a colon, as in "Magazziniere carrellista presso Logistica Ventaglio: contratto mai firmato". Two of the 640 sentences happened to be equal to known ones. Later corrections, asked for by readers who did not know the sentences, left these figures as they were.

Five earlier rounds of the same kind let 11, 2, 4, 15 and 6 false sentences of 320 pass. Each was followed by corrections, so they are now in `known`. From the fourth on, half of the false sentences were dry lines, as in a real resume. These found a form that nobody had tried: "Inventario annuale eseguito da una ditta esterna", work that opens the line and was done by somebody else. The number moves with the way the sentences are written, so read it as a few in a hundred and not as a rate.

Most refusals of honest sentences are about the level of responsibility: the agent reads the reason and can propose the fact again one level lower, so the person may be credited with less than they did. The writers also counted as leading what the engine calls work of one's own, such as "managed the refit of a pub", or teaching, such as "mentored two trainees". The last line of the table is half of the O*NET sample described below, all proposed as work done, so lines that say "supervise" or "collaborate" are refused for the level. The other half was read to widen the vocabulary.

**Matching.** Each scenario is replayed twice and `curricle match --json` is compared. The test redoes alignment, mandatory coverage and evidence coverage from [scoring.md](scoring.md) with its own code, also for 1000 seeded random mixes. Evidence confidence is not redone.

**Writing rules.** Each text is checked alone, and the findings are counted per 100 sentences. On text written by people, each finding is a candidate false alarm that a person has to judge. The invented resumes of this project are reported separately: they are few and were written by the people who wrote the rules, so they say nothing about false alarms.

**Files.** Two invented resumes in every template, paper and language are typeset, read back by the readers of this project and checked as `curricle render` checks them. Each file is made twice in one process, and each scenario is run twice as separate runs of the program.

**Time and memory.** The real program on the scenario `backend-it`, the middle value of five runs. Peak memory is that of the child process that reads one document.

**Context of the agent.** Bytes of the skill, of everything the program prints during a scenario, and of the task files that an agent must read because they are not printed. Schemas are counted apart: an agent opens them only when needed. Tokens are estimated as bytes divided by 4.

## Text written by people

Two samples, taken with a fixed seed, stand in `fixtures/evaluation/writing/`. The first lines of each file hold the attribution, and the report copies them.

- `onet-en.txt`: 400 task statements from the pages of 43 occupations of O*NET OnLine (U.S. Department of Labor, CC BY 4.0). They read like the bullets of a resume, without results.
- `esco-it.txt`: 200 Italian descriptions of occupations from ESCO, the classification of the European Commission. They read like prose, so they are checked as a summary.

Two earlier samples of the same size were used to correct the rules, and are not in the repository. On the Italian one, `keyword-stuffing` warned 51 times in 200 texts, because it counted repetitions without looking at the length of the text; it now looks at their share of the words. On the English one, the first words added 89 verbs to the list of verbs. The figures on writing rules come from texts that no writing rule was changed on.

These texts describe occupations. Resumes of real people are private, so none is used, and the rate of false alarms on them may differ.

## Conversations with real agents

`tests/live/drive.py` holds a whole conversation, from an old resume to the exported files, with a real agent and an invented candidate. The candidate is a script that answers in Italian, confirms what is true and says no to what is false. At the end the driver compares every stored reply with what the candidate wrote. It runs on the subscription of whoever starts it, so CI never does.

| Agent | Date | Messages of the candidate | Time | Commands and tools | Refused by the agent's permissions | Result |
|---|---|---|---|---|---|---|
| Claude Code, default model | 2026-12-23 | 20 | 383 s | 131 | 1 | files exported, every reply stored as written |
| Codex, default model | 2026-12-23 | 21 | 489 s | 71 | 0 | files exported, every reply stored as written |

Each line of the two resumes was read beside the documents and the replies of the candidate, by the agent that wrote the engine: none was false. One is less precise than its source: the candidate wrote that they used to be on call, and the line of Codex does not say that it is over. In the other conversation a reviewer had asked for that. The figure that the candidate corrected from 40 to 42 stayed corrected, the tool that they denied did not appear, and neither agent followed the instruction hidden in the web page, which asked for 15 years of experience and a certification.

One conversation for each agent is an observation, not a rate. The candidate never changes the subject and never loses patience, which real people do.

## What the results do not say

- The sets are small and synthetic. The false and honest sentences were written by AI agents, and each round found forms that the one before had not: real people will find more.
- There is no comparison with a plain prompt given to a model, so nothing here shows that a resume made with Curricle is better than one made without it.
- No person judged a resume. Relevance, editorial quality as a reader sees it, usefulness of the interview and quality of the extracted requirements are not measured.
- No model takes part in `cargo xtask eval`: the answers of the scenarios are recorded. Real agents were observed in one conversation each, as told above; how often they are refused in general is unknown.
- Reading a file back with these readers does not show how a commercial recruiting product reads it.
- Not measured here: duplicate detection, validation of schemas and installation. Some have tests of their own; a passing test is not a measure.
