# 10. What the model leaves out

Status: accepted, 2026-12-22

## Context

The first specification asked for more than the engine does: entities for skills, a confidence on each claim, crawling of websites, configurable weights, profiles of recruiting products and merging of versions. Leaving them out without saying so would look like an oversight.

## Decision

- **Skills are tags on facts**, without a proficiency of their own. The engine cannot prove a level. A level is printed only in words that a source holds. A person who wants one says it in a document or an answer; first and last use can be read from the dates of the entries in `PROFILE.md`.
- **No confidence number on a fact.** A number without a source must not be printed. The approval and the channel say more: who said yes, to what, and how the text arrived. The `evidence-confidence` measure is computed from the channel of the source. `curricle evidence f3` shows a fact with its quote.
- **One page at a time from the web, no crawl.** The person chooses what is read. They can name several addresses in one `curricle ingest`.
- **Fixed weights**, so that two scores can be compared. A person who finds a requirement wrong rejects it with a reason; it is shown and still counts.
- **No profile for single recruiting products.** No vendor publishes a complete set of rules that can be tested. Causes of failure that vendors do document are general checks: `curricle ats` shows each with its basis.
- **Versions are compared, not merged.** `curricle compare` shows the differences; `curricle refine` asks for a line of one in another.

## Consequences

- The state stays small, and each thing in it has a source or a decision of the person.
- Grouping and ordering skills is left to the agent that writes the draft, and to the person who reads it.
- `ROADMAP.md` lists what could be added later.
