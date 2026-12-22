# Open questions

Questions that the research of 2026-12-22 left open. Each one is an assumption until somebody answers it with a source.

## Architecture and harnesses

- Does Claude Code read .agents/skills in any configuration? The skills page does not mention it.
- Does the Grok Build terminal UI load project-level .agents/skills? The two docs surfaces give different path lists.
- Which Agent Plugins version (1.0.0 or 1.1.0) do target clients accept, and does Claude Code read root plugin.json?
- Do Codex standalone skills need agents/openai.yaml to get acceptable implicit activation with descriptions omitted? Needs a live test.
- Should releases add signatures or GitHub artifact attestations beyond SHA-256? Not researched. Impeccable uses Ed25519 signatures for the skill zip and Azure signing for Windows.
- macOS notarization of the downloaded binary was not researched and no notarization step was seen in impeccable's engine workflow.
- Binary packaging tools (cargo-dist and similar) were out of this pass.

### Sources that could not be read

- developers.openai.com/codex/*.md redirects to learn.chatgpt.com (followed; agents-md at the top-level path returned 404, read from agent-configuration/agents-md)
- Gemini CLI docs/cli/hooks.md path returned 404; read docs/hooks/index.md instead
- Antigravity docs cli/plugins.md and rules-workflows.md returned 404
- One gh api call for anomalyco/opencode default branch timed out
- The Google Developers blog transition post was seen only through search results; the statement relies on the gemini-cli README

## Rendering and dependencies

- Actual stripped binary size and cold build time of the recommended set (nothing was built).
- Do hayro and pdf-extract extract Typst 0.15.1 PDF/A-2a output correctly for Italian accents, euro sign, hyphenated compounds and bullets? Needs a prototype spike before fixing the validator design.
- Is Typst PDF output byte-identical across runs and platforms with fixed ident and timestamp?
- Should variable or static font instances be shipped? Typst 0.15 supports variable fonts, but their extraction and PDF/A behaviour was not tested.
- Is DOCX export in the first release scope, given it must be hand-written?
- Can PDF/A-2a and UA-1 validation in CI include an external veraPDF run?

### Sources that could not be read

- api.deps.dev resolved dependency graphs (returned resolution errors, e.g. 'syntect/^5.3: no candidates found'); dependency counts were derived from Typst's Cargo.lock instead.
- No independent security audit of serde-saphyr found (search only; this does not show none exists).
- Tectonic, printpdf and WeasyPrint documentation on PDF tagging/PDF/A was not read.

## ATS, resumes and regions

- Oracle Recruiting current formats, size limits, parser vendor and AI matching.
- iCIMS size limit, layout guidance, parser vendor and matching (community pages require login).
- SmartRecruiters web-application limits and matching features; Recruitee and Teamtailor size limits; Teamtailor/Recruitee parser vendors.
- Zucchetti/Inrecruiting and Arca24 official documentation on limits and layout.
- DaXtra and HireAbility layout guidance.
- Lever Talent Fit, SAP and Oracle AI matching behaviour.
- Whether a candidate-side scorer could be read into AI Act Annex III 4(a) or whether job seeking is 'purely personal non-professional': no official guidance found; needs legal review.
- Italy: any Garante position on the CV consent sentence; treatment of L.68/99 status volunteered in a CV under GDPR art. 9; current text of D.Lgs. 104/2022 art. 1-bis (from memory, amended in 2023 to 'fully automated' systems; not verified today) and any employment provisions of Italy's 2025 AI law (not researched).
- Europass XML current schema version and import behaviour.
- No Stanford, Yale or institutional guidance read directly on freelance or executive resumes; these rules remain weakly sourced.
- ESCO download package size and whether a redistributed preprocessed subset may be committed to the repo (conditions appear to allow it with marking).

### Sources that could not be read

- careers.ox.ac.uk (DNS failure); www.careers.ox.ac.uk/cvs redirect not followed to content
- help.lever.co via WebFetch/JSON API (read instead through browser); Lever Talent Fit article URL 404
- community.icims.com (HTTP 401, login redirect)
- help.rchilli.com via WebFetch (403; read through help-center JSON API)
- www.arca24.com/en/cv-parsing/ (403)
- inrecruiting.intervieweb.it career page (403)
- www.eeoc.gov 'what can't I ask when hiring' URL (404)
- EUR-Lex HTML endpoints (HTTP 202 empty; used publications.europa.eu instead)
- DaXtra official technical documentation (not found)
- Zucchetti official CV parsing documentation (not found)
- Gazzetta Ufficiale text of D.Lgs. 96/2026 (not opened)

## Writing, provenance and privacy

- Is there any controlled study of AI-written Italian or English resumes and recruiter judgement? One search found none; the closest are cover-letter studies.
- Do Gemini CLI, Copilot, Cursor and OpenCode outputs carry text watermarks? Not verified (depends on model and vendor).
- Can the Creator/Producer/XMP written by krilla be fully controlled from Typst options?
- Which PDF text extractor (pdfium-render vs pdf-extract vs lopdf) best approximates ATS extraction? Not tested.
- Does processing colleagues' or referees' data for one's own job search fall under the GDPR household exemption? Needs legal advice.
- Does C2PA 2.5 text wrapper use a U+FEFF prefix? Check A.8 encoding before writing the detector.

### Sources that could not be read

- pmc.ncbi.nlm.nih.gov HTML for PMC11874169 and PMC11422446: reCAPTCHA (not bypassed); full text obtained via NCBI efetch API
- Europe PMC fullTextXML: HTTP 500
- arXiv 2508.00086 full text: no HTML and PDF text not decodable; abstract only
- nber.org/papers/w30886 and the PDF: HTTP 403; abstract via OpenAlex
- giuseppemusillo.github.io cover-letter paper: HTTP 404
- eur-lex.europa.eu 2024/1689 HTML: no content returned
- OWASP SSRF/XXE read from CheatSheetSeries raw files; OWASP 2026 LLM Top 10 entry texts not opened (README list only)
- Accademia della Crusca pages on calques: nothing specific found
- Official Garante text of art. 111-bis: not opened
