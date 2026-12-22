# Research

What we read before writing the code, on 2026-12-22, and how much to trust it.

| Document | Subject |
|---|---|
| [architecture.md](architecture.md) | How agents find skills, plugins, sandboxes, comparable tools |
| [dependencies.md](dependencies.md) | Each library: version, licence, maintenance, known advisories |
| [ats.md](ats.md) | What producers of recruiting software document |
| [editorial.md](editorial.md) | What makes a resume readable, by country and career |
| [ai-writing.md](ai-writing.md) | Patterns of generated text, reliability of detectors, watermarks |
| [unicode-provenance.md](unicode-provenance.md) | Invisible characters, metadata, provenance |
| [localization.md](localization.md) | English and Italian conventions |
| [security-privacy.md](security-privacy.md) | Hostile documents, personal data, law |
| [competitors.md](competitors.md) | Tools for the same purpose |
| [open-questions.md](open-questions.md) | What we did not find, and pages that did not open |

[sources.json](sources.json) has every claim in machine readable form: address, date of publication when known, date of access, kind of evidence, confidence, limits, and the decision that it led to.

## Method

Official documentation first, then source code, then studies, then articles. `read_directly: false` marks a claim that comes from a search result or a secondary page. Where sources disagree both are recorded. A search without results is written as "not found", not as "does not exist".

Agents did the reading, in English and Italian. Nobody has reviewed every claim by hand. Producers change their pages: a claim older than six months should be read again with the workflow `research-refresh`.

## What the code takes from it

A rule that relies on a source names it. Conventions of our own are marked `editorial` or `heuristic`, in the rules, in the reports and here.
