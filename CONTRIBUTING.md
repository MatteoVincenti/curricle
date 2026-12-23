# Contributing

Bug reports, writing rules in English and Italian, readers for new formats and corrections of the documents are welcome. For a large change open an issue first: `ROADMAP.md` says what is planned and what is not.

## Never use real people

Fixtures, tests, issues, screenshots and commit messages hold only invented people. Use `example.com`, `example.net` or `example.org` for addresses. `cargo xtask privacy` looks for real contacts, home folders and unknown documents, and CI runs it again.

## Set up

You need the stable Rust toolchain. Nothing else is installed on the system.

```bash
git clone https://github.com/MatteoVincenti/curricle
cd curricle
cargo xtask hooks
cargo xtask check
```

The first build takes several minutes, because Typst has about 300 dependencies. Later ones build only what changed. `cargo xtask hooks` points Git to `.githooks`, which checks privacy and format before each commit.

| Command | Use |
|---|---|
| `cargo xtask check --changed` | while you work |
| `cargo xtask check` | before the pull request |
| `cargo xtask generate` | after a change to tasks, to the skill or to the first sentence of a file |
| `cargo xtask new rule NAME` | start a writing rule |
| `cargo xtask eval` | measure the engine on the fixtures |

## Where things are

`docs/map.md` lists the source files. `ARCHITECTURE.md` explains the parts. `docs/rules/` holds the rules of each area in one page. The checklists in `.claude/skills/` work for people too: `add-lint-rule`, `add-task-type`, `add-template`, `add-ingest-adapter`.

## Add an agent

"Agent" here is a program that the person talks to and that reads the skill.

1. `crates/curricle/src/install.rs`: a value of `Agent`. In `folders`, add the name of its program to the list that detects it. Every agent except Claude Code shares `.agents/skills`.
2. An agent that reads another folder needs more: `folders`, and the check for two copies in `diagnose`. Permission rules (`--allow`) exist for Claude Code only.
3. `crates/curricle/tests/install.rs`: a case for the new value.
4. The table of agents in `README.md`, and `ROADMAP.md`. Say "tested" only after a whole conversation.
5. Check in the documents of the agent where it looks for skills, and add the source to `docs/research/`.

## Working with an AI agent

`AGENTS.md` is written for agents. You are the author of what you send: read it, run it, and describe in the pull request what you checked yourself.

## What a change needs

- A test that fails before the change. A new guarantee needs a test that fails when the guarantee is removed.
- A line under "Unreleased" in `CHANGELOG.md` when a person would notice.
- Documents that still describe what the program does.
- For a change to a template, a look at the pages, not only green tests.
- For a new dependency, the reason, its licence and its maintenance.

## Commits

Each subject follows `type(scope): subject`, up to 90 characters, in the imperative. Types: `build`, `chore`, `ci`, `docs`, `feat`, `fix`, `perf`, `refactor`, `revert`, `test`. Pull requests are merged by rebase, so each commit reaches `main` as you wrote it.

## Licence

Unless you say otherwise, your contribution is under MIT OR Apache-2.0, as the rest of the project, without other terms.
