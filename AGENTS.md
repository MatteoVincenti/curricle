# Working on Curricle

Curricle is a local engine (Rust) that guides the AI agent of a person from scattered career documents to a resume whose every sentence has a source. The engine decides the next step, checks every answer and makes the files. The agent reads, asks and writes. The engine never calls a model.

This file is for agents that change the code. The skill that ships to users is `crates/curricle/assets/skill/SKILL.md`.

## Before you open files

- `docs/map.md` lists every source file with its purpose in one line. Read it first.
- `ARCHITECTURE.md` explains the crates and the flow of data. `docs/adr/` explains why.
- Read the rules of the area that you touch, and only those:

| You touch | Read |
|---|---|
| facts, quotes, approvals, resume lines, scores | [docs/rules/evidence.md](docs/rules/evidence.md) |
| readers, web, child process, installer, anything hostile | [docs/rules/security.md](docs/rules/security.md) |
| prompts, tasks, steps, the skill | [docs/rules/protocol.md](docs/rules/protocol.md) |
| templates, PDF, DOCX, checks on files | [docs/rules/rendering.md](docs/rules/rendering.md) |
| words that a person or a recruiter reads | [docs/rules/language.md](docs/rules/language.md) |

## Commands

```bash
cargo xtask check --changed   # after every change: fmt, lints, tests of what changed and what depends on it
cargo xtask check             # before a pull request
cargo xtask generate          # after a change to tasks, skill, or first sentences of files
cargo xtask new rule NAME     # also: new adr NAME
```

`xtask` prints one line when all is well and only the failures when it is not. Whole logs are in `target/xtask/`: search them, do not print them. For one test: `cargo test -q -p curricle-core NAME`.

## Rules for every change

1. The engine calls no model, needs no key, and sends nothing. The only network access is the page that the person named.
2. No sentence reaches a resume without an approved fact. A reviewer may reject a line, never clear an error of the engine.
3. A check that cannot run says `skipped` with the reason. It never says `pass`.
4. Core and text do no I/O. Only `ingest` touches hostile bytes, and only in the child process. Only `render` compiles Typst.
5. `unsafe` stays in `crates/curricle/src/child.rs`.
6. Every test uses invented people. No real resume, address, path or name enters the repository, not even in a commit message.
7. A new guarantee comes with a test that fails when the guarantee is removed. Try it: break the code, see the test fail, restore it.
8. A claim in the documents about behaviour is checked by a test or by running it. Numbers come from `cargo xtask eval`.
9. A new dependency needs a reason in the pull request and must pass `cargo deny check`.

## Style

Small functions, plain names, comments that say why. The first sentence of each file says what it is for, because the map is made from it. Lines up to 110 columns, `cargo fmt` decides the rest. No abbreviations in messages to people.

Commits: `type(scope): what changes`, in the imperative, with the types of `CONTRIBUTING.md`. Record a decision that is hard to reverse as an ADR.

## Tools in this repository

- Skills in `.claude/skills/`: `add-lint-rule`, `add-task-type`, `add-template`, `add-ingest-adapter`, `release`. Each is a checklist with the exact files.
- Agents in `.claude/agents/`: `rust-implementer`, `security-reviewer`, `evidence-adversary`, `docs-verifier`.
- Workflows in `.claude/workflows/`: `feature`, `review`, `research-refresh`.

Codex has no such folders for agents and workflows: open the file and follow it as a prompt.
