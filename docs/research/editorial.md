# Resume writing and interviewing

Institutional guidance on resumes and evidence on how to elicit accurate accounts.

The claims come from [`sources.json`](sources.json), read on 2026-12-22. "Snippet" marks a claim taken from a search result whose page was not opened.

## Claims

### `harvard-resume`

Harvard FAS: reverse chronological within sections, headings by importance, action verbs, quantify where possible, no personal pronouns, no photo, age or gender, no references list, check formatting after PDF conversion.

- Source: [Create a Strong Resume / Harvard FAS Mignone Center](https://careerservices.fas.harvard.edu/resources/create-a-strong-resume/), published unknown
- Evidence: institutional-guidance, confidence high
- Limits: This page states no page limit; its no-abbreviations rule is too strict for technical skills.
- Decision: Prose lint rules for English US profile.

### `harvard-ai`

Harvard: AI may edit and refine but should not be primary author; start from own draft with real impact numbers, verify every suggestion, be able to defend each line, do not share private data with AI tools.

- Source: [AI Resumes and Cover Letters / Harvard FAS](https://careerservices.fas.harvard.edu/ai-resumes-and-cover-letters/), published unknown
- Evidence: institutional-guidance, confidence high
- Limits: Student-oriented.
- Decision: Every generated bullet must link to evidence in the knowledge base and require user approval.

### `mit-checklist`

MIT CAPD: one page, two with advanced degree or 10+ years; margins 0.5-1.0 in; font 10-12 pt; avoid Word templates; PAR bullets quantified by money, percentage or scale; past tense for past roles.

- Source: [Resume checklist; Writing about your skills / MIT CAPD](https://capd.mit.edu/resources/resume-checklist/), published unknown
- Evidence: institutional-guidance, confidence high
- Limits: Also https://capd.mit.edu/resources/resumes-writing-about-your-skills/.
- Decision: Default US thresholds for pages, margins, font size.

### `mit-ai`

MIT CAPD warns AI can invent or exaggerate experience to match a job description, so every suggestion must be verified, and advises private/temporary chat for personal data.

- Source: [Using AI for your resume and CV / MIT CAPD](https://capd.mit.edu/resources/using-ai-for-your-resume-and-cv/), published unknown
- Evidence: institutional-guidance, confidence high
- Limits:
- Decision: Deterministic verifier must reject numbers, employers, titles or skills absent from evidence.

### `ncs-uk`

UK National Careers Service: at most two pages; omit age, date of birth, marital status, nationality; short profile; simple format without tables, text boxes or images; some ATS may check for AI-generated CVs.

- Source: [CV sections / National Careers Service](https://nationalcareers.service.gov.uk/careers-advice/cv-sections), published unknown
- Evidence: institutional-guidance, confidence high
- Limits: AI-detection statement is general, unsourced.
- Decision: UK profile: A4, <=2 pages, personal data off.

### `cambridge-oxford-length`

Cambridge says a non-academic CV should never exceed 2 pages; academic CVs have no upper limit (Oxford); Harvard GSAS says graduate academic CVs are usually 2-5 pages.

- Source: [Cambridge and Oxford careers services; Harvard FAS (search summaries)](https://www.careers.cam.ac.uk/applying-for-jobs/cvs-and-cover-letters), published unknown
- Evidence: institutional-guidance, confidence low, **snippet**
- Limits: The fetched Cambridge landing page did not contain the length rule; snippets from its guides.
- Decision: Academic profile has no page cap.

### `oxford-ai`

Oxford Careers Service: use AI cautiously and check each employer's policy; its May 2025 employer survey found 15% allowed or encouraged AI use; verify AI output and avoid entering sensitive data.

- Source: [Use of AI in job applications / Oxford Careers Service (search summary)](https://www.ox.ac.uk/careers/careers-guidance/job-search-and-applications/use-of-ai-in-job-applications-and-assessments), published unknown
- Evidence: institutional-guidance, confidence medium, **snippet**
- Limits: Snippet only.
- Decision: Skill should remind the user to check the employer's AI policy.

### `eures-achievements`

EURES advises achievement-focused CVs: pair duties with results, quantify with facts and figures, include small wins, keep brief and tailored.

- Source: [How to write an achievements-focused CV / EURES](https://eures.europa.eu/how-write-achievements-focused-cv-2018-03-21_en), published 2018-03-21
- Evidence: institutional-guidance, confidence medium
- Limits: Old article.
- Decision: Same accomplishment lint for EN and IT.

### `int-cognitive`

A meta-analysis of the Cognitive Interview found a large increase in correct details with a small increase in errors and nearly equal accuracy rates (d about 0.87 correct, 0.28 incorrect).

- Source: [Memon, Meissner & Fraser 2010, Psychology Public Policy and Law 16(4):340-372](https://doi.org/10.1037/a0020518), published 2010-11
- Evidence: peer-reviewed, confidence medium, **snippet**
- Limits: Eyewitness setting, not career recall; effect sizes from search summary; only citation verified via Crossref.
- Decision: Ask the user to reconstruct the context (team, system, period) before asking for outcomes.

### `int-leading`

Question wording changes reported memories: speed estimates and false broken-glass reports shifted with the verb used.

- Source: [Loftus & Palmer 1974, JVLVB 13:585-589](https://doi.org/10.1016/S0022-5371(74)80011-3), published 1974
- Evidence: peer-reviewed, confidence medium, **snippet**
- Limits: Lab study; content from secondary summary; transfer to career recall is inference.
- Decision: Never embed a number, result or achievement in a question; no 'you improved X, right?'.

### `int-open`

Investigative-interviewing literature reports open and probing questions yield longer, more detailed, more accurate accounts than closed or misleading ones.

- Source: [Later papers citing Oxburgh, Myklebust & Grant 2010 (search)](https://core.ac.uk/download/322322644.pdf), published unknown
- Evidence: peer-reviewed, confidence low, **snippet**
- Limits: Review itself not read.
- Decision: Open first, then probe, closed only to confirm.

### `int-structured`

Structured interviews had the highest mean operational validity (.42) among selection procedures, with wide variability.

- Source: [Sackett, Zhang, Berry & Lievens 2022, J. Applied Psychology 107:2040-2068](https://doi.org/10.1037/apl0000994), published 2022-11
- Evidence: peer-reviewed, confidence medium, **snippet**
- Limits: About selection validity, not recall elicitation.
- Decision: Store evidence records as STAR episodes reusable for interview preparation.

### `guidance-bullets`

Harvard FAS career guidance asks for specific, active, fact-based, quantified language and bullets starting with action verbs.

- Source: [Harvard FAS Mignone Center](https://careerservices.fas.harvard.edu/resources/create-a-strong-resume), published unknown
- Evidence: institutional-guidance, confidence medium, **snippet**
- Limits: Page fetch returned mostly navigation; content taken from search summary. First-person and tense rules not confirmed there.
- Decision: Mark tense and first-person rules as convention.

## Working notes

Condensed from the research pass of 2026-12-22. They informed the design; the code and the other documents are authoritative.

### Interview question rules (our design, derived)
1. Order: context reinstatement (when, team, system, constraint) -> free narrative ("Tell me what happened") -> STAR/CAR/PAR probes (your task, your actions, result) -> quantification -> verification. MIT PAR = Project, Action, Result; NCS uses STAR; EURES: tasks, skills/actions, benefit, learning.
2. Open (what/how/describe) before closed. Closed only to confirm something the user already said.
3. No presupposition: ask "What changed afterwards?" not "How much did you reduce costs?". No suggested number ranges before the user's free answer.
4. Separate "I" from "we".
5. Quantification menu after free recall, MIT categories: money, percentage change, scale (team, budget, users, data). Ask how the figure is known (measured / estimate / unknown) and store that; "unknown" is valid and never filled in.
6. One question per turn, neutral verbs, no evaluative adjectives.
7. Record provenance: user verbatim answer + date; generated bullets reference record IDs.
Citations: Flanagan 1954 Critical Incident Technique, Psych. Bulletin 51:327-358 (citation verified via Crossref, content not read).

### Accomplishment/prose lint (EN+IT, heuristic)
Weak openers ("responsible for", "duties included", "worked on"; IT "responsabile di", "mi sono occupato di", "collaborazione a"); first person pronouns (Harvard, MIT; in Italian infer from verb forms); tense consistency; bullet >2 lines; numbers not present in evidence -> error; summary 3-4 sentences (HBS alumni, snippet only).
Career change: tailor to target role and explain why (NI Direct, snippet); hybrid reverse-chronological plus skills headings (Cambridge, snippet). Freelance: list as its own role with client type, dates, outcomes (no authoritative source; H). Early career: education first (NCS). Executive: 2 pages with short profile (weak sourcing).
