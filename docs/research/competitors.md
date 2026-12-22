# Competitors and adjacent projects

What already exists, so that the documentation does not claim otherwise.

The claims come from [`sources.json`](sources.json), read on 2026-12-22. "Snippet" marks a claim taken from a search result whose page was not opened.

## Claims

### `comp-career-ops`

career-ops (90,030 stars, MIT) is a local agent-CLI job search system with PDF generation that blocks numbers or facts absent from the user's sources, a banned-phrase voice check, Italian modes and Unicode ATS normalization; it states that rewording is not yet judged.

- Source: [gh api; README and scripts](https://github.com/career-ops-hq/career-ops), published pushed 2026-12-22
- Evidence: source-code, confidence high
- Limits: Code only partly read.
- Decision: Do not pitch 'no fabrication' or 'runs in your agent' as novel.

### `comp-ai-job-search`

ai-job-search (76,809 stars, MIT) already has a deterministic posting integrity gate (hidden HTML, invisible/tag characters, injection-shaped lines, homoglyph words) and a PDF text-layer ATS round-trip check.

- Source: [README; tools/posting_guard.py](https://github.com/ai-job-search-dev/ai-job-search), published pushed 2026-12-22
- Evidence: source-code, confidence high
- Limits:
- Decision: Differentiate on a structured provenance graph, typed verification and a single binary, not on having these checks.

### `comp-resume-matcher`

Resume Matcher (29,679 stars, Apache-2.0) exposes an MCP server so Claude Code/Cursor/Codex do the writing while it stores, checks and renders without an API key, with a non-LLM ATS score and a pdfminer extraction check; Reactive Resume (46,798, MIT) has MCP, agent skills and a parser-text view; RenderCV (18,172, MIT) ships an agent skill.

- Source: [repository READMEs](https://github.com/srbhr/Resume-Matcher), published 2026-12
- Evidence: source-code, confidence high
- Limits: README claims not executed.
- Decision: Consider adapters/export to JSON Resume and RenderCV rather than competing on templates.

### `comp-ledger`

Small 2026 projects already implement claim ledgers with code gates: MisterWJC/career-ledger (fact IDs plus linter), jainulabudeenm/resume-tailor (evidence ledger plus PDF parse-back), Veridicus (Rust, claims ledger, local Ollama), andrewwylde/weevl (evidence links, 'career intelligence' description).

- Source: [repository READMEs](https://github.com/MisterWJC/career-ledger), published 2026
- Evidence: source-code, confidence high
- Limits: Search by keywords, not exhaustive.
- Decision: Claim novelty only for the combination: typed local KB with per-claim provenance to source spans, bilingual explainable lint, deterministic matching, round-trip, one Rust binary, harness-agnostic protocol.

## Working notes

Condensed from the research pass of 2026-12-22. They informed the design; the code and the other documents are authoritative.

### E. Competitors (gh api, 2026-12-22: stars / licence / last push / language)
- career-ops-hq/career-ops 90,030 MIT 12-22 JS: agent-CLI job search, fact gate (verify-cv-facts.mjs, config/cv-facts.json, --strict-fact-check), banned phrases (cv-voice.mjs), modes/it, ATS check, Unicode normalization in generate-pdf.mjs. Gap stated by them: no faithfulness check on rewording (issue 1411).
- ai-job-search-dev/ai-job-search 76,809 MIT 12-22 Python: Claude Code framework, drafter+reviewer, LaTeX/Typst, tools/posting_guard.py, verify_pdf.py, verify_layout.py. Claim verification is prompt-level (README).
- blader/humanizer 83,462 MIT 12-19: AI-writing removal skill.
- reactive-resume/reactive-resume 46,798 MIT 12-19 TS: web builder, MCP, REST, parser view, ATS checker; reactive-resume/skills 8 stars, 32 skills.
- srbhr/Resume-Matcher 29,679 Apache-2.0 12-22 Python: see claim.
- rendercv/rendercv 18,172 MIT 12-14 Python: YAML->Typst, JSON Schema, locale, agent skill (rendercv-skill 30 stars).
- hacksalot/HackMyResume 9,326 MIT 2022-04-03 JS: stale.
- xitanggg/open-resume 9,029 AGPL-3.0 2024-10-29 TS: browser builder + PDF parser; stale.
- jsonresume/resume-cli 4,700 MIT archived, moved to jsonresume/jsonresume.org (369, 12-21); JSON Resume is the interchange schema to support.
- Paramchoudhary/ResumeSkills 3,724 MIT 06-19: prompt skills; top resume results on skills.sh (resume-ats-optimizer 18,923 installs, bullet-writer 17,718, tailor 16,887). composiohq tailored-resume-generator 11,245.
- yamlresume/yamlresume 1,582 MIT 12-12 TS: YAML->LaTeX/Typst/HTML/MD/DOCX, 13 locales.
- yunanwg/brilliant-CV 858 Apache-2.0 12-21 Typst (typst universe 4.1.1): offers opt-in hidden ATS keyword layer (we should not).
- varunr89/resume-tailoring-skill 957 MIT 03-01. ARPeeketi/claude-resume-kit 341 MIT 03-10 (knowledge base, provenance flags, personas). olyaiy/resume-lm 332 AGPL archived.
- vale-cli/vale 6,564 MIT Go; proselint 4,612 BSD-3; textlint 3,232 MIT (preset-ai-writing 1,170, Japanese); tbhb/vale-ai-tells 161 MIT; berelevant-ai/slopless 343 MIT. No Italian prose linter surfaced by one repo search (not proof of absence).
- Evidence/ledger small repos: MisterWJC/career-ledger, jainulabudeenm/resume-tailor, ThreeChopt/Veridicus (Rust/Tauri), andrewwylde/weevl (Featherduster), samihajji/career-ledger (git-history evidence), cristofima/evidence-grounded-resume-generator, Pranay777777/evidence-grounded-resume-engine (NLI verifier; reports 23% unsupported before gate, 0/53 after), Naomi78543/sushen-resume-maker (Chinese claim ledger). Each had few stars.
Not found among those inspected (which is not proof that nobody does it): span-level provenance from ingested documents to each rendered claim; EN+IT deterministic lint with documented bases; a harness-agnostic versioned task protocol with validation in a single binary; round-trip that diffs the structured model field by field (not only keyword/contact checks).
