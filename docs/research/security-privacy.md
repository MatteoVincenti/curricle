# Security and privacy

Threats that reach a tool which reads untrusted documents and drives an agent.

The claims come from [`sources.json`](sources.json), read on 2026-12-22. "Snippet" marks a claim taken from a search result whose page was not opened.

## Claims

### `owasp-llm-2026`

The current OWASP GenAI LLM Top 10 is 2026 (published 2026-08-04): LLM01 Prompt Injection, LLM03 Excessive Agency, LLM04 Supply Chain, LLM10 Improper Output Handling.

- Source: [GenAI-Security-Project/GenAI-LLM-Top10 README](https://github.com/GenAI-Security-Project/GenAI-LLM-Top10), published 2026-08-04
- Evidence: official-doc, confidence high
- Limits:
- Decision: Map controls to 2026 IDs.

### `resume-injection-real`

In about 200K real resumes (hireEZ), about 1% contained hidden prompt injections, rising over 1-2 years; over 90% of injected prompts had no explicit instruction.

- Source: [arXiv 2605.28999](https://arxiv.org/abs/2605.28999), published 2026-05-27
- Evidence: preprint, confidence medium
- Limits: Abstract read; proprietary data.
- Decision: Detect by rendering visibility, not only by instruction wording; never add hidden keywords to output.

### `spotlighting`

Spotlighting cut attack success from over 50% to under 2% in the authors' static tests.

- Source: [Hines et al., arXiv 2403.14720](https://arxiv.org/abs/2403.14720), published 2024-03
- Evidence: preprint, confidence high
- Limits: Not adaptive; see next claim.
- Decision: Use datamarking/delimiting as a layer only.

### `adaptive-attacks`

Adaptive attacks bypassed 12 published defences with over 90% success for most; spotlighting exceeded 95% ASR under search attack.

- Source: [Nasr et al., arXiv 2510.09023 (USENIX Security 2026)](https://arxiv.org/abs/2510.09023), published 2025-10
- Evidence: peer-reviewed, confidence high
- Limits: Abstract read directly; the spotlighting-specific figure from a search summary.
- Decision: Security must rest on capability limits: CLI validates every task result and requires human approval for new claims.

### `lopdf-dos`

lopdf before 0.42.0 aborts on deeply nested PDF objects (stack overflow, not catchable).

- Source: [RUSTSEC-2026-0187](https://github.com/rustsec/advisory-db/blob/main/crates/lopdf/RUSTSEC-2026-0187.md), published 2026-06-21
- Evidence: registry-api, confidence high
- Limits: Other parsers not audited.
- Decision: lopdf >=0.42 (latest 0.48.0) and parse in a killable subprocess with limits.

### `zip-xml-advisories`

The zip crate has 2025-2026 advisories (symlink path escape fixed 2.3.0; SUID preservation and abort on oversized symlink fixed 9.0.0; local/central header mismatch fixed 9.0.5); quick-xml before 0.41.0 has two DoS advisories.

- Source: [RustSec advisory-db](https://github.com/rustsec/advisory-db/tree/main/crates/zip), published 2025-2026
- Evidence: registry-api, confidence high
- Limits: Not every zip advisory opened.
- Decision: zip >=9.0.5, quick-xml >=0.41, cargo-audit/deny in CI, never extract DOCX to disk.

### `npm12-scripts`

npm 12 (2026-07-08; latest 12.2.3) blocks dependency lifecycle scripts by default unless allowed by the root allowScripts policy, and disallows git/remote dependencies by default.

- Source: [npm/cli v12.0.0 release notes](https://github.com/npm/cli/releases/tag/v12.0.0), published 2026-07-08
- Evidence: official-doc, confidence high
- Limits:
- Decision: Ship per-platform packages via optionalDependencies, no scripts.

### `npm-trusted-publishing`

npm trusted publishing uses OIDC (npm >=11.5.1, Node >=22.14.0; GitHub, GitLab, CircleCI hosted runners); staged publishing (npm >=11.15.0) requires a maintainer 2FA approval before release.

- Source: [npm Docs](https://docs.npmjs.com/trusted-publishers), published unknown
- Evidence: official-doc, confidence high
- Limits: Trusted publishing does not protect against a compromised CI workflow (May 2026 TanStack incident, search summary only).
- Decision: Trusted publishing restricted to stage publish, protected environment, pinned actions.

### `gh-attest`

GitHub artifact attestations alone give SLSA v1.0 Build L2 (L3 with isolated reusable workflows) and are useful only if verified; immutable releases lock tag and assets and create a release attestation.

- Source: [GitHub Docs](https://docs.github.com/en/actions/concepts/security/artifact-attestations), published unknown
- Evidence: official-doc, confidence high
- Limits:
- Decision: Enable both; document 'gh attestation verify'.

### `gdpr-household`

GDPR does not apply to processing by a natural person in a purely personal or household activity with no professional or commercial connection (Art. 2(2)(c), Recital 18); Art. 9 lists special categories including health and trade-union membership.

- Source: [GDPR (gdpr-info.eu mirror)](https://gdpr-info.eu/recitals/no-18/), published 2016
- Evidence: official-doc, confidence medium
- Limits: Interpretive; no EDPB guidance on this case located.
- Decision: Design for minimisation regardless.

## Working notes

Condensed from the research pass of 2026-12-22. They informed the design; the code and the other documents are authoritative.

### D. Threat model -> control

|threat|control|
|Indirect injection in CV/JD/web (LLM01:2026)|label all third-party text as data in JSON (separate field, random per-task datamark); never concatenate into instructions; CLI validates results against schema + evidence ids; no CLI command reachable from a task result that sends data or deletes; human approval for new claims. Spotlighting is a layer only.|
|Excessive agency (LLM03), improper output handling (LLM10)|results cannot name file paths/URLs/commands; escape text before inserting into Typst markup (pass data via JSON, not string templating).|
|Data exfil via rendered links (cf. EchoLeak CVE-2025-32711)|no remote images/resources in templates; list all URLs in output for review.|
|Hidden text in PDFs|compare extracted spans with visibility (render mode, colour, size, bbox, alpha); report; exclude from agent view.|
|Typst template risk|bundle templates; no third-party package download at render; restrict root.|
|SSRF on URL fetch|prefer no fetch (harness or user supplies text). If fetch: https/http only, resolve then pin IP, reject loopback/private/link-local/metadata/multicast v4+v6 incl. mapped, redirects off or re-validated per hop, size/time caps, no credentials/proxy env surprises (OWASP cheat sheet).|
|Zip bomb/DOCX|read named parts in memory only (word/document.xml etc.), cap entry count, per-entry and total decompressed bytes on the actual stream (not declared size), ratio cap; zip>=9.0.5.|
|Path traversal/symlink|never extract; if ever, reject absolute, "..", symlink entries, mask mode bits; canonicalise under workspace (cap-std 4.0.3); O_NOFOLLOW / symlink_metadata on writes; atomic temp+rename; files 0600, dirs 0700.|
|XXE / billion laughs|parser with no DTD: reject any DOCTYPE; quick-xml>=0.41 (does not expand custom entities by default: verify), or roxmltree with allow_dtd left false (verify option in 0.21.3); depth and attribute caps.|
|PDF parser crash/DoS|child process with timeout, memory limit, size/page cap; lopdf>=0.42; catch_unwind is insufficient for stack overflow/abort; cargo-fuzz targets.|
|Terminal escape injection|single output sink that escapes C0/C1/ESC/bidi/tags for TTY; JSON output escapes too; honour NO_COLOR.|
|Supply chain (LLM04; Shai-Hulud Sept 2025 per GitHub blog)|npm: main package + @scope/bin-{os}-{arch}(-libc) optionalDependencies, no install scripts; OIDC trusted publishing + npm stage publish with 2FA approval; pinned action SHAs; cargo-deny, cargo-audit, lockfile, --locked; artifact attestations + immutable releases (draft, attach, publish); checksums; skill files installed only from the released binary.|
|Agent config poisoning|skill install writes only known paths, shows diff, never overwrites silently.|
Crate versions seen on crates.io 2026-12-22: zip 9.10.0, quick-xml 0.43.0, roxmltree 0.21.3, lopdf 0.48.0, pdf-extract 0.12.1, pdfium-render 0.9.8, docx-rs 0.4.22, typst 0.15.1, cap-std 4.0.3.

### F. GDPR design points (not legal advice)
- Third parties: references, managers, colleagues in documents and git evidence. Do not assume the household exemption. Keep references in a separate store, excluded from render and task payloads unless chosen; minimise; delete command that also purges derived indexes and snapshots.
- Art. 9: health (incl. categorie protette L.68/99), trade-union, religion, politics, ethnicity, sex life. Lexicon-flag on ingest and render; exclude from LLM task payloads by default; explicit per-item opt-in. Photo, birth date, nationality: optional fields.
- "Local-first" is not "stays local": task payloads go to the harness's model provider. State it, show payload preview (--dry-run), support redaction (names, emails, phones of third parties -> placeholders resolved locally).
- No telemetry by default; no personal data in logs; 0600 files; warn if the workspace sits inside a git repo with a remote or ship a .gitignore.
- Italy: art. 111-bis (CV consent line not required; snippet-level).
