# Empirical research on machine-generated text

Which findings may transfer to resumes, and which do not.

The claims come from [`sources.json`](sources.json), read on 2026-12-22. "Snippet" marks a claim taken from a search result whose page was not opened.

## Claims

### `reinhart-style`

Llama 3 and GPT-4o continuing ~500-word English texts differ from humans on Biber features. GPT-4o uses present participial clauses at 5.3x the human rate (d=1.38), 'that'-clause subjects 2.6x (d=0.77), nominalizations 2.1x (d=1.23), phrasal coordination 1.9x (d=0.81), and agentless passive at about half the rate. Instruction-tuned models deviate more than base models. A random forest classifying 7 sources reached 66% accuracy; cross-genre generalization was weak.

- Source: [Reinhart et al., PNAS 122(8) 2025 (arXiv 2410.16107v2; PMC11874169)](https://arxiv.org/abs/2410.16107), published 2025-02 (v2 2025-08-21)
- Evidence: peer-reviewed, confidence high
- Limits: 2024 models; continuation prompts; no resumes; no Italian.
- Decision: Keep participle-tail and nominalization rules as style advice. Never turn these features into an AI-probability score.

### `reinhart-lexicon`

GPT-4o overused words such as camaraderie (162x), tapestry (155x), intricate (119x), underscore (107x), amidst (100x) relative to humans.

- Source: [Reinhart et al. 2025, Table 1](https://arxiv.org/abs/2410.16107), published 2025
- Evidence: peer-reviewed, confidence high
- Limits: GPT-4o and Llama 3 only.
- Decision: Ship lexicons as versioned data files with a model/date stamp, not hardcoded.

### `munoz-news`

On English news, human text has higher lexical diversity (STTR 0.491 vs 0.424-0.466; MTLD 96.5 vs 57.4-94.6), a wider sentence-length spread, more nouns/adjectives and fewer pronouns and auxiliaries than six base LLMs (LLaMa 7-65B, Mistral 7B, Falcon 7B).

- Source: [Munoz-Ortiz, Gomez-Rodriguez, Vilares, Artificial Intelligence Review 57, 2024 (PMC11422446)](https://pmc.ncbi.nlm.nih.gov/articles/PMC11422446/), published 2024-08
- Evidence: peer-reviewed, confidence high
- Limits: Old base (not instruction-tuned) models; news only; text read through NCBI efetch.
- Decision: Bullet-length uniformity is info severity only.

### `kendro-lexdiv`

Texts from ChatGPT-3.5, 4, o4-mini and 4.5 differed from 240 human L1/L2 writers on all six lexical diversity dimensions; the newer o4-mini and 4.5 differed most, and 4.5 had higher diversity with fewer tokens.

- Source: [Kendro, Maloney, Jarvis, arXiv 2508.00086v2](https://arxiv.org/abs/2508.00086), published 2025-11-21
- Evidence: preprint, confidence medium
- Limits: Abstract only read; essay genre.
- Decision: Do not treat low lexical diversity as an AI marker.

### `zanotto-raid`

On the RAID corpus (8 English domains, 11 LLMs, 467,985 texts), human texts tend to have simpler syntax and more diverse semantics and vary more across domains; several features (sentence length) show no clear human/machine pattern, and newer models are more homogeneous among themselves.

- Source: [Zanotto & Aroyehun, arXiv 2507.13614v3](https://arxiv.org/abs/2507.13614), published 2025-09-30
- Evidence: preprint, confidence medium
- Limits: English only; qualitative directions.
- Decision: No single surface statistic as a verdict.

### `kobak-excess`

Excess-vocabulary analysis of 15.1M PubMed abstracts gives a lower bound of 13.5% of 2024 abstracts processed with LLMs (up to 40% in subcorpora); e.g. delves ratio 28.0, underscores 13.8, showcasing 10.7.

- Source: [Kobak et al., arXiv 2406.07016v5 (journal ref Science Advances 2025)](https://arxiv.org/abs/2406.07016), published 2025-07
- Evidence: peer-reviewed, confidence high
- Limits: Biomedical abstracts; 2024 usage.
- Decision: Never claim a document is AI-written from word choice.

### `liang-bias`

Seven GPT detectors misclassified 61.22% on average of 91 human TOEFL essays as AI (near-zero errors on US 8th-grade essays); 19.8% were flagged by all seven; enriching vocabulary cut the false positive rate to 11.77%.

- Source: [Liang et al., Patterns 2023 (arXiv 2304.02819)](https://arxiv.org/abs/2304.02819), published 2023-07
- Evidence: peer-reviewed, confidence high
- Limits: 2023 detectors; small sample.
- Decision: Ship no AI detector and no 'sounds human' score.

### `italian-essays`

On 1,000 Italian student essays (500 human, 500 ChatGPT 3.5): AI had lower sentence-length SD (7.1 vs 14.0 tokens), shorter maximum sentence, fewer adverbs and pronouns, more long words, far lower perplexity; connectives 'in conclusione', 'inoltre', 'tuttavia' were salient; hand edits weakened feature-based classifiers.

- Source: [Sciandra et al., Scientific Reports 16:21499, 2026 (PMC13350967)](https://www.nature.com/articles/s41598-026-51613-9), published 2026-05-02
- Evidence: peer-reviewed, confidence high
- Limits: GPT-3.5, essay genre, students. No study of Italian resumes found (search not exhaustive).
- Decision: Italian connective rule for cover letters only, info severity.

### `emdash`

Em dash presence in medRxiv Discussion sections rose from 4.23% pre-ChatGPT to 11.58% post (20.3% in 2025); the author states it is a population indicator, not a per-document detector. A separate preprint (Freeburg, arXiv 2603.27006) finds model em dash rates vary from 0.0 (Llama) to 9.1 per 1,000 words (GPT-4.1 under suppression).

- Source: [Czuma, arXiv 2606.29540](https://arxiv.org/abs/2606.29540); [Freeburg, arXiv 2603.27006](https://arxiv.org/abs/2603.27006), published 2026-06
- Evidence: preprint, confidence medium
- Limits: Single-author preprints.
- Decision: Em dash rule is consistency only, configurable, info.

### `tricolon-none`

No empirical study measuring three-part-list (rule of three) frequency in LLM text was located in one search.

- Source: [web search](https://www.pangram.com/signs-of-ai-writing), published unknown
- Evidence: community, confidence low, **snippet**
- Limits: One search.
- Decision: Label the triplet rule 'house style'.

### `nber-writing`

In a field experiment with nearly half a million jobseekers on an online labour market, algorithmic writing assistance on resumes raised hires by 8% with no evidence of lower employer satisfaction.

- Source: [Wiles, Munyikwa, Horton, NBER w30886](https://www.nber.org/system/files/working_papers/w30886/w30886.pdf), published 2023
- Evidence: preprint, confidence high
- Limits: Pre-LLM-generation tool; freelancing market; abstract read via OpenAlex.
- Decision: Position lint as correction, not ghostwriting.

### `signal-erosion`

After an AI cover-letter tool launched on Freelancer.com, tailoring and callbacks rose, but the correlation between textual alignment and callbacks fell by 51%; editing time on AI drafts correlated with success; employers shifted to work history. A second paper (Galdin & Silbert) reports signals becoming much less informative.

- Source: [Cui, Dias, Ye, arXiv 2509.25054v2; Galdin & Silbert, arXiv 2511.08785](https://arxiv.org/abs/2509.25054), published 2025-11
- Evidence: preprint, confidence medium
- Limits: Freelance platform, cover letters.
- Decision: Evidence-backed specifics over keyword tailoring; do not promise callback gains from match scores.

### `tilburg-recruiters`

Recruiters were no better than chance at identifying ChatGPT-assisted cover letters; when told, they rated high-quality unassisted letters more positively; AI did not raise interview invitations.

- Source: [Tilburg University, 'Labor Market Signals: The Role of Large Language Models' (accepted 2026)](https://research.tilburguniversity.edu/en/publications/labor-market-signals-the-role-of-large-language-models/), published 2026-02
- Evidence: peer-reviewed, confidence low, **snippet**
- Limits: Search summaries only; journal venue unconfirmed.
- Decision: Do not market recruiter-detection avoidance.

### `self-preference`

In simulated screening, LLM evaluators preferred resumes written by themselves over human-written ones in 67-82% of comparisons; same-model users were 23-60% more likely to be shortlisted.

- Source: [arXiv 2509.00462](https://arxiv.org/abs/2509.00462), published 2025-09
- Evidence: preprint, confidence medium
- Limits: Simulation; summary page read.
- Decision: Do not let the host model's own judgement be the job-match score.

## Working notes

Condensed from the research pass of 2026-12-22. They informed the design; the code and the other documents are authoritative.

### A. Lint rules
Format: id | mechanism | severity | scope | FP risk | BAD -> OK | basis. HS = house style, no empirical source. CG = career-office convention. Severity: E error, W warn, I info. Common fields: span, matched text, rule id, message, basis, suppress (inline or config). Never autofix meaning. Verbatim zones (names, titles, employers, publications, quotes) are excluded.

#### Structure and repetition
1 rep.opening | same first lemma in >=3 bullets of a role or >25% document | W | bullets | med (it past participles/nouns) | "Developed X / Developed Y / Developed Z" -> vary only if actions differ | HS/CG
2 rep.verb | same main verb lemma >=4 per page | I | bullets | med | 4x "managed" -> "managed", "negotiated" | HS
3 rep.phrase | repeated 4-gram across bullets (stopword-filtered) | I | all | low-med | "in a fast-paced environment" twice -> once | HS
4 rep.near-dup | Jaccard on char 5-gram or word-shingle sets >=0.6 (tune); compare across roles and summary | W | bullets | med (similar real duties) | two "Maintained CI pipelines for..." -> merge | HS
5 struct.triplet | regex "A, B, and C" / "A, B e C" in >=3 bullets or >40% of them | I | prose, bullets | high (real lists, tech stacks; exclude proper-noun lists) | "scalable, robust, and efficient" -> "handles 2k req/s" | HS; proxy: Reinhart phrasal coordination 1.9x
6 struct.participle-tail | en: /,\s+(thereby\s+)?\w+ing\b[^.]*[.]?$/ with gloss verb list (ensuring, highlighting, enabling, driving, fostering, demonstrating, showcasing, resulting in); it: /,\s+(garantendo|assicurando|consentendo|permettendo|favorendo|contribuendo a|migliorando|dimostrando)\b/ | W | all | low-med (measured result "..., cutting latency 40%" is fine: downgrade if a number follows) | "Refactored billing, ensuring quality" -> "Refactored billing; incidents 9->2/quarter" | Reinhart 2-5x (en only; it is HS)
7 struct.not-only | "not only ... but also", "non solo ... ma anche" | I | all | low | -> state both facts | HS
8 struct.length-uniformity | CV of bullet word counts <0.15 with n>=6 | I | bullets | high | all 18-19 words -> no forced variation | HS; sentence-length spread findings (Munoz, Sciandra) are from prose, weak transfer
9 struct.bullet-length | >30 words or >2 rendered lines; <4 words | W/I | bullets | med (academic) | CG/HS
10 struct.bullets-per-role | >7, or 0 for recent role | I | roles | med | HS (UMass guidance suggests 3-5, snippet)
11 struct.weak-opening | "Responsible for", "Duties included", "Worked on", "Helped", "Mi occupavo di", "Responsabile di", "Ho collaborato a" | W | bullets | med ("Responsabile di" may be a real title) | "Responsible for deploys" -> "Ran weekly deploys for 6 services" | CG (BU, Harvard Chan guidance, snippet)

#### Claims and specificity
12 claim.unsupported-superlative | best, leading, world-class, expert, unparalleled; migliore, leader, eccellente, massimo | W; E if no evidence id | all | low-med (awards: allow with evidence) | "best-in-class API" -> "API rated X in Y audit" | HS
13 claim.vague-quantity | various, several, numerous, many, multiple, significant(ly), substantial; vari, diversi, numerosi, molteplici, notevolmente, significativamente | W | bullets | med ("diversi" also = different) | "several teams" -> "4 teams" (only from evidence; never invent) | CG
14 claim.no-outcome | role with >=3 bullets and none containing number, unit, or outcome marker | I | role | high (confidential work) | HS/CG
15 claim.number-without-evidence | every numeral/percent/currency/scale word in bullet must match a value in linked evidence (normalize 1.2k=1200, it decimal comma) | E | all generated text | low-med | career-ops and Veridicus do the same
16 claim.ownership-escalation | led/architected/owned/spearheaded; ho guidato/ideato/diretto when evidence ownership level < lead | E | generated | low if ledger typed | career-ledger design
17 claim.skill-without-evidence | skills-section term with no evidence link | W | skills | low | design rule
18 claim.date-overlap-duration | stated years of experience vs computed union of intervals | E | summary | low | HS

#### Cliche and register
19 cliche.en | lexicon with context; W only if the sentence has no number/tool/named object within it, else I | all | med | lexicon: results-oriented/-driven, team player, detail-oriented, hard-working, self-starter, go-getter, proven track record, passionate about, dynamic, motivated, synergy, think outside the box, fast-paced environment, demonstrated ability to, best practices | HS (LinkedIn buzzword lists 2011-2016; career-ops BANNED_PHRASES)
20 cliche.it | lexicon below | same | med | guidance pages (PMI, Jobseeker it; snippet), else HS
21 style.inflated-verb | leverage, utilize, spearhead, orchestrate, delve, foster, showcase, underscore; "fare leva su", "orchestrare", "avvalersi di" | I | all | med (orchestrate is literal in DevOps: exempt before Kubernetes/containers/pipeline) | "utilized Python" -> "used Python" | partial: Kobak/Reinhart excess words (biomedical/general, not resumes)
22 style.intensifier | successfully, effectively, seamlessly, cutting-edge; con successo, efficacemente, all'avanguardia, a 360 gradi | I | all | low | HS
23 style.first-person | en: \b(I|my|me|we|our)\b; it: io, mio/mia/miei + 1st-person verb endings via lexicon (ho, sono, abbiamo) | I | bullets and summary, off for cover letters | en low ("I" as Roman numeral); it med | CG, convention
24 style.passive | en be/been + participle; it "è stato/sono stati + participle" | I | bullets | med | HS/CG
25 style.nominalization-density | share of -tion/-ment/-ance, -zione/-mento/-ità per bullet >30% | I | bullets | high | Reinhart 2.1x (en)
26 style.it-connectives | "Inoltre", "In conclusione", "Tuttavia", "Infine" opening >1 sentence per paragraph | I | it cover letter/summary | med | Sciandra 2026 (GPT-3.5 essays)

#### Consistency
27 cons.tense | en: ended role with present-tense leading verb, or mixed tense within a role; current role may mix (ongoing present, finished past) | W | bullets | med | CG (UMass, snippet)
28 cons.it-bullet-form | mix of nominal ("Gestione di"), participle ("Gestito"), infinitive ("Gestire"), finite ("Ho gestito") openings in one document | W | it | med | HS
29 cons.date-format | more than one pattern (MM/YYYY, Mon YYYY, YYYY); month names in wrong language | W | doc | low | ATS convention/HS
30 cons.date-logic | end<start, future date not marked expected, unexplained overlap; "Present/Attuale/in corso" variants | E/W | entries | low
31 cons.number-format | en 1,234.5 vs it 1.234,5; "%" spacing; currency position | W | doc | med
32 cons.quotes | mixed " ” and « » and straight/curly apostrophes | I | doc | low | HS
33 cons.dash | mixed -, –, — for ranges/asides; em dash count >0 reported as I only | I | doc | low | typography; em dash is not authorship evidence
34 cons.bullet-punct | some bullets end with period, others not; capitalisation | W | bullets | low
35 cons.tech-casing | Javascript/JavaScript, Github/GitHub via canonical list | W | doc | low
36 cons.acronym-expansion | [A-Z]{2,6} never expanded at first use and not in known-tech allowlist; or expanded after first use | I | doc | high (allowlist per domain)
37 cons.language-mix | sentence language differs from document language beyond tech-term allowlist | W | doc | med

#### Matching and safety
38 kw.stuffing | term frequency >4 or >3% of tokens; same skill in >3 places; comma blob >25 items | W | doc | med | HS
39 kw.jd-copy | >=8 consecutive tokens copied from the job post | W | doc | low | Freelancer studies: alignment signal loses value
40 kw.hidden-text | render-level: text with fill = background, render mode 3, font <4pt, off page, alpha 0 | E | PDF | low-med (OCR layers, PDF/UA artifacts) | arXiv 2605.28999
41 uni.invisible | see table B | per table
42 it.calque | suggestions, I or W: "supportare" (-> sostenere, assistere), "implementare" (-> realizzare, introdurre; accepted in IT, keep I), "schedulare" (-> pianificare), "performare" (-> rendere), "approcciare" (-> affrontare), "deliverare" (-> consegnare), "matchare", "customizzare" (-> personalizzare), "eventualmente" used as eventually (-> alla fine), "realizzare" as realise (-> rendersi conto), "applicare per una posizione" (-> candidarsi), "confidente" (-> sicuro), "attitudine" as attitude (-> atteggiamento), "evidenze" (-> prove), "skill" plural/anglicisms (allowlist: stack, deploy, pipeline, backend) | high | HS (general linguistic knowledge; no source verified)
43 it.title-case | English-style capitalisation in Italian headings/months ("Gennaio", "Lingua Inglese") | W | it | low | standard orthography, not sourced here
44 it.d-eufonica / accents | "perchè"->"perché", "E'"->"È", "un pò"->"un po'" | W | it | low | standard orthography

#### Italian cliche lexicon (lemma-match, gender/number variants)
orientato ai risultati; orientato agli obiettivi; team player; spirito di squadra; ottime capacità relazionali / comunicative / organizzative / interpersonali; buone doti comunicative; attitudine al lavoro di gruppo; capacità di lavorare in team; predisposizione al lavoro di squadra; problem solving (bare); capacità di lavorare sotto stress / pressione; proattivo; proattività; dinamico; contesto dinamico e stimolante; giovane e dinamico; flessibile; motivato; fortemente motivato; appassionato di; spiccato; spiccate doti; forte orientamento al cliente; precisione e affidabilità; serietà e puntualità; voglia di mettersi in gioco; in cerca di nuove sfide; crescita professionale; realtà leader del settore; a 360 gradi; valore aggiunto; visione d'insieme; mentalità imprenditoriale; spirito di iniziativa; multitasking; curioso e propositivo; comprovata esperienza; solida esperienza (without years/object); know-how consolidato; best practice; mi ritengo una persona...
