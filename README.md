# Curricle

A resume whose every sentence has a source. Your AI agent asks and writes; a local program checks.

> **Status:** in development, no release yet. The engine works from the first document to the PDF; whole conversations with Claude Code and Codex end with a checked file.

> **What your agent reads goes to its provider**, under your own plan. Curricle itself has no server, no account and no telemetry, and never calls a model. [Privacy](PRIVACY.md)

## What it does

You give old resumes, exports and pages to the AI agent that you already use. Curricle tells the agent what to do next, one step at a time, and refuses its answer when the sources do not support it:

```text
$ curricle submit t24
error answer_refused: nothing was stored. Correct the answer file and submit it again (2 attempts left)
- level_above_facts positions[0].lines[0]: the sentence claims led and the cited facts reach contributed: use a plainer verb
- number_not_in_facts positions[0].lines[1]: "25" is not in the cited facts with the same unit
```

At the end you have a PDF and a DOCX, and for each line the words of the document that support it.

```mermaid
flowchart LR
  A[Documents, pages] --> B[Facts, each with its quote]
  B -->|you confirm| C[Voice, posting, interview]
  C --> D[Draft from approved facts]
  D -->|separate reviews, you approve| E[PDF and DOCX, read back]
```

The name is a light carriage drawn by two horses side by side, from the Latin *curriculum*. The horses are the engine and the agent. You hold the reins.

## Start

You need [Rust](https://rustup.rs) 1.92 or later, and Claude Code or Codex.

```bash
cargo install --git https://github.com/MatteoVincenti/curricle curricle
```

The first build takes several minutes. In the folder where you want to keep your career:

```bash
curricle install
```

Then open your agent there and say: *help me with my resume*. [User guide](docs/user-guide.md)

## What is guaranteed, and what is not

| Checked by the program | Left to a reviewer and to you |
|---|---|
| Each fact quotes a source, and the quote exists | Whether the quote means what the fact says |
| Numbers, dates, names and tools are near the quote | Who did the work, and what caused the result |
| "Helped" does not become "led" | Whether a translation is faithful |
| A result of one job does not move to another | Whether something important is missing |
| Employers, titles, dates and contacts are printed from approved data | Whether the agent reported your words honestly |
| The PDF and the DOCX contain the approved text, in order, and nothing else | How a specific recruiting product reads them |

Curricle does not promise interviews or a passing "ATS score": [how the numbers are made](docs/scoring.md). It does not promise that a text looks human to a detector: [what the research says](docs/research/ai-writing.md).

## What it includes

- Readers for PDF, DOCX, Markdown, text, HTML, JSON, YAML, TOML, CSV and web pages, in a separate process with limits.
- An interview that asks only what is missing for the posting, and remembers a "no".
- Your voice, from a few questions or from texts that you wrote.
- Writing rules for English and Italian, each with its reason and its counterexamples.
- Fourteen reviewer roles, given to subagents that see only the evidence.
- Three templates, as tagged PDF/A and DOCX, in A4 and Letter. [Examples](docs/examples/README.md)
- Versions of the same resume, compared requirement by requirement.
- An evidence report that goes from a printed line back to the original words.

## Agents

| Agent | State |
|---|---|
| Claude Code, Codex | whole conversations tested with an invented candidate, in Italian: [results](docs/evaluation.md#conversations-with-real-agents) |
| GitHub Copilot, Antigravity, Grok Build, OpenCode | the skill is installed where their documents say; not tested |

## Documents

[User guide](docs/user-guide.md) · [Commands](docs/cli-contract.md) · [Architecture](ARCHITECTURE.md) · [Task protocol](docs/task-protocol.md) · [Scores](docs/scoring.md) · [Threat model](docs/threat-model.md) · [Research](docs/research/README.md) · [Decisions](docs/adr/README.md) · [Roadmap](ROADMAP.md)

Contributions are welcome: [how](CONTRIBUTING.md). Report vulnerabilities [in private](SECURITY.md).

## Licence

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), as you prefer. Fonts and libraries keep their own: [THIRD-PARTY.md](THIRD-PARTY.md).
