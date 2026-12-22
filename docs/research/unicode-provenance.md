# Unicode hygiene, watermarks and provenance

What character cleaning can and cannot do.

The claims come from [`sources.json`](sources.json), read on 2026-12-22. "Snippet" marks a claim taken from a search result whose page was not opened.

## Claims

### `claude-watermark`

Anthropic text-watermarks output of supported Claude models worldwide, including in Claude Code (SynthID-Text based, no added characters; applied less to exact text such as code). Detection is private preview; absence proves nothing; editing can weaken it.

- Source: [Claude Help Center; anthropic.com/news/claude-text-watermark](https://support.claude.com/en/articles/16266773-how-claude-marks-ai-generated-content), published 2026-08-14 (updated 2026-09-01)
- Evidence: official-doc, confidence high
- Limits: No published robustness numbers.
- Decision: Document this to users. Never claim output is unwatermarked, undetectable or human-written.

### `openai-watermark`

Since 2026-12-02 OpenAI watermarks eligible ChatGPT and Codex text in the EU (textGrain); API opt-in elsewhere. At 1% FPR detection is about 80% at 200 tokens and 95% at 400; 10% synonym replacement drops about 92% to 66%, 25% to 17%. Code and outputs under about 200 tokens are outside the Code of Practice requirement.

- Source: [OpenAI, Our approach to EU text provenance rules; Help Center 8912793](https://openai.com/index/eu-text-provenance/), published 2026-10-05, updated 2026-12-08
- Evidence: official-doc, confidence high
- Limits: Vendor's own evaluation on English ELI5.
- Decision: Same as above; a provenance note per harness in docs.

### `art50-dates`

Article 50 applies from 2 August 2026. Regulation (EU) 2026/1744 (Digital Omnibus on AI, OJ 24.7.2026) added Art. 111(4): generative systems on the market before 2 August 2026 had until 2 December 2026 to comply with Art. 50(2) marking.

- Source: [EU Publications Office (CELEX 32026R1744); artificialintelligenceact.eu Art. 111](https://artificialintelligenceact.eu/article/111/), published 2026-07-24
- Evidence: official-doc, confidence high
- Limits: Article text read on an unofficial mirror; only the OJ header read on the official site.
- Decision: State current application, not pending.

### `art50-resume`

Art. 50(2) marking binds providers; the 'deployer' definition excludes personal non-professional activity; the Art. 50(4) text disclosure covers only text published to inform the public on matters of public interest. Art. 50(2) exempts assistive standard editing and non-substantial alteration. On this reading an individual's own job application carries no Art. 50 disclosure duty.

- Source: [AI Act Art. 3(4), 50](https://artificialintelligenceact.eu/article/50/), published 2024/1689 as amended 2026
- Evidence: official-doc, confidence medium
- Limits: No Commission guidance on this case found.
- Decision: No disclosure feature required; document the reading with a disclaimer.

### `wm-limits`

Green-list watermarks are statistically detectable without model access (Kirchenbauer); distortion-free 'undetectable' watermarks can be built from one-way functions (Christ et al.); strong watermarks that resist removal are impossible under stated assumptions (Zhang et al.); recursive paraphrasing sharply lowers detection and spoofing is possible (Sadasivan et al.).

- Source: [arXiv 2301.10226, 2306.09194, 2311.04378, 2303.11156](https://arxiv.org/abs/2311.04378), published 2023
- Evidence: peer-reviewed, confidence high
- Limits: Abstracts read; theoretical assumptions.
- Decision: No watermark detection or removal feature.

### `c2pa-text`

C2PA 2.5 can embed a manifest in unstructured text as Unicode variation selectors U+FE00-FE0F and U+E0100-E01EF (magic C2PATXT), and also defines embedding in PDF (Annex A.4).

- Source: [C2PA Specification 2.5, A.8](https://spec.c2pa.org/specifications/specifications/2.5/specs/C2PA_Specification.html), published 2026
- Evidence: standard, confidence high
- Limits: Annex marked under review.
- Decision: Detect the wrapper, tell the user, keep the raw original; never advertise stripping as a feature.

### `typst-metadata`

Typst 0.15.1 writes Creator 'Typst <version>' by default (overridable or removable), plus author, keywords, title, language; creation date only if set or a timestamp is given.

- Source: [typst crates/typst-pdf/src/metadata.rs v0.15.1](https://github.com/typst/typst/blob/v0.15.1/crates/typst-pdf/src/metadata.rs), published 2026-07-17
- Evidence: source-code, confidence high
- Limits: Producer and XMP behaviour inside krilla not verified.
- Decision: Set metadata deliberately, offer a minimal-metadata option, show it in the validate report.

### `nfkc`

UAX #15 warns that NFKC/NFKD must not be blindly applied to arbitrary text because they erase distinctions that can be semantically important.

- Source: [UAX #15, Unicode 18.0.0](https://www.unicode.org/reports/tr15/), published 2026-08-12
- Evidence: standard, confidence high
- Limits:
- Decision: Store NFC; use NFKC only in throwaway comparison/search keys.

### `utr36-stabilized`

UTR #36 is stabilized, unmaintained since 2014 and partly superseded by UTS #39 (18.0.0, 2026-08-27) and UTS #55.

- Source: [UTR #36 status page](https://www.unicode.org/reports/tr36/), published unknown
- Evidence: standard, confidence high
- Limits:
- Decision: Cite UTS #39, not UTR #36.

### `nnbsp`

U+202F NARROW NO-BREAK SPACE represents the French 'espace fine insecable' around punctuation.

- Source: [Unicode 18.0 core spec chapter 6](https://www.unicode.org/versions/Unicode18.0.0/core-spec/chapter-6/), published 2026
- Evidence: standard, confidence high
- Limits:
- Decision: Keep in French context; warn in en/it.

### `tag-smuggling`

Unicode tag characters U+E0000-E007F render as nothing but can carry ASCII instructions readable by a model.

- Source: [Embrace The Red; ai-job-search posting_guard.py](https://embracethered.com/blog/posts/2024/hiding-and-finding-text-with-unicode-tags/), published 2024
- Evidence: community, confidence high
- Limits: Flag emoji sequences are a legitimate exception.
- Decision: Remove from agent-facing text, decode and report.

## Working notes

Condensed from the research pass of 2026-12-22. They informed the design; the code and the other documents are authoritative.

### B. Unicode policy
Two contexts: INGEST (untrusted; keep raw bytes + hash, build sanitized agent view, report counts) and RENDER/AUTHOR (user text; warn, fix only on request).

| class | code points | detect | default | rationale |
|---|---|---|---|---|
|Tag chars|U+E0000-E007F|range; decode to ASCII (cp-0xE0000)|ingest remove+show decoded, E; render E. Exception: exact RGI flag sequences U+1F3F4 + tags(gbeng/gbsct/gbwls) + U+E007F|prompt smuggling|
|Bidi embed/override|U+202A-202E|set|ingest remove+W; render E unless RTL document|Trojan-source style reordering, UAX #9|
|Bidi isolates/marks|U+2066-2069, 200E, 200F, 061C|set; check pairing|keep in RTL text, else warn+remove from agent view|legit in Arabic/Hebrew|
|ZWSP, word joiner, invisible operators|U+200B, 2060-2064|set|ingest remove; render W|hides keywords/splits tokens|
|ZWJ/ZWNJ|U+200D, 200C|context: emoji ZWJ sequence, Indic/Arabic script neighbours|keep in those contexts; inside Latin word: remove from agent view + flag|legit in Persian, Indic, emoji|
|BOM/ZWNBSP|U+FEFF|position|strip at offset 0; elsewhere warn+remove|encoding artifact|
|Soft hyphen|U+00AD|set|keep in raw; remove in comparison/search; render W|hyphenation; breaks keyword match|
|Variation selectors|U+FE00-FE0F, E0100-E01EF, Mongolian 180B-180D,180F|count consecutive|keep single VS after emoji/CJK/math base; runs >1 = flag, decode, remove from agent view; if C2PATXT magic, report "content credential present" and keep in raw|smuggling vs legit glyph selection vs C2PA 2.5|
|Other default ignorables|034F, 115F-1160, 17B4-17B5, 180E, 206A-206F, 2065, 3164, FFA0, FFF0-FFF8, 1BCA0-1BCA3, 1D173-1D17A, E0080-E0FFF|DerivedCoreProperties Default_Ignorable_Code_Point (UCD 18.0.0)|remove from agent view; W|invisible fillers|
|NBSP|U+00A0|set|keep in render (number+unit, initials); normalise to space in comparison|legit typography|
|Narrow NBSP|U+202F|set + language|keep in fr; W in en/it; space in comparison|French espace fine|
|Other spaces|2000-200A, 205F, 3000|Zs|normalise to U+0020 (W)|extraction noise|
|Ligatures|U+FB00-FB06 (ff fi fl ffi ffl ſt st)|range in extracted text|E in round-trip if in raw extraction of OUR PDF (bad ToUnicode/font feature); expand in comparison; consider disabling ligatures in template|keyword match failure|
|Controls|C0 except \t\n, DEL, C1 0080-009F, ESC|category Cc|remove on ingest; escape on every terminal print|CWE-150|
|Line/para separators|2028, 2029, 0085|set|normalise to \n|parser confusion|
|Private use|E000-F8FF, planes 15-16|category Co|E in our PDF extraction (icon fonts); W on ingest|garbled ATS text|
|Replacement char|FFFD|set|E in round-trip|lost data|
|Mixed-script / confusables|Latin+Cyrillic/Greek in one token|UTS #39 restriction level/skeleton (crate unicode-security 0.1.3)|W on emails, URLs, names, skills; never auto-convert|homoglyph spoofing/keyword evasion|
|Normalization|-|-|store NFC (unicode-normalization 0.1.26); NFKC+casefold only for match keys|UAX #15|
Grapheme counting: unicode-segmentation 1.14.0.

### C. Provenance: must NOT promise
- "Undetectable", "passes AI detectors", "human-written".
- Watermark detection, absence or removal (statistical watermarks live in word choice; Unicode cleaning does not touch them; no public key).
- That cleaning invisible characters removes "AI traces".
- That PDF metadata is anonymous, or that a PDF proves authorship. Do not spoof Producer/Creator to mimic another tool.
- ATS compatibility with any named product, or higher callback rates.
May promise: exactly which characters/metadata are in the file, what our extractor read back, which claims map to which evidence.
