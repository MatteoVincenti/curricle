# Architecture

Curricle splits the work between two parties that check each other.

- The **engine**, this repository, is deterministic. It stores documents, finds quotes, counts, scores, prints, reads back, and decides what happens next.
- The **agent**, which the person already uses, does what needs language: it extracts, asks, writes and reviews. It is not trusted. Everything it returns is checked against the sources.

The person approves facts, text and files. Nothing else can.

```mermaid
flowchart LR
  P((Person)) <-->|talks| A[AI agent]
  A -->|curricle next| E[Engine]
  E -->|one step, one packet| A
  A -->|answer.json, curricle submit| E
  D[(Documents, pages, posting)] --> C[Reader in a child process] --> E
  E <--> S[(.career/)]
  E --> F[PDF, DOCX] --> R[Two readers] --> E
```

## Crates

| Crate | Holds | Depends on |
|---|---|---|
| `curricle-text` | Unicode, sentences, numbers, words of responsibility, writing rules in English and Italian, measures of style | |
| `curricle-core` | The career, the evidence, matching, scoring, resumes, tasks and their prompts, the flow, checks on files. No I/O | text |
| `curricle-ingest` | Readers for hostile bytes, and the page fetcher | core |
| `curricle-render` | Typst, fonts, templates, DOCX writer | core |
| `curricle` | The program: commands, storage, child process, installer | all |
| `xtask` | Development tasks | |

The borders follow the risks. Only `ingest` parses bytes from outside. Only `render` compiles Typst, which brings about 300 dependencies. `core` has no I/O, so the whole flow runs in a test in milliseconds.

## One round

1. `curricle next` loads `.career/career.json`, checks its hash and every quote, and calls `flow::pending`, a pure function of the state. The result is one step.
2. For a task, `tasks::packet` writes a folder with the instructions, the inputs with contacts masked, and the JSON schema of the answer.
3. The agent writes `answer.json` and runs `curricle submit`.
4. `tasks::submit` checks that the task still belongs to the state, parses the answer without accepting unknown fields, checks every claim, and changes the state only if everything holds.
5. The program stores the state in one atomic write and prints the next step.

A conversation that is lost loses nothing: the next one starts from `curricle next`.

## From a document to a sentence

`Source` (text, hash) → `Evidence` (quote, offsets, sentence around it) → `Fact` or `Entry` (typed, proposed) → `Approval` (hash of the content, words of the person) → `Line` (prose, identifiers of facts) → `PrintDoc` (what is printed) → files → `Report` (what two readers found in them).

Each arrow is checked again when the resume is assembled, and once more by `curricle audit`. `curricle evidence` walks the arrows backwards.

## Storage

`.career/career.json` is the only commit point. Original files and texts are stored under their SHA-256 before the commit that names them. Packets, printed files and `PROFILE.md` can be written again from the state. One command at a time holds a lock.

## Reviews

A draft is read in separate roles before the person sees it. `quick` runs the comparison with the evidence. `standard` adds recruiter, hiring manager and editor. `full` runs the fourteen roles. The skill asks the agent to give each review to a subagent that sees only the packet. The engine records what the agent declares, `subagent` or `same-context`: it cannot verify it.

## Decisions

The reasons are in [docs/adr](docs/adr/README.md). The research behind them, with sources and dates, is in [docs/research](docs/research/README.md).
