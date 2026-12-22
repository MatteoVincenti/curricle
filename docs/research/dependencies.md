# Technical dependency evaluation

Rendering, extraction, parsing and data crates, bundled fonts, interchange schemas and skill taxonomies.

The claims come from [`sources.json`](sources.json), read on 2026-12-22. "Snippet" marks a claim taken from a search result whose page was not opened.

## Claims

### `typst-version`

typst, typst-pdf, typst-kit, typst-layout, typst-library, typst-render and typst-assets are all at 0.15.1 (2026-07-17), Apache-2.0, MSRV 1.92 (typst-assets declares none).

- Source: [crates.io API](https://crates.io/api/v1/crates/typst), published 2026-07-17
- Evidence: registry-api, confidence high
- Limits: typst-assets also bundles fonts and data under OFL and other licences listed in its NOTICE file.
- Decision: Pin the typst family to =0.15.1, set project MSRV to 1.92, and ship the typst-assets NOTICE content in third-party notices.

### `typst-world`

The 0.15.1 World trait requires library, book, main, source, file, font and today(offset: Option<Duration>). FileId comes from RootedPath::new(VirtualRoot::Project|Package, VirtualPath::new(..)).intern(). typst-kit offers a FileLoader trait plus FileStore and FontStore helpers.

- Source: [typst v0.15.1 source](https://github.com/typst/typst/blob/v0.15.1/crates/typst-library/src/lib.rs), published 2026-07-17
- Evidence: source-code, confidence high
- Limits: Code not compiled; FontStore/FileStore signatures read partially.
- Decision: Write a small in-house World that serves only embedded templates and in-memory data and returns an error for every package or unknown path. Do not add typst-as-lib or typst-kit's system-files/package features.

### `typst-as-lib`

typst-as-lib 0.18.0 (2026-11-17, MIT) wraps typst ^0.15; filesystem and package resolution are opt-in (packages plus ureq or reqwest features).

- Source: [typst-as-lib README and crates.io](https://github.com/Relacibo/typst-as-lib), published 2026-11-17
- Evidence: official-doc, confidence high
- Limits: Third-party, single maintainer not assessed.
- Decision: Use it as a reference only.

### `typst-data`

Library::builder().with_inputs(Dict) populates sys.inputs, and json() accepts either a path or raw bytes. The json.decode form was removed in 0.15.

- Source: [typst source and 0.15.0 changelog](https://typst.app/docs/changelog/0.15.0/), published 2026-06-15
- Evidence: official-doc, confidence high
- Limits: none
- Decision: Serve the resume as a virtual /data.json and read it with json("/data.json"); never splice user text into Typst markup and never call eval in templates.

### `typst-pdf-standards`

typst-pdf supports PDF 1.4 to 2.0, PDF/A-1b through 4e and PDF/UA-1 (not UA-2). Tagged PDF is on by default. Compatible standards can be combined since 0.15, e.g. UA-1 with A-2a; UA-1 is incompatible with PDF 2.0 and A-4.

- Source: [Typst PDF reference and PdfOptions source](https://typst.app/docs/reference/pdf/), published 2026-07
- Evidence: official-doc, confidence high
- Limits: Passing Typst's validator does not guarantee correct text extraction (issue 4225 reports veraPDF-valid files with wrong text).
- Decision: Export with standards [a-2a, ua-1], tagged=true; require document title and lang in every template.

### `typst-repro`

PdfOptions has ident, creator, timestamp, page_ranges, standards, tagged and pretty. A creation date is written only from document(date:) or, if auto, from the options timestamp; the default timestamp is None.

- Source: [typst-pdf lib.rs and metadata.rs](https://github.com/typst/typst/blob/v0.15.1/crates/typst-pdf/src/metadata.rs), published 2026-07-17
- Evidence: source-code, confidence high
- Limits: Byte-for-byte determinism across runs and platforms was not tested.
- Decision: Pass an explicit timestamp (input or SOURCE_DATE_EPOCH), a stable ident and a fixed creator string; add a double-render byte-equality test.

### `typst-layout-introspection`

compile::<PagedDocument> returns pages() (each with a frame) and introspector(), and typst-render renders a Page to a pixmap with RenderOptions{pixel_per_pt, render_bleed}.

- Source: [typst-layout and typst-render source](https://github.com/typst/typst/blob/v0.15.1/crates/typst-layout/src/document.rs), published 2026-07-17
- Evidence: source-code, confidence high
- Limits: No built-in overflow report was found; the frame walk described here is a design proposal.
- Decision: Check pages().len() against the budget, walk frame items for content beyond margins, refit by changing sys inputs, and export PNG through typst-render for visual checks.

### `typst-softhyphen`

Hyphenation inserts a hyphen that maps to U+00AD in the text layer. When it shares a glyph with a typed hyphen, only ActualText distinguishes them and not every reader honours it.

- Source: [typst shaping.rs and issue 9129 (closed as duplicate of 526)](https://github.com/typst/typst/issues/9129), published 2026-12-03
- Evidence: source-code, confidence high
- Limits: Viewer and ATS behaviour varies; not tested here.
- Decision: Set text(hyphenate: false) and par(justify: false); have the validator flag any U+00AD in extracted text.

### `typst-combining`

Open issues report wrong or duplicated extraction for complex-script shaping and for GPOS-positioned combining marks (issues 4225 and 8767), including with 0.15.1.

- Source: [typst issue tracker](https://github.com/typst/typst/issues/8767), published 2026-12
- Evidence: community, confidence medium
- Limits: Reports concern combining sequences and non-Latin scripts; precomposed Italian letters are not reported as affected.
- Decision: NFC-normalise all text before rendering and include accented Italian strings in round-trip tests.

### `typst-ligatures-smallcaps`

text.ligatures defaults to on and can be disabled; smallcaps use smcp/c2sc features and were among the glyph-mapping cases in issue 526, since marked completed.

- Source: [typst source and issue 526](https://github.com/typst/typst/issues/526), published 2025-04-01
- Evidence: source-code, confidence medium
- Limits: The effect of tracking on extractors (spurious spaces between letters) is general extractor behaviour that was not verified here.
- Decision: In templates set ligatures: false, tracking: 0pt, fallback: false; do not use smallcaps.

### `typst-advisory-deps`

typst 0.15.1 pulls hayagriva 0.10.1 -> citationberg 0.7.0 -> quick-xml ^0.38, which RUSTSEC-2026-0194/0195 mark as vulnerable (patched >=0.41). It also pulls ttf-parser and rustybuzz (advisories: unmaintained), plus paste, bincode 1.x, yaml-rust and serde_yaml 0.9.

- Source: [typst Cargo.lock, crates.io dependencies, RustSec](https://github.com/rustsec/advisory-db/tree/main/crates/quick-xml), published 2026-06-29
- Evidence: source-code, confidence high
- Limits: Lockfile is Typst's workspace lock; a new resolution may differ in patch versions, but ^0.38 cannot reach 0.41.
- Decision: Add documented per-advisory ignores in deny.toml (reachable only through bibliography/CSL features the World does not feed with untrusted files) and revisit at Typst 0.16.

### `typst-size`

The lockfile closure of typst, typst-pdf, typst-layout and typst-assets is about 307 crates (309 with typst-render). Official typst CLI archives are 14-22 MB compressed.

- Source: [typst v0.15.1 Cargo.lock and release assets](https://github.com/typst/typst/releases/tag/v0.15.1), published 2026-07-17
- Evidence: direct-observation, confidence medium
- Limits: Count computed from the workspace lock, not from a resolution of our project; CLI size is a proxy, our binary was not built.
- Decision: Accept Typst as the dominant dependency; put PNG preview behind a feature and measure size with the first prototype.

### `typst-embedded-fonts`

typst-assets (feature fonts) embeds Libertinus Serif (6 files), New Computer Modern (4) and NewCM Math (3), DejaVu Sans Mono (4) and Foxit substitute fonts for the standard 14. There is no proportional sans.

- Source: [typst-assets repository](https://github.com/typst/typst-assets/tree/main/files/fonts), published 2026-07-17
- Evidence: source-code, confidence high
- Limits: Directory listing is of the default branch; text fonts total roughly 9.7 MB by summed file sizes.
- Decision: Leave the fonts feature off and embed only the chosen resume fonts.

### `hayro`

hayro 0.10.0 (2026-12-07, Apache-2.0 OR MIT, MSRV 1.92) exposes a Device trait with positioned glyph runs, Glyph::as_unicode(), and begin_marked_content with the property dictionary, so ActualText can be honoured. Its README warns that untrusted input can still cause timeouts or OOM.

- Source: [hayro repository](https://github.com/LaurenzV/hayro), published 2026-12-07
- Evidence: source-code, confidence high
- Limits: Unicode extraction is described as experimental in its example; word and line reconstruction and ActualText substitution are ours to write. Same main author as krilla, so errors may correlate.
- Decision: Use hayro-syntax plus hayro-interpret as extractor A.

### `pdf-extract`

pdf-extract 0.12.1 (2026-09-16, MIT) is built on lopdf ^0.42, offers an OutputDev callback with transform, width and string per character, has no ActualText handling found by code search, and has open panic reports.

- Source: [pdf-extract repository and crates.io](https://github.com/jrmuizel/pdf-extract), published 2026-09-16
- Evidence: source-code, confidence medium
- Limits: ActualText absence rests on GitHub code search; extraction quality on Typst output untested.
- Decision: Use it as extractor B and run both extractors in a child process with time and memory limits for imported PDFs.

### `lopdf-advisory`

lopdf below 0.42.0 aborts with a stack overflow on deeply nested objects (RUSTSEC-2026-0187). Current lopdf is 0.48.0 (2026-12-04).

- Source: [RustSec](https://rustsec.org/advisories/RUSTSEC-2026-0187.html), published 2026-06-21
- Evidence: registry-api, confidence high
- Limits: Read from the advisory-db markdown.
- Decision: Require lopdf >=0.42 transitively via cargo-deny.

### `pdf-other`

pdf_oxide 0.3.78 (MIT OR Apache-2.0) is about 13 months old, mostly one contributor, with a very broad scope and heavy dependencies; mupdf 0.8.0 is AGPL-3.0; pdfium-render 0.9.8 is MIT OR Apache-2.0 but needs the PDFium native library (about 3.8-4.2 MB compressed per platform from bblanchon/pdfium-binaries).

- Source: [crates.io and GitHub](https://crates.io/api/v1/crates/pdf_oxide), published 2026-12
- Evidence: registry-api, confidence high
- Limits: pdf_oxide benchmark claims are self-reported and not checked.
- Decision: Exclude mupdf and pdf_oxide from the shipped binary; optionally use pdfium or pdftotext as a CI-only oracle.

### `zip-advisories`

zip had several 2026 advisories in extraction paths; patched versions are >=9.0.0 and >=9.0.5 for the local/central header differential. Current is 9.10.0 (2026-12-18, MIT, MSRV 1.89). Header consistency checking is opt-in.

- Source: [RustSec and crates.io](https://rustsec.org/advisories/RUSTSEC-2026-0548.html), published 2026-10-22
- Evidence: registry-api, confidence high
- Limits: Archive bomb limits are application logic.
- Decision: Never call extract(); read named entries in memory, cap entry count, per-entry and total inflated bytes with Read::take, reject has_overlapping_files(), and call validate_header_consistency().

### `docx-writers`

docx-rs 0.4.22 (MIT) depends on zip ^8.6.0, which the 2026 zip advisories mark as affected; rdocx 0.18.0 uses zip 9 but dates from February 2026 and pulls ttf-parser.

- Source: [crates.io dependency API](https://crates.io/api/v1/crates/docx-rs/0.4.22/dependencies), published 2026-07-21
- Evidence: registry-api, confidence high
- Limits: The affected zip functions are extraction ones that a writer does not call.
- Decision: Read and write the small DOCX subset by hand with zip 9 plus quick-xml 0.43.

### `quick-xml-advisory`

quick-xml below 0.41.0 has a quadratic attribute-check DoS and unbounded NsReader namespace allocation. Current is 0.43.0.

- Source: [RustSec](https://rustsec.org/advisories/RUSTSEC-2026-0195.html), published 2026-06-29
- Evidence: registry-api, confidence high
- Limits: none
- Decision: Use >=0.43 and cap XML part size and depth.

### `html-stack`

dom_smoothie 0.20.0 (MIT, MSRV 1.85) is an actively maintained readability.js port with max_elements_to_parse; htmd 0.8.1 is Apache-2.0; scraper 0.29.0 is ISC; html2md is GPL-3.0+; html-to-markdown-rs 4.1.1 requires Rust 1.99.

- Source: [crates.io and dom_smoothie README](https://github.com/niklak/dom_smoothie), published 2026-11/12
- Evidence: registry-api, confidence high
- Limits: Extraction quality on job boards not tested.
- Decision: Use dom_smoothie then htmd; add scraper only for JSON-LD JobPosting; exclude html2md.

### `ureq-ssrf`

ureq 3.6.0 calls a pluggable unversioned::resolver::Resolver for each connection and connects to the returned addresses; max_redirects(0) returns the 3xx response; the default config reads proxy settings from the environment, in which case the proxy may resolve names instead.

- Source: [ureq source](https://github.com/algesten/ureq/blob/main/src/config.rs), published 2026-12-05
- Evidence: source-code, confidence high
- Limits: The resolver API is explicitly outside semver guarantees; source read from main, not the 3.6.0 tag.
- Decision: Use ureq with a filtering resolver, proxy(None), max_redirects(0) and a manual redirect loop; pin the exact ureq version.

### `reqwest-ip-literal`

hyper-util's HttpConnector skips the DNS resolver when the host is already an IP literal, so a resolver-only filter in reqwest misses literal private addresses.

- Source: [hyper-util source](https://github.com/hyperium/hyper-util/blob/master/src/client/legacy/connect/http.rs), published unknown
- Evidence: source-code, confidence high
- Limits: Master branch.
- Decision: Validate the URL host literal before every hop regardless of client; prefer ureq (sync, no async runtime).

### `tls-advisories`

rustls needs >=0.23.46 and rustls-webpki >=0.103.16 to clear 2026 advisories; url needs >=2.5.9 (stack overflow in origin()).

- Source: [RustSec](https://rustsec.org/advisories/RUSTSEC-2026-0382.html), published 2026-10/11
- Evidence: registry-api, confidence high
- Limits: none
- Decision: Commit Cargo.lock and enforce these floors in CI.

### `serde-json-advisories`

serde_json below 1.0.157 has two 2026-12-06 advisories (RawValue-related stack overflow and validation bypass); below 1.0.156 has a UB issue with bool map keys.

- Source: [RustSec](https://rustsec.org/advisories/RUSTSEC-2026-0650.html), published 2026-12-06
- Evidence: registry-api, confidence high
- Limits: none
- Decision: Require serde_json >=1.0.157.

### `yaml`

serde_yaml is deprecated (2024); serde_yml and libyml are flagged unsound and unmaintained with no patch. serde-saphyr 3.1.0 (2026-12-13, MSRV 1.89) forbids unsafe and offers configurable resource budgets. serde_norway's last release is 0.9.42 (2024-12).

- Source: [RustSec, crates.io, serde-saphyr README](https://github.com/bourumir-wyngs/serde-saphyr), published 2026-12-13
- Evidence: registry-api, confidence high
- Limits: No independent audit of serde-saphyr found.
- Decision: Use serde-saphyr with a Budget, only if YAML input is needed; use TOML for configuration.

### `chrono-unmaintained`

RUSTSEC-2026-0543 marks chrono as unmaintained (maintainer is winding it down). jiff is at 1.1.1 (2026-12-09).

- Source: [RustSec and chrono issue 1768](https://github.com/chronotope/chrono/issues/1768), published 2026-09-14
- Evidence: registry-api, confidence high
- Limits: chrono still published 0.4.46 on 2026-12-10.
- Decision: Use jiff; do not add chrono directly.

### `cargo-dist`

cargo-dist is maintained: v0.34.0 released 2026-11-02 and commits through December 2026; repository not archived.

- Source: [axodotdev/cargo-dist on GitHub](https://github.com/axodotdev/cargo-dist/releases), published 2026-11-02
- Evidence: direct-observation, confidence high
- Limits: 353 open issues and PRs; maintainer capacity not assessed.
- Decision: Use cargo-dist with release-plz.

### `fonts-rfn`

In google/fonts OFL.txt, Source Sans 3 (RFN 'Source'), Carlito, Lato, IBM Plex and Merriweather declare Reserved Font Names; Inter, Source Serif 4, Noto, Atkinson Hyperlegible Next, Libre Franklin, Open Sans and EB Garamond headers declare none.

- Source: [google/fonts repository](https://github.com/google/fonts/tree/main/ofl), published unknown
- Evidence: official-doc, confidence medium
- Limits: Only the OFL header lines were read; upstream repositories may declare differently (check Source Serif at adobe-fonts). Glyph coverage was inferred from latin-ext subsets, not from cmaps.
- Decision: Embed unmodified upstream files (never pre-subset or instance them ourselves for fonts with RFN) with their OFL.txt, and add a CI glyph-coverage test.

### `jsonresume`

JSON Resume moved to the jsonresume.org monorepo (packages/schema); the old resume-schema and resume-cli repositories are archived. @jsonresume/schema is 1.11.0 (2026-11-23), MIT, JSON Schema draft-07, additional properties allowed.

- Source: [jsonresume.org monorepo and npm registry](https://github.com/jsonresume/jsonresume.org/tree/master/packages/schema), published 2026-11-23
- Evidence: official-doc, confidence high
- Limits: The in-repo Rust crate json-resume-serde 0.3.0 is not published on crates.io.
- Decision: Support JSON Resume 1.x as import/export only, preserve unknown fields, vendor schema.json for validation, keep our own evidence model as the source of truth.

### `alternatives`

WeasyPrint is at 70.0 (Python >=3.10); Chromium's printToPDF tagged output option is marked experimental in CDP; Tectonic 0.17.0 is a XeTeX-based engine; genpdf has not been released since 2021; printpdf is at 0.14.0 and krilla at 0.8.2.

- Source: [PyPI, devtools-protocol, crates.io](https://github.com/ChromeDevTools/devtools-protocol/blob/master/pdl/domains/Page.pdl), published 2026
- Evidence: registry-api, confidence high
- Limits: Their extraction quality was not evaluated.
- Decision: Stay with embedded Typst; the others add external runtimes or require writing layout ourselves.

### `tax-esco`

ESCO v1.2.1 (December 2025) has 3,039 occupations and 13,939 skills/knowledge concepts with labels in 28 languages incl. Italian and English; formats CSV, ODS, RDF, TTL, XML, JSON-LD.

- Source: [ESCO API (live query) and download page](https://ec.europa.eu/esco/api/search?type=skill&language=it&limit=1&selectedVersion=v1.2.1), published 2025-12
- Evidence: registry-api, confidence high
- Limits: Download size not verified; download requires an emailed link after accepting a privacy statement, so CI cannot fetch it anonymously.
- Decision: Use ESCO as primary EN/IT taxonomy; vendor a preprocessed, version-pinned subset built by a maintainer.

### `tax-esco-licence`

ESCO may be downloaded, reproduced and reused free for any purpose under Commission Decision 2011/833/EU, provided tools print 'This service uses the ESCO classification of the European Commission.' and mark modifications.

- Source: [ESCO download conditions](https://esco.ec.europa.eu/en/use-esco/download/privacy-statement), published unknown
- Evidence: official-doc, confidence high
- Limits: Not an SPDX licence; keep separate from code licence.
- Decision: Add acknowledgement to --version/about and a NOTICE file; state it is adapted.

### `tax-onet`

O*NET 31.1 database is CC BY 4.0 with required attribution and change notice; text zip is 13,184,727 bytes; US occupations, English.

- Source: [O*NET Resource Center](https://www.onetcenter.org/license_db.html), published 2026
- Evidence: official-doc, confidence high
- Limits: No Italian; O*NET trademark rules.
- Decision: Optional add-on for English technology names.

### `tax-lightcast`

Lightcast Open Terms allow copying and redistributing datasets only for non-commercial purposes (commercial needs written contract), require attribution and forbid adding restrictions; API access is now on a contract basis.

- Source: [Lightcast Open Terms of Use (updated 2025-07-14) and Open Skills FAQ](https://legal.lightcast.io/lightcast-legal/open-terms-of-use), published 2025-07-14
- Evidence: official-doc, confidence high
- Limits:
- Decision: Do not bundle or depend on Lightcast: non-commercial restriction is incompatible with an open-source licence.

## Working notes

Condensed from the research pass of 2026-12-22. They informed the design; the code and the other documents are authoritative.

### Recommended dependency set (crates.io, 2026-12-22)
Format: crate version | licence | release | MSRV. MSRV "-" = not declared. "adv" = RustSec.

Render
- typst, typst-layout, typst-pdf, typst-render(feature preview) 0.15.1 | Apache-2.0 | 2026-07-17 | 1.92
- typst-kit 0.15.1: skip, or default-features=false. Never enable system-packages, universe-packages, system-downloader, scan-fonts, system-files.

Extraction
- hayro-syntax, hayro-interpret 0.10.0 | Apache-2.0 OR MIT | 2026-12-07 | 1.92 (typst-library separately uses hayro-syntax 0.7.x, so two versions compile)
- pdf-extract 0.12.1 | MIT | 2026-09-16 | - (lopdf ^0.42; adv RUSTSEC-2026-0187 fixed in 0.42)

Containers and XML
- zip 9.10.0 | MIT | 2026-12-18 | 1.89 | adv fixed >=9.0.5. default-features=false, features deflate only.
- quick-xml 0.43.0 | MIT | 2026-12-20 | 1.86 | adv 2026-0194/0195 fixed 0.41

HTML / HTTP
- dom_smoothie 0.20.0 | MIT | 2026-11-21 | 1.85
- htmd 0.8.1 | Apache-2.0 | 2026-12-20 | -
- scraper 0.29.0 | ISC | 2026-10-21 | -
- ureq 3.6.0 | MIT OR Apache-2.0 | 2026-12-05 | 1.85
- rustls 0.23.49 | Apache-2.0 OR ISC OR MIT | 2026-12-11 | 1.71 (>=0.23.46; 0.24 is dev)
- url 2.5.9 | MIT OR Apache-2.0 | 2026-11-20 | 1.63 (adv 2026-0592)
- ipnet 2.12.3 | MIT OR Apache-2.0 | 2026-11-29

CLI and data
- clap 4.6.10 (2026-11-24, 1.85), clap_complete 4.6.12 (2026-11-16), clap_mangen 0.3.4 (2026-11-16) | MIT OR Apache-2.0
- serde 1.0.230 (2026-12-08, 1.71); serde_json 1.0.157 (2026-12-07, adv 2026-0649/0650/0659 fixed) | MIT OR Apache-2.0
- toml 1.2.3 (2026-11-25), toml_edit 0.25.22 (2026-12-17) | MIT OR Apache-2.0 | 1.85
- serde-saphyr 3.1.0 | MIT OR Apache-2.0 | 2026-12-13 | 1.89
- csv 1.4.0 | Unlicense/MIT | 2025-10-17 | 1.73
- schemars 1.2.3 | MIT | 2026-10-12 | 1.74
- jsonschema 0.67.0 | MIT | 2026-12-20 | 1.85 (set default-features=false to drop reqwest/TLS resolution of remote $ref)
- thiserror 2.0.21 (2026-09-23); anyhow 1.0.105 (2026-11-23, adv 2026-0190 fixed 1.0.103) | MIT OR Apache-2.0. miette 7.6.0 (Apache-2.0, 2025-04-27) only if span diagnostics are wanted.
- sha2 0.11.3 | MIT OR Apache-2.0 | 2026-11-30 | 1.88. blake3 1.8.9 unnecessary.
- jiff 1.1.1 | Unlicense OR MIT | 2026-12-09 | 1.85. Alternative time 0.3.55 (adv 2026-0009 fixed 0.3.47).

Text
- unicode-normalization 0.1.26 ((MIT OR Apache-2.0) AND Unicode-3.0, 2026-10-16); unicode-segmentation 1.14.0 (2026-12-08, 1.85). unicode-bidi 0.3.18 and icu 2.4.0 not needed directly for EN/IT.
- regex 1.13.2 (2026-11-18); aho-corasick 1.1.5 (2026-08-03)
- whatlang 0.18.0 | MIT | 2025-10-16 (small; restrict to Eng/Ita via allowlist). lingua 1.8.0 Apache-2.0 2026-03-09 is the heavier alternative: default-features=false, features english, italian (Italian model crate about 2.2 MB compressed).
- rust-stemmers 1.2.0 | MIT/BSD-3-Clause | 2019-11-17; has Italian and English. Old but no advisory; vendorable.

Filesystem and misc
- fs4 1.1.1 (MIT OR Apache-2.0, 2026-12-02, 1.75); tempfile 3.27.0 (2026-03-11); ignore 0.4.35 (2026-11-22, 1.88) / walkdir 3.1.1 (2026-12-12); camino 1.2.6 (2026-09-15); tracing 0.1.45 + tracing-subscriber 0.3.24 (MIT, 2026-12-14); include_dir 0.7.4 (MIT, 2024-06) or rust-embed 8.14.0 (MIT, 2026-11-11); include_bytes! is enough for a few fonts.

Test and tooling
- insta 1.49.0 (Apache-2.0), proptest 1.12.0 (1.88), assert_cmd 2.2.2, predicates 3.1.4, libfuzzer-sys 0.4.13
- cargo-fuzz 0.13.2, cargo-nextest 0.9.154, cargo-deny 0.22.3 (needs 1.95 to build), cargo-dist 0.34.0, cargo-vet 0.10.5, release-plz 0.5.0

MSRV floor = 1.92 (Typst, hayro). No other RustSec entry was found for the recommended direct crates in the advisory-db tree filter; the filter was by crate name and does not replace running cargo-deny on a real lockfile.

### Typst embedding sketch
World (Send + Sync, comemo-tracked):
- library(): &LazyHash<Library> = Library::builder().with_inputs(dict).build()  (needs trait typst::LibraryExt)
- book(): &LazyHash<FontBook>
- main(): RootedPath::new(VirtualRoot::Project, VirtualPath::new("main.typ")?).intern()
- source(id) / file(id): match id.get().root(): Package(_) -> Err(FileError::AccessDenied or Package(PackageError::Other)); Project -> lookup in HashMap {main.typ, template.typ, data.json}; else NotFound
- font(i): from Vec<Font> built with Font::iter(Bytes::new(STATIC_BYTES))
- today(_): None, or the fixed input date
typst::compile::<PagedDocument>(&world) -> Warned{output, warnings}; treat warnings (unknown font family, layout non-convergence) as errors in tests.
typst_pdf::pdf(&doc, &PdfOptions{ ident: Smart::Custom(..), creator: Smart::Custom(Some(..)), timestamp: Some(Timestamp::new_utc(dt)), standards: PdfStandards::new(&[PdfStandard::A_2a, PdfStandard::Ua_1])?, tagged: true, ..Default::default() })
Preview: typst_render::render(&doc.pages()[i], &RenderOptions{pixel_per_pt, render_bleed:false}).encode_png()
Fit: page count = doc.pages().len(); positions via `#metadata(..) <label>` queried through doc.introspector() or by walking page.frame items; iterate over a bounded ladder of spacing/size inputs, never below a minimum font size.

Template preamble:
```
#set document(title: data.name, author: data.name, date: none)
#set text(lang: data.lang, hyphenate: false, ligatures: false, fallback: false, tracking: 0pt)
#set par(justify: false)
```
(date: none suppresses the PDF date; use auto if the options timestamp should be written.)

### Extraction validator
hayro: implement Device; draw_glyph_run -> for g in run.glyphs(): g.as_unicode() (BfString), g.transform() composed with the run/page transform. begin_marked_content(tag, props): if props has ActualText, emit it once and suppress the glyph text until the matching end_marked_content (keep a stack). Entry points: hayro_syntax::Pdf::new(bytes), hayro_interpret::{Context::new, InterpreterSettings, InterpreterCache, interpret_page}; see hayro-interpret/examples/extract_html.rs.
pdf-extract: extract_text_from_mem(_by_pages), or custom OutputDev::output_character(trm, width, spacing, font_size, char). It panics on some inputs: subprocess or catch_unwind plus subprocess (stack overflow and OOM abort cannot be caught).
Compare after NFC, whitespace collapsing; count U+00AD, U+FFFD, private-use and ligature codepoints separately instead of silently normalising them.

### zip hardening
ZipArchive::new; limit len(); decompressed_size() as early reject (declared values are attacker-controlled); has_overlapping_files(); validate_header_consistency(); by_name of only the needed parts (word/document.xml, styles.xml, numbering.xml, _rels, [Content_Types].xml; ODT content.xml); wrap in Read::take(limit). No extract(), no ZipStreamReader.
ODT: same zip + quick-xml. RTF: rtf-parser 0.5.0 (MIT, 2026-11-09), not evaluated; recommend leaving RTF out of v1. Older .doc: out of scope.

### SSRF procedure
Per hop: parse with url; allow only http/https (prefer https), no userinfo, ports 80/443; if host is an IP literal, check it; resolver resolves once, rejects if any address is non-public, returns only vetted SocketAddrs (ureq connects to exactly these, which pins against rebinding). Agent: proxy(None), max_redirects(0), timeout_global, max_response_header_size; body via with_config().limit(n); max 5 manual redirects, resolving Location against the current URL.
Block at least: 0/8, 10/8, 100.64/10, 127/8, 169.254/16, 172.16/12, 192.0.0/24, 192.0.2/24, 192.168/16, 198.18/15, 198.51.100/24, 203.0.113/24, 224/4, 240/4; ::/128, ::1, fc00::/7, fe80::/10, ff00::/8, 2001:db8::/32; unwrap IPv4-mapped (::ffff:0:0/96), NAT64 64:ff9b::/96 and 6to4 2002::/16 and re-check. (List from general networking knowledge, verify against IANA special-purpose registries.)

### deny.toml ignores expected from Typst
RUSTSEC-2026-0194, -0195 (quick-xml 0.38 via citationberg), -0192 (ttf-parser), -0206 (rustybuzz), plus likely unmaintained entries for paste (2024-0436), bincode (2025-0141), yaml-rust (2024-0320). pdf-extract may add further unmaintained entries (e.g. through postscript/type1 crates: not checked beyond name filter). Our own zip 9 / quick-xml 0.43 coexist with older copies.

### Fonts (google/fonts file sizes, bytes; variable TTF unless noted)
- Source Sans 3: 646340 + italic 395372 (RFN 'Source'); upstream release 3.052R also has static TTF zip 2.48 MB
- Source Serif 4: 1209508 + 855432 (no RFN in google/fonts header)
- Libre Franklin: 187436 + 206092 (no RFN)
- Atkinson Hyperlegible Next: 114552 + 123916 (no RFN)
- Open Sans: 532636 + 583992; Inter: 876576 + 906596; Noto Sans: 2049096 + 2322640 (no RFN)
- IBM Plex Sans 537244 + 599624; Plex Serif static about 163-174 KB per style (RFN 'Plex')
- Carlito static 615-808 KB per style (RFN; metric-compatible with Calibri is general knowledge, not re-verified); Lato static about 650-720 KB (RFN)
- Liberation: OFL per README; sizes not checked.
All checked families list latin and latin-ext subsets. Typst 0.15: omit "Variable"/"VF" from family names.

### JSON Resume 1.11.0
Top level: $schema, basics, objective, work, volunteer, education, awards, certificates, publications, skills, languages, interests, references, projects, meta, custom.
basics: name, label, image, email, phone, url, summary, location{address,postalCode,city,countryCode,region}, profiles[], custom.
work: name, location, description, position, type, url, startDate, endDate, summary, highlights, keywords, skills, custom.
meta: canonical, version, lastModified, language (BCP 47), translations[{language,url}].
Recent additions: languages[].scale{framework,level}, skills[].id and skills refs on work/volunteer/education/projects (1.9.0); inline Markdown in prose fields and meta.language (1.8.0; strip for PDF text); publications authors/volume/issue/pages/identifiers and references relationship/organization/date/availableOnRequest (1.7.0); projects[].summary preferred over description (1.6.0).
Dates: YYYY, YYYY-MM or YYYY-MM-DD; missing endDate = current. Draft-07; SPEC.md is normative prose; conformance/manifest.json in packages/schema is usable as test fixtures.
Gaps for this product (my assessment): no provenance/evidence links, no stable ids on most entries or highlights, no structured metrics, one document per language.
npm: @jsonresume/schema 1.11.0 (2026-11-23, MIT); resume-schema 1.0.1 deprecated; resume-cli 3.11.0 (2026-12-12); resumed 7.1.0 (2026-10-19).

### Renderer alternatives (brief)
- Headless Chromium: external runtime, tagged PDF option marked experimental in CDP, PDF/A not offered by that command's parameters as far as read.
- WeasyPrint 70.0: Python runtime plus native libs.
- Tectonic 0.17.0: TeX toolchain, downloads support bundles by design (general knowledge, not re-verified); hard to keep offline and tagged.
- krilla 0.8.2 directly: tagged/PDF-A/UA capable, but we would write line breaking and layout.
- printpdf 0.14.0 (MIT AND BSD-3-Clause, 2026-12-19): low-level. genpdf 0.2.0: stale since 2021.

### Taxonomy implementation
- ESCO API: `https://ec.europa.eu/esco/api/search?type=skill|occupation&language=it&limit=N&selectedVersion=v1.2.1` -> `total`, `_embedded.results[].title`. Live totals: skill 13939, occupation 3039.
- Download: https://esco.ec.europa.eu/en/use-esco/download (choose version, content, CSV, language; emailed link). Preferred + non-preferred labels per language (use as alias dictionary). Required string: "This service uses the ESCO classification of the European Commission."
- O*NET: https://www.onetcenter.org/dl_files/database/db_31_1_text.zip (13.18 MB; also csv, json). Attribution: database name, USDOL/ETA, CC BY 4.0, note modifications.
- Lightcast: exclude.
