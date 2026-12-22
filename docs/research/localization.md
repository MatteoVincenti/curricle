# Regional conventions, protected attributes and regulation

What changes between markets, and what must never influence a score.

The claims come from [`sources.json`](sources.json), read on 2026-12-22. "Snippet" marks a claim taken from a search result whose page was not opened.

## Claims

### `unige-italy`

University of Genoa advises about one page (max two with Europass/AlmaLaurea), optional photo, date of birth included, reverse chronological, a privacy consent sentence citing GDPR and D.Lgs. 196/2003, date and signature.

- Source: [Curriculum vitae / Università di Genova](https://unige.it/en/lavoro/curriculum), published unknown
- Evidence: institutional-guidance, confidence medium
- Limits: Single university; the consent advice goes beyond what art. 111-bis requires.
- Decision: Italian profile: photo, DOB, consent line all optional user choices.

### `de-lebenslauf`

German Federal Employment Agency: photo optional but still expected by many employers, date/place of birth commonly listed (an older agency guide says omit when in doubt), at most two pages, most recent first.

- Source: [Arbeitsagentur ZAV newsletter and guides (search summary)](https://www.arbeitsagentur.de/vor-ort/zav/working-and-living-in-germany/iss-en/issue-01-2026/application-cv), published 2026
- Evidence: institutional-guidance, confidence medium, **snippet**
- Limits: Snippet.
- Decision: DE profile (later): photo/DOB optional.

### `fr-cv`

France Travail: photo optional, one page generally expected.

- Source: [France Travail guides (search summary)](https://www.francetravail.fr/candidat/vos-recherches/preparer-votre-candidature/cv-lettre-de-motivation-e-mail/comment-rediger-un-cv-efficace-e.html), published unknown
- Evidence: institutional-guidance, confidence low, **snippet**
- Limits: Snippet; no official date-of-birth rule found.
- Decision: FR not in initial scope.

### `us-federal`

US federal (USAJOBS) resumes are limited to two pages since 27 September 2025, recommended on 8.5x11 in, without photos or personal details such as age.

- Source: [OPM / USAJOBS help (search summary)](https://www.opm.gov/policy-data-oversight/hiring-information/merit-hiring-plan-resources/applicant-guidance-on-the-two-page-resume-limit/), published 2025
- Evidence: institutional-guidance, confidence medium, **snippet**
- Limits: Snippet; exceptions exist.
- Decision: Optional us-federal profile: hard 2-page limit.

### `it-111bis`

Art. 111-bis Codice Privacy: for spontaneously sent CVs the art. 13 GDPR notice is given at first useful contact, and consent is not due for processing personal data in CVs within art. 6(1)(b) purposes. So the consent sentence is not legally required.

- Source: [Art. 111-bis D.Lgs. 196/2003 (text via miolegale, stated checked on Normattiva)](https://miolegale.it/codici/codice-privacy/art-111-bis/), published in force since 2018-09-19
- Evidence: standard, confidence high
- Limits: Secondary reproduction of the statute; special-category data (e.g. disability status) falls under art. 9 and was not analysed; no Garante ruling on the CV sentence itself was found. Not legal advice.
- Decision: Consent sentence off by default, available as user opt-in when a posting asks; lint never fails a CV for lacking it.

### `it-art10`

Art. 10 D.Lgs. 276/2003 bars employment agencies and authorised/accredited bodies from surveys, data processing or preselection, even with consent, based on personal convictions, union/political affiliation, religion, sex, sexual orientation, marital/family/pregnancy status, age, handicap, race, ethnicity, colour, ancestry, national origin, language group, health, or disputes with former employers, unless an essential job requirement.

- Source: [Art. 10 D.Lgs. 10 settembre 2003 n. 276 / Normattiva](https://www.normattiva.it/uri-res/N2Ls?urn:nir:stato:decreto.legislativo:2003-09-10;276~art10), published 2003 (consolidated)
- Evidence: standard, confidence high
- Limits: Does not itself bind a candidate-side tool.
- Decision: Scoring input schema excludes all listed attributes and gap/previous-dispute signals about them.

### `eu-protected`

EU directives protect racial/ethnic origin (2000/43), religion or belief, disability, age, sexual orientation (2000/78) and sex (2006/54) in employment; Italy's D.Lgs. 216/2003 applies to access to work including selection criteria.

- Source: [Publications Office texts of Directives 2000/78/EC, 2000/43/EC](http://publications.europa.eu/resource/celex/32000L0078), published 2000-2006
- Evidence: standard, confidence high
- Limits: 2006/54 and D.Lgs. 216 read only in excerpt.
- Decision: Union of EU, Italian and US lists as never-scored attributes.

### `us-eeoc`

EEOC: employment decisions may not consider race, color, religion, sex (incl. transgender status, sexual orientation, pregnancy), national origin, age 40+, disability or genetic information.

- Source: [Prohibited Employment Policies/Practices / EEOC](https://www.eeoc.gov/prohibited-employment-policiespractices), published unknown
- Evidence: official-doc, confidence high
- Limits: Agency guidance positions on gender identity have been contested since 2025; not checked.
- Decision: Include in never-scored list.

### `it-pay-transparency`

Italy's D.Lgs. 96/2026 (published 1 June, in force 7 June 2026) requires pay information for vacancies and bars employers from asking applicants' pay history.

- Source: [EY, WTW, Littler and other firm summaries (search)](https://taxnews.ey.com/news/2026-1221-italy-advances-in-implementing-eu-pay-transparency-directive-introducing-key-developments-in-new-legislative-decree), published 2026-06
- Evidence: community, confidence medium, **snippet**
- Limits: Gazzetta text not read.
- Decision: Do not prompt for or render current salary (RAL); parse posted pay range from job ads.

### `aiact-annex3`

AI Act Annex III 4(a) covers AI intended for recruitment or selection of natural persons, incl. analysing and filtering applications and evaluating candidates; Annex III systems performing profiling are always high-risk.

- Source: [Regulation (EU) 2024/1689 / Publications Office](http://publications.europa.eu/resource/celex/32024R1689), published 2024-07
- Evidence: standard, confidence high
- Limits: Text speaks to intended purpose of selecting persons; it does not mention candidate-side tools.
- Decision: State intended purpose as self-assessment and document preparation for the user's own data; prohibit ranking other people in docs and licence notes.

### `aiact-exclusions`

AI Act: the AI-system definition is not meant to cover systems based on rules defined solely by natural persons; 'deployer' excludes personal non-professional use (Art. 2(10), 3(4)); free and open-source AI systems are excluded unless placed on market as high-risk or under Art. 5 or 50 (Art. 2(12)).

- Source: [Regulation (EU) 2024/1689, recital 12, Art. 2-3](http://publications.europa.eu/resource/celex/32024R1689), published 2024-07
- Evidence: standard, confidence medium
- Limits: Applicability is our interpretation; job seeking may not count as 'purely personal non-professional'; FOSS exclusion does not rescue a high-risk system; no official candidate-side guidance found.
- Decision: Keep scoring rule-based and explainable; keep LLM in the user's own harness; get legal review before any recruiter-side use.

### `aiact-omnibus`

Regulation (EU) 2026/1744 (8 July 2026, OJ 24 July 2026) moves Annex III high-risk obligations to 2 December 2027.

- Source: [Digital Omnibus on AI / Publications Office](http://publications.europa.eu/resource/celex/32026R1744), published 2026-07-24
- Evidence: standard, confidence high
- Limits:
- Decision: Record date in compliance notes.

### `it-111bis-secondary`

Italian Privacy Code art. 111-bis: consent is not required for personal data in CVs within the purposes of GDPR art. 6(1)(b).

- Source: [Brocardi / Cybersecurity360](https://brocardi.it/codice-della-privacy/parte-ii/titolo-viii/capo-i/art111bis.html), published 2018 (D.lgs. 101/2018)
- Evidence: community, confidence medium, **snippet**
- Limits: Search summary; official text not opened.
- Decision: Consent line optional in the it template, never a lint error.

## Working notes

Condensed from the research pass of 2026-12-22. They informed the design; the code and the other documents are authoritative.

### Regional defaults
- US: Letter; no photo/DOB/marital/nationality (MIT suggests stating citizenship/PR status only if it may be doubted); 1-2 pages; "Mon YYYY".
- UK: A4; no photo; omit age, DOB, marital status, nationality; <=2 pages.
- IT: A4; 1-2 pages; photo and DOB optional (common convention); consent sentence optional. Typical form (generic wording, not legally required): authorisation to process personal data for recruitment under Reg. UE 2016/679 and D.Lgs. 196/2003. Dates "gen 2024 - mar 2025".
- DE: A4, <=2, photo optional but often expected, DOB often listed. FR: A4, ~1 page, photo optional. Weak sourcing (snippets).
- EU AI/transparency: do not ask or print salary history.

### Never-scored attributes
sex, gender identity, sexual orientation, pregnancy, marital/family status, age/DOB/graduation-year-as-age-proxy (proxy rule is H), race, ethnicity, colour, ancestry, national origin, nationality (keep separate work-authorisation boolean supplied by user), language group (but declared job-relevant language proficiency is scorable), religion/belief, political or union affiliation, disability/handicap, health, genetic information, photo, disputes with former employers.
