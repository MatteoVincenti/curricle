---
name: add-ingest-adapter
description: Add a reader for a new file format or a new kind of export.
metadata:
  internal: true
---

1. Read `docs/rules/security.md` and `docs/threat-model.md`. A reader is the part that an attacker reaches first.
2. `crates/curricle-core/src/document.rs`: variant of `Format`.
3. `crates/curricle-ingest/src/NAME.rs`, called from `read` in `lib.rs`; recognise it in `detect` by content before extension. Take `Limits`, bound every loop, put hidden text in notes.
4. A new dependency: check maintenance, licence, `unsafe` and default features. Write the result in `docs/research/dependencies.md`.
5. Fixtures are built in code in `crates/curricle-ingest/tests/fixtures/`, with invented people. At least: a normal file, an empty one, a truncated one, one over each limit, one with hidden text.
6. Add the format to the property tests, to `capabilities` in `crates/curricle/src/inspect.rs` and to `docs/user-guide.md`.
7. `cargo xtask check --changed`.
