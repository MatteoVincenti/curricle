---
name: add-template
description: Add or change a resume template for PDF and DOCX.
metadata:
  internal: true
---

1. Read `docs/rules/rendering.md`.
2. `crates/curricle-core/src/print.rs`: variant of `Template`, its name, and `Template::ALL`, the only list of templates.
3. `crates/curricle-render/templates/NAME.typ`: start from `classic.typ`. Shared parts are in `lib.typ`.
4. `crates/curricle-render/src/`: file and font in `typeset.rs`, look of the DOCX in `docx.rs`, `profile` in `lib.rs`. If sections move, `reading_order` too.
5. `crates/curricle/src/cli.rs`: a value of `Look` and its `Template`. `prompts/layout.md` and `show_layout` in `tasks.rs`: one line for the person.
6. Tests in `crates/curricle-render/tests/` run over `Template::ALL`.
7. Look at the pages: a short resume, a four page one, English and Italian, A4 and Letter. Say in the pull request what you looked at.
8. `cargo xtask check --changed`.
