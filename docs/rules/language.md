# Language

- Messages to the person are in English and Italian, in `say.rs` and `view.rs`. Both change together.
- Writing rules are data: `crates/curricle-text/rules/*.toml`. Each has a reason, a hint, examples that must match and counterexamples that must not, and a source. Without a source it is a convention of this project and says `editorial`.
- A rule reports a pattern, not a guess about who wrote the text. Curricle does not detect AI and does not promise to escape detectors or watermarks.
- An error stops the text. Use it for what the person forbade and for characters that damage a file. Everything else is a warning or a note.
- A rule in one language is not a translation of the other. Write it from texts in that language.
- Documentation is plain: result first, no praise of ourselves, limits next to the claim that they limit.
