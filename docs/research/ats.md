# Applicant tracking systems

What vendors document about parsing, and what they do not. No universal ATS score exists.

The claims come from [`sources.json`](sources.json), read on 2026-12-22. "Snippet" marks a claim taken from a search result whose page was not opened.

## Claims

### `ats-greenhouse-parse`

Greenhouse cannot parse resumes over 2.5 MB. Listed parse-failure causes: spaced-out letters, graphics/photos/word art, image uploads, tables/headers/footers, name or contact details in header/footer/text box, columns, unclear sections, company names without Inc./Ltd/LLC-type words, abbreviated job titles, and obviously fake placeholder data.

- Source: [Unsuccessful resume parse / Greenhouse Support](https://support.greenhouse.io/hc/en-us/articles/200989175-Unsuccessful-resume-parse), published 2026-11-30
- Evidence: official-doc, confidence high
- Limits: Describes causes that 'may' fail; no rates. Company-suffix and title advice is about parser recognition, not truthfulness.
- Decision: Hard warning above 2.5 MB; documented-risk checks for columns, tables, header/footer contacts, letter spacing, images. Never suggest renaming companies or titles falsely.

### `ats-greenhouse-upload`

Greenhouse candidate uploads accept doc, docx, pdf, rtf, txt up to 100 MB, which is separate from the 2.5 MB parse limit.

- Source: [Supported formats for resumes / Greenhouse Support](https://support.greenhouse.io/hc/en-us/articles/360052218132), published 2026-08-19
- Evidence: official-doc, confidence high
- Limits: Upload acceptance does not imply parsing.
- Decision: Model upload limit and parse limit as two different fields.

### `ats-greenhouse-matching`

Greenhouse Talent Matching scores resumes against an employer-defined calibration (skills with weights, experience, industry, titles) into Strong/Good/Partial/Limited match or Needs manual review, and does not automatically advance or reject candidates.

- Source: [Talent Matching / Greenhouse Support](https://support.greenhouse.io/hc/en-us/articles/41396009937307-Talent-Matching), published 2026-12-19
- Evidence: official-doc, confidence high
- Limits: Read through a page-summarising fetch.
- Decision: Evidence that any score depends on per-job employer configuration: never present our score as an ATS score.

### `ats-lever-formats`

Lever parses Word (incl. docx), PDF, RTF, WordPerfect, HTML, MS Office HTML and ODF; it cannot parse image files, and suggests that unselectable text means unparseable. No size limit or parser vendor is stated.

- Source: [Understanding Resume Parsing / Lever Help](https://help.lever.co/s/article/Understanding-Resume-Parsing), published 2026-09-28
- Evidence: official-doc, confidence high
- Limits: Rendered in a browser; no layout guidance in the article. Size limit and vendor unverified.
- Decision: Text-layer presence is a blocking check. Do not attribute column/table rules to Lever.

### `ats-lever-search`

Lever search runs over names and parseable attachments including resumes, with AND/OR/NOT operators and a 'Resume:' filter restricted to parsed resume text; results are sorted by last interaction, not by a score.

- Source: [Searching the Database for Candidates / Lever Help](https://help.lever.co/s/article/Searching-the-Database-for-Candidates), published unknown
- Evidence: official-doc, confidence high
- Limits: Says nothing about AI matching features (Talent Fit not verified).
- Decision: Round-trip extraction must preserve exact skill tokens so literal keyword search finds them.

### `ats-workday-formats`

Workday Candidate Skills Match reads DOC, DOCX, HTM, HTML, PDF, RTF, TXT and returns Strong, Good, Fair, Low, Pending or Unable to Score; non-English or unsupported-format applications can be Low/Unable to Score; recency and years of experience are not considered. The page says the feature is planned for retirement.

- Source: [Concept: Candidate Skills Match / Workday Admin Guide](https://doc.workday.com/admin-guide/en-us/human-capital-management/recruiting/candidates/candidate-skills-match/bmj1604095304483.html), published unknown
- Evidence: official-doc, confidence medium
- Limits: Being retired; HiredScore is the successor product and lists DOC, DOCX, PDF, RTF, TXT.
- Decision: Warn that Italian-language applications may not be scored by some English-only matching features; keep explicit skill terms.

### `ats-workday-parsing`

Workday resume parsing advises against images or image-based styles; it does not autofill Languages or Skills. Workday's tenant-wide attachment maximum is 30,720 KB and cannot be changed.

- Source: [Concept: Resume Parsing; Document, File Size, and Printing Limits / Workday](https://doc.workday.com/admin-guide/en-us/manage-workday/tenant-configuration/it-administrator-resources/limitations-and-availability/dan1370796659943.html), published 2023-06-23 (parsing page)
- Evidence: official-doc, confidence medium
- Limits: Parsing page: https://doc.workday.com/admin-guide/en-us/human-capital-management/recruiting/candidates/set-up-prospects-and-candidates/hdc1552497830785.html. No column/table guidance found; parser vendor is not third-party-named.
- Decision: Do not claim Workday-specific column or table failures.

### `ats-sap-sf`

SAP SuccessFactors resume parsing uses Textkernel, fills only contact, address, current company/title and previous work experience, supports 15 languages incl. Italian and English, has no image parsing, and scanned/previously-image PDFs will not parse as expected; it does not run for API or agency submissions.

- Source: [SAP KBA 2081576](https://userapps.support.sap.com/sap/support/knowledge/en/2081576), published unknown
- Evidence: official-doc, confidence high
- Limits: No file size or format list in this KBA.
- Decision: Image-only PDF is a verified failure.

### `ats-personio`

Personio parses CVs with Textkernel (PDF or DOCX, max 10 MB per document). Listed failure causes: non-PDF/DOCX, key data in images, ready-made templates, scans, data in header/footer, tables or multi-column, font size 8 pt or smaller, expanded spacing or small caps, graphics instead of text including skill bar charts. It also parses gender, possibly inferred.

- Source: [CV parsing for candidate profiles / Personio Help](https://support.personio.de/hc/en-us/articles/360010193018), published 2026-10-20
- Evidence: official-doc, confidence high
- Limits: Vendor's troubleshooting list, not measured failure rates.
- Decision: Adopt: fail or warn at font <=8 pt, small caps, letter-spacing, header/footer contacts, skill graphics, tables, columns.

### `ats-recruitee`

Recruitee accepts PDF, DOC, DOCX, ODT, RTF, TXT, JPG, PNG; parse problems are listed as unselectable text (especially the email), unusual fonts, email only in header/footer, unsearchable scans, protected files, columns/graphics/text in images; a file bundling several documents can import referees' contact data. Parser vendor unnamed; no size limit stated.

- Source: [Upload and parse CVs; Why was my candidate's CV not parsed correctly / Tellent Recruitee](https://support.recruitee.com/en/articles/4752121-why-was-my-candidate-s-cv-not-parsed-correctly), published 2026-10-20 (upload article)
- Evidence: official-doc, confidence high
- Limits: Formats from https://support.recruitee.com/en/articles/1109254-upload-and-parse-cvs.
- Decision: Require email in body text; keep resume separate from cover letter and references.

### `ats-ashby`

Ashby accepts resume uploads up to 50 MB, but only files of 16 MB or less are processed for full-text search and autofill. Formats and parser vendor are not stated.

- Source: [Application Forms / Ashby Knowledge Base](https://docs.ashbyhq.com/application-forms), published unknown
- Evidence: official-doc, confidence high
- Limits: Employers may set lower limits.
- Decision: No Ashby-specific layout rules.

### `ats-ashby-ai`

Ashby AI-assisted application review evaluates applicants against employer-written criteria as met/not met with citations rather than a numeric rank.

- Source: [Ashby docs/product pages (search summary)](https://docs.ashbyhq.com/ai-assisted-application-review), published unknown
- Evidence: official-doc, confidence low, **snippet**
- Limits: Search snippet only.
- Decision: Match engine output should be per-criterion evidence, not one number.

### `ats-smartrecruiters`

SmartRecruiters application API accepts PDF, DOC(X), RTF, JPG, PNG up to 2 MB per file; its parse endpoint returns UNPARSABLE_RESUME for images. Only the latest resume is searchable (help center, snippet).

- Source: [Post an Application / SmartRecruiters developers](https://developers.smartrecruiters.com/docs/post-an-application), published unknown
- Evidence: official-doc, confidence medium
- Limits: Web UI size/format limits and matching features unverified; third parties report 5-10 MB.
- Decision: Treat 2 MB as the conservative size target.

### `ats-oracle`

Oracle Recruiting Cloud parsing is done through an enabled resume partner integration; no current official list of formats or size limits was found. Old Taleo docs (19C) cite a 100 KB parsing limit, not applicable with confidence to ORC.

- Source: [Oracle HCM 25C readiness note; Oracle docs search](https://docs.oracle.com/en/cloud/saas/readiness/hcm/25c/recr-25c/25C-recruiting-wn-f38002.htm), published 2025
- Evidence: official-doc, confidence low
- Limits: Formats, size, layout causes, AI matching unverified.
- Decision: Mark Oracle cells unknown.

### `ats-teamtailor`

Teamtailor Co-pilot parses contact data, work history, education, skills and traits, builds a timeline highlighting gaps, produces a summary without personal identifiers, and flags hidden text (white-on-white, tiny, transparent) without changing scores; warnings are audit-logged.

- Source: [Co-pilot: Resume parser / Teamtailor Support](https://support.teamtailor.com/en/articles/16127956-co-pilot-resume-parser), published 2026-10-27
- Evidence: official-doc, confidence high
- Limits: No formats, size or layout guidance stated.
- Decision: Make hidden text (colour near background, <4 pt, zero opacity, off-page) a hard failure: it is detected and flagged.

### `ats-inda`

Inda (Italian parsing AI behind Inrecruiting) lists PDF, DOC, DOCX, ODT, TXT, HTML, PPTX, RTF, JPG, JPEG, PNG, TIF, TIFF; no size limit, OCR or layout behaviour stated.

- Source: [Inda HR FAQ](https://api.inda.ai/hr/docs/FAQ), published unknown
- Evidence: official-doc, confidence medium
- Limits: API capability, not each career portal's configuration.
- Decision: No Italian-ATS-specific layout rules.

### `ats-inrecruiting-portal`

An In-recruiting Italian career portal accepts doc, docx, txt, rtf, pdf, odt up to 2 MB.

- Source: [In-recruiting career page (search snippet)](https://inrecruiting.intervieweb.it/Inrecruitingsmart/it/career), published unknown
- Evidence: official-doc, confidence low, **snippet**
- Limits: Page returned 403 on fetch; snippet only.
- Decision: Supports a 2 MB default warning.

### `ats-europass`

Europass editor imports only Europass-generated PDF or Europass XML (20 MB); Word, ODF and other PDFs cannot be imported.

- Source: [Europass CV editor and FAQ (search summary)](https://europa.eu/europass/eportfolio/screen/cv-editor), published unknown
- Evidence: official-doc, confidence low, **snippet**
- Limits: Snippet; fetched FAQ page did not confirm import types. XML schema version not checked (a v3.0.0 2020 schema document exists).
- Decision: Europass XML export is a candidate later feature; verify current schema first.

### `ats-knockout-nouniversal`

No universal ATS score exists: documented features use different, employer-configured outputs (Greenhouse 5 calibrated bands; Workday 6 categories; Personio parsed attributes and filters; Lever keyword search sorted by interaction date; Textkernel quality codes explicitly not a parse-failure indicator).

- Source: [Synthesis of the vendor documents listed in these claims](https://developer.textkernel.com/tx-platform/v10/resume-parser/overview/parser-output/), published 2026
- Evidence: direct-observation, confidence high
- Limits: Inference from documented features; no vendor statement literally says 'there is no universal score'.
- Decision: Report a list of findings with evidence class and a job-match breakdown; never a single 'ATS score'.

### `tk-quality-codes`

Textkernel Resume Quality codes include fatal: 408 truncated, 412 no sections, 413 no work history, 414 no education, 418 vertical date ranges, 419 no job dates, 433 columnar data, 441 no email or phone; major: 300 document is PDF, 302 no name, 311 contact info not at top, 325 sections without header, 331 more than 30 jobs; suggested: 121-124 licence, passport, marital status, date of birth (US/AU/NZ/UK), 151 header not on own line.

- Source: [Textkernel Tx Platform v10 Parser Output](https://developer.textkernel.com/tx-platform/v10/resume-parser/overview/parser-output/), published 2026
- Evidence: official-doc, confidence high
- Limits: Quality advice for integrators; vendor says it is not evidence of parser failure. Code 112 also flags a separate skills section, which conflicts with common career advice.
- Decision: Reimplement structural analogues (412-414, 418, 419, 433, 441, 311, 151) as deterministic lints.

### `tk-conversion-codes`

Textkernel document conversion errors include ovIsImage, ovNoText, ovIsEncrypted, ovCorrupt, ovUnsupportedFormat; warnings include symbols >=5% of characters, average word length >20 or <4, too few line breaks, too many short lines, reversed text, truncation beyond max pages.

- Source: [Textkernel Document Conversion Result Codes](https://developer.textkernel.com/tx-platform/v10/resume-parser/overview/document-conversion-code/), published 2026
- Evidence: official-doc, confidence high
- Limits: Warnings can be false positives per the vendor.
- Decision: Use these numbers directly as thresholds on our extracted text.

### `tk-columns-ml`

Textkernel's model-based column detection still errs on column-separator gaps (accuracy 60% before, 82% after their ML change); well-rendered documents rose from 62% to 90% on about 700 CVs.

- Source: [Textkernel engineering blog, column resumes](https://textkernel.com/learn-support/blog/improving-extraction-from-column-resumes), published unknown
- Evidence: vendor-marketing, confidence medium
- Limits: Self-reported, undated, older deployments may differ.
- Decision: Default template single column; columns are a documented risk, not a verified failure.

### `columns-community-test`

A test of 36 PDF layouts from one renderer across Zoho, Manatal, Workable and Textkernel found email/phone always parsed and that PDF text-stream order, not column count, predicted failures.

- Source: [DEV Community post by a Resumap author](https://dev.to/resumap/we-ran-the-same-resume-through-4-real-ats-parsers-in-36-layouts-same-text-different-parses-3mfc), published 2026
- Evidence: community, confidence low
- Limits: One synthetic candidate; author sells templates; no Greenhouse/Lever/Ashby.
- Decision: Validate content-stream reading order against the source document order, not only geometry.

### `rchilli-layout`

RChilli advises against scans, protected files, converter-mangled PDFs, multi-column and tabular layouts, missing Education/Experience headers and ambiguous job periods; its older tips add no header/footer contacts and dates kept on one line.

- Source: [RChilli Help Center tips; rchilli.com electronic resume tips](https://help.rchilli.com/hc/en-us/articles/360011188234), published 2025-06-23
- Evidence: official-doc, confidence medium
- Limits: Older page https://www.rchilli.com/tips-for-electronic-resume-writing is marketing-style and recommends Word over PDF.
- Decision: Corroborates column, table, header and date checks.

### `affinda-limits`

Affinda limits resume uploads to 5 MB with a default 20-page limit.

- Source: [Affinda docs, limits](https://docs.affinda.com/reference/limits), published unknown
- Evidence: official-doc, confidence high
- Limits: No layout guidance found; DaXtra and HireAbility technical docs not found.
- Decision: Size/page sanity bounds.

## Working notes

Condensed from the research pass of 2026-12-22. They informed the design; the code and the other documents are authoritative.

### ATS matrix (verified only; "?" = not verified)

| System | Formats | Size | Documented parse causes | Parser | Search / AI |
|---|---|---|---|---|---|
| Greenhouse | upload doc, docx, pdf, rtf, txt | upload 100 MB; parse 2.5 MB | image, graphics, spaced letters, tables, header/footer/text box, columns, unclear sections | ? | Talent Matching bands, no auto-reject |
| Lever | Word, PDF, RTF, WordPerfect, HTML, MS Office HTML, ODF; no images | ? | no selectable text; email/extension/API imports (troubleshooting) | ? | boolean search, `Resume:` filter; AI ? |
| Workday | skills match: doc, docx, htm(l), pdf, rtf, txt | attachment 30,720 KB | images / image styles | ? | Skills Match (retiring), HiredScore grades |
| iCIMS | ? (snippet only: doc, docx, pdf, odt, rtf, txt, html; no zip) | ? | ? (snippet: minimum 70 characters) | ? | ? |
| SmartRecruiters | API: pdf, doc(x), rtf, jpg, png | API 2 MB | images unparsable | ? | ? (web UI) |
| Ashby | ? | 50 MB; 16 MB for search/autofill | ? | ? | criteria met/not met (snippet) |
| SuccessFactors | ? (other KBAs, snippet: pdf, doc, docx, txt, rtf) | ? (snippet: 5,000 or 10,000 KB) | scanned/image PDF; no image parsing | Textkernel | ? |
| Oracle RC | ? | ? | ? | partner integration | ? |
| Teamtailor | ? | ? | ? | Co-pilot (vendor ? ; privacy article per snippet mentions OpenAI) | summary, gap timeline, hidden-text flag |
| Personio | pdf, docx | 10 MB | images, templates, scans, header/footer, tables/columns, <=8 pt, spacing/small caps, graphics | Textkernel | attribute filters |
| Recruitee | pdf, doc, docx, odt, rtf, txt, jpg, png | ? | unselectable text, odd fonts, header/footer email, scans, protected, columns/graphics | unnamed third party | ? |
| Inrecruiting/Inda | Inda: pdf, doc(x), odt, txt, html, pptx, rtf, jpg, png, tif | portal 2 MB (snippet) | ? | Inda | Inda matching (?) |
| Arca24 | snippet: pdf, word, jpeg, png | ? | ? | own | ? |
| Zucchetti | = Inrecruiting | ? | ? | Inda | ? |
| Europass | imports Europass PDF/XML only (snippet) | 20 MB (snippet) | n/a | n/a | n/a |

Folklore not to encode: universal ATS score or "75% auto-rejected" claims; "Word always beats PDF"; vendor-blog parse-accuracy percentages; per-ATS rules from resume-tool blogs. Knockout questions/auto-reject rules are employer-configured (Ashby documents an Auto-Reject on application-form answers).

### Deterministic PDF checks
Tags: VF = verified failure (vendor states it cannot parse), DR = documented risk, H = heuristic (our threshold).

| ID | Check | Threshold | Tag | Source |
|---|---|---|---|---|
| pdf.text-layer | extractable text on every page with visible content | any page with 0 chars -> error | VF | Lever, SAP, Textkernel ovIsImage/ovNoText |
| pdf.encrypted | encryption dictionary / permissions blocking extraction | any -> error | VF | Textkernel ovIsEncrypted; RChilli |
| pdf.size-parse | file bytes | >2,500,000 error for Greenhouse; >2 MB warn (SmartRecruiters API, In-recruiting); >5 MB Affinda; >10 MB Personio | VF (Greenhouse) / DR | cited vendors |
| pdf.pages-hard | page count | >20 error | DR | Affinda |
| text.symbol-ratio | non letter/digit/punctuation share | >=5% warn | DR | Textkernel ovProbableGarbageInText |
| text.avg-word-len | mean word length | <4 or >20 warn (calibrate for IT) | DR | Textkernel |
| text.line-structure | too few line breaks / too many very short lines | H numbers: mean line >200 chars or >40% lines <10 chars | DR (numbers H) | Textkernel |
| text.reversed/order | extracted stream order equals source block order | any inversion -> error | DR (tolerance H) | Textkernel; DEV test |
| text.roundtrip | name, email, phone, employers, titles, dates, skills all recovered exactly | any missing -> error | H (our contract) | |
| text.letter-spacing | single-letter token runs (S K I L L S); Tc tracking > 0.1 em | any run of >=3 -> error | DR | Greenhouse, Personio |
| font.unicode-map | every font embedded with ToUnicode; no U+FFFD or private-use glyphs; ligatures (fi, fl) extract as letters | any -> error | H (PDF mechanics) | |
| font.min-size | smallest text | <=8 pt error; <10 pt warn | DR / H | Personio; MIT 10-12 pt |
| font.smallcaps / unusual | small caps, decorative families | warn | DR | Personio, Recruitee |
| layout.columns | >=2 x-clusters of text overlapping vertically | warn | DR | Greenhouse, Personio, RChilli, Textkernel 433 |
| layout.tables | ruled grid / tabular cell alignment | warn | DR | Greenhouse, Personio, RChilli |
| layout.header-footer-contact | email/phone/name only in top/bottom margin band (e.g. outer 7% of page, H) or repeated running head | error | DR | Greenhouse, Personio, Recruitee, RChilli |
| contact.position | email/phone within first 25% of page 1 (H number) | warn | DR | Textkernel 311 |
| contact.present | name, >=1 email or phone | missing -> error | DR | Textkernel 441/302 |
| contact.multiple | >1 email or phone | info | DR | Textkernel 132/133 |
| graphics.info | name/contact/logo/skill level as image or vector drawing | error for contacts, warn for skills | DR | Personio, Greenhouse |
| photo.region | image on en-US/en-GB profile | warn | H (convention) | Harvard, NCS, Textkernel 121-124 |
| sections.standard | Experience and Education headings recognised (EN + IT dictionary), each on own line above content, non-empty | missing -> warn | DR | Textkernel 151/324/325/412-414; RChilli |
| dates.same-line | range not split across lines | split -> error | DR | Textkernel 418; RChilli |
| dates.present/consistent | each job has start and end/present; one format; month+year; no all-numeric ambiguous dd/mm vs mm/dd | warn | DR (presence), H (format) | Textkernel 224/225/419; RChilli |
| hidden.text | text colour ~ background, size <4 pt, opacity 0, render mode 3, off-page, covered | error | DR (flagged by Teamtailor) | Teamtailor |
| content.placeholders | Lorem, First Last, Company 1, unresolved template markers | error | DR | Greenhouse |
| file.name | special characters ~!@#$%^&*()`;<>?[]{}"'\| | warn | DR | RChilli |
| file.single-doc | cover letter/references merged into resume, third-party emails | warn | DR | Recruitee |
| region.paper | Letter 612x792 pt (US), A4 595x842 pt (EU/UK) | mismatch warn | H | OPM (US), convention |
| region.pages | US 1 (2 if 10+ yrs or advanced degree); UK <=2; IT/DE <=2; us-federal <=2 hard; academic none | warn | H/institutional | MIT, NCS, unige |
