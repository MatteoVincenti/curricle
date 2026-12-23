---
name: add-lint-rule
description: Add or change a writing rule of the resume linter in English or Italian. Use when a phrase, a pattern or a typographic habit should be reported.
metadata:
  internal: true
---

1. Read `docs/rules/language.md`. Look for a rule that already covers the case: `grep -n '^id' crates/curricle-text/rules/*.toml`.
2. `cargo xtask new rule NAME` adds a skeleton to `en.toml`. The same rule for Italian goes in `it.toml`, written from Italian texts; a rule valid for every language goes in `common.toml`.
3. Fill in every field. `examples` must match, `counterexamples` must not: include the closest honest use of the same words. `source` is the identifier of a claim in `docs/research/sources.json`, or `editorial` for a judgement of this project.
4. Choose the severity: `error` stops the text and is only for damage or for what a person forbade; `warning` goes back to the writer once; `note` is only shown.
5. A pattern that regular expressions cannot express goes in `crates/curricle-text/src/lint.rs` as a new `detection` kind.
6. `cargo test -q -p curricle-text`. The corpus test counts warnings on texts written like people write: if yours adds some, the rule is too wide.
7. `cargo xtask check --changed`.
