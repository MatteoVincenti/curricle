# Evidence

What the engine guarantees. Break one and a test must fail.

- **A quote is found, not believed.** `ledger::locate` finds the agent's quote in the stored text, ignoring white space and typographic variants.
- **The whole sentence counts.** Numbers, dates, names, degrees and tools of a statement must be in the sentences around the quote. Negations, plans and mixed responsibility raise `Attention`.
- **Words of responsibility have a ceiling.** `guard::support` gives the highest level of the source; more is refused.
- **No loans between positions.** A line under a position cites only facts of that position. `resume::check` enforces it.
- **Joining facts creates nothing.** A line that joins facts has its own approval, and each number comes from one of them.
- **The engine prints organisations, titles, dates, contacts and durations.** Prose may contain `{{years:e1}}`, never a computed duration.
- **An approval is tied to a hash** of what the person saw. Never copy an approval. That of a resume covers the whole page (`resume::seen_hash`).
- **Nothing is printed unseen.** Name and place stand in a document or in the reply. A last line that the person did not write has its own question.
- **Refused, denied and replaced facts stay in the ledger.** A line or a skill that says one again is refused, unless a cited fact says it; a line close to one is asked. Each new figure or denial reopens the old fact.
- **A denial or a wish proves nothing.** `denial::lent` drops them before a line looks for its names and figures. A passage marked `Unusual` lends nothing: only the statement counts.
- **What is not said plainly goes to the person** (ADR 11). `curricle_text::plain` knows the plain forms; any other is marked for its own question. Narrow rules refuse an exam not passed (`guard::obtained`). Add to `plain.toml` only words that always tell of work done.
- **An unusual heading over skills has its own question.** Names, figures and degrees in it are refused.
- **Two sources with two figures** mark both facts for the person.
- **A posting proves nothing.** No fact can cite it.
- **Unknown is not a gap.** Only a negated fact or an answer makes a gap. Scores are ranges: open points count 0 and 1.
- **Credentials, stronger figures and personal details are not written in.** A certification or a degree must be in the source, "40" does not become "over 40", and a line holds no private detail, contact, note of the work or look-alike letter.
- **A denied tool asks again** wherever it comes back from.

What the engine cannot check: whether the quote means what the statement says, who did the work, causes, faithful translation, whether the agent reported the person's words honestly. The documents must say so, and `report::audit` repeats it.

Attacks that pass, known and left to the person who reads each line:

- A negation or a condition in another sentence or in a heading: "Things I never did:" followed by a list.
- Words at the end that undo a line: "Valutato QGIS per i vigneti, mai adottato".
- An invented tool in lower case, unknown to the dictionary: marked in a line, not in a fact.
- A cause suggested inside one fact ("sales grew after we hired"), or between lines that stand one after the other.
- A refused claim in quite different words.
- A "no" to a question recorded as evidence of something else: the engine reads that an answer exists, not what it says.

Tests: `ledger.rs`, `resume.rs`, `job.rs`, `score.rs`, `crates/curricle-core/tests/`.
