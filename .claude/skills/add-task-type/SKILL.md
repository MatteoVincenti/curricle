---
name: add-task-type
description: Add a kind of semantic task, a question or an approval to the protocol between the engine and the agent.
metadata:
  internal: true
---

First ask whether an existing kind can carry it. Every kind costs tokens and a place to go wrong.

1. Read `docs/rules/protocol.md` and `docs/task-protocol.md`.
2. In `crates/curricle-core/src/tasks.rs`: variant of `TaskKind`, `mode`, `name`, `samples`, `schema`, `prompt`, `input_hash`, `packet`, `apply` with its function. The compiler lists the places that you miss.
3. Prompt in `crates/curricle-core/prompts/NAME.md`: what to do, limits that the engine cannot check, one example of the answer. Under 3,500 bytes.
4. Step in `crates/curricle-core/src/flow.rs`: when it is due, and what makes it due again.
5. If the person can ask for it out of turn: `Wish` in `crates/curricle/src/steps.rs`, a command in `cli.rs`, a row in the skill and in `docs/cli-contract.md`.
6. A recorded answer in `fixtures/scenarios/`, plus one test for each way to refuse it in `crates/curricle-core/tests/`.
7. `cargo xtask generate`, then `cargo xtask check --changed`.
