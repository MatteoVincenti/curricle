# 11. What is not said plainly goes to the person

Status: accepted, 2026-12-22

## Context

The engine reads with fixed rules whether a sentence says that the person did something. Four rounds of review found false ones that slipped through, such as "finalist, chosen among ten" for an award or "Kubernetes is Greek to me" for a tool. Each correction added words of doubt, and each also made the rules refuse honest sentences, such as "failed in 2019, passed in 2020".

Then two readers wrote 247 false sentences without looking at the rules. 169 of them were accepted with no question. People have endless ways to say that something did not happen, so a list of those ways never ends.

## Decision

The ways in which a resume says plainly that something did happen are few. So the engine recognises those, and asks about all the rest.

- **Accepted** with the others: a sentence in a plain form, "Built the site in Django", "Gestione degli ordini con Excel", "Cook, Demo Bistro, 2019 – 2021". The module `plain` knows the forms, and `data/plain.toml` holds the words.
- **Asked** alone, with its quote and the reason: every other sentence. A plain one is asked too when somebody else opens it ("The head chef, Maria Lopez, created the menu"), when the statement leaves out a denial, or when a headline stands above the titles of the positions.
- **Refused** only where narrow rules are sure: "exam not passed", "nominated" with no word of winning, a level or a figure above the source.

A word that is missing from the vocabulary costs one question. A word that does not belong there can cost a false line. So verbs that also tell of not doing, such as "left" or "attended", stay out.

## Consequences

- On 320 false sentences that nobody opened until the rules were closed, 3 were accepted with no question. [evaluation-results.md](../evaluation-results.md) lists them. Earlier rounds had up to 15, so the vocabulary is not a proof: the person still reads every fact beside its quote.
- People answer more questions: about one honest sentence in five or six has its own, more often in unusual lines about studies and certificates.
- The vocabulary is English and Italian. A document mostly in another language is asked about line by line. A line in another language inside an English or Italian document may look like a list of names and pass: only the commonest denials of five languages are known.
- Somebody named inside a plain sentence is not always noticed: "Built the dashboard with Marco Rossi" is accepted as work of the person.
- An agent that approves in the name of the person defeats this, as it defeats every approval. Strict mode keeps approvals in the terminal.
