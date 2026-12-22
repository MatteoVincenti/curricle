# Evidence

What the engine guarantees, and where. Break one of these on purpose and a test must fail.

- **A quote is found, not believed.** `ledger::locate` finds the agent's quote in the stored text, ignoring white space and typographic variants. The stored quote is the source's own words, with offsets and the hash of the text.
- **The whole sentence counts.** Numbers, dates, names, degrees and tools of a statement must be in the sentences around the quote. Negations, plans and mixed responsibility raise `Attention`.
- **Words of responsibility have a ceiling.** `wording::support` gives the highest level that the source supports. A statement or a line above it is refused.
- **No loans between positions.** A line under a position cites only facts of that position. `resume::check` enforces it.
- **Joining facts creates nothing.** A line that joins facts is marked for its own approval, and its numbers must each come from one of them.
- **The engine prints organisations, titles, dates, contacts, skills and durations.** Prose may contain `{{years:e1}}`, never a computed duration.
- **An approval is tied to a hash** of what the person saw. Change the content and the approval is void. Never copy an approval to new content.
- **Refused, denied and replaced facts stay in the ledger**, so that they do not return.
- **A posting proves nothing.** It is stored apart from the sources, and no fact can cite it.
- **Unknown is not a gap.** Only a negated fact or an answer makes a gap. Scores are ranges: open points count 0 and 1.

What the engine cannot check: whether the quote means what the statement says, who did the work, causes, faithful translation, whether the agent reported the person's words honestly. The documents must say so, and `report::audit` repeats it.

Tests: `ledger.rs`, `resume.rs`, `job.rs`, `score.rs`, `crates/curricle-core/tests/`.
