# Execution log

What was done in each phase, with what was really run. Limits are listed, not hidden.

## Phase 0. Prototype and foundations, 2026-12-22

**Done.** Research with sources (`docs/research`), nine decision records, threat model, workspace of five crates and `xtask`, tools for agents that work on the code, community files, CI, public repository with its protections active before the first push.

**Tried first.** Typst 0.15.1 to PDF/A-2a and PDF/UA-1, read back by two extractors and by PDFKit of macOS: same text apart from white space, accents and € included. The same bytes in a debug and in a release build. A release program of 41.9 MB with Typst and the fonts.

**Decisions.** ADR 1 to 9. Prompts and flow moved from the program to the core: ADR 6.

**Not done.** veraPDF and Word were not used. The names on trademark registers were not searched.

## Phase 1. One path from end to end, 2026-12-22

**Done.** Evidence ledger, tasks, flow, storage, child process, commands. The scenario `backend-it` goes from an old resume and a personal page to PDF and DOCX with recorded answers.

**Run.** `cargo test -p curricle-core`: 48 passed. `cargo test -p curricle --test acceptance`: 3 passed, with the real program. Two runs give the same bytes for PDF, DOCX, evidence report and manifest. 31 of 31 checks on the files passed.

**Found and corrected.**
- A denied fact was refused because of the level of its words: levels are not checked on what the person did not do.
- The voice was asked before the contacts were confirmed.
- Importing another document voided approvals, because the hash of an entry covered its quotes.
- Names of folders lost their spaces.
- `gaps` listed only open requirements and not the missing ones.
- `ats FILE` said that the two readers disagreed when only their spaces differed.

## Phase 2. Readers, rules, templates, 2026-12-22

**Done.** Readers for nine formats and for pages, 36 writing rules, three templates, DOCX writer, round trip.

**Run.** `curricle-ingest`: 32 passed, properties also at 30,000 cases. `curricle-render`: 22 passed with `preview`. `curricle-text`: all passed. The three templates were looked at, in Italian on A4.

**Limits.** Text hidden by a clip, by a later shape or by a style sheet is not detected. At most two columns are read in order. HTTPS was not tested against the internet.
