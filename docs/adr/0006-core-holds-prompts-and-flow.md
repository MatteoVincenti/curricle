# 6. Prompts and flow live in the core

Status: accepted, 2026-12-22

## Context

The first plan kept the domain in the core and the tasks in the program. Then the most important behaviour, which step comes next and which answer is accepted, could be tested only by starting the program in a temporary folder.

## Decision

`curricle-core` holds the tasks, their prompts and the flow as pure functions of the state. The program adds storage, the child process, commands and output.

## Consequences

- A whole conversation, from the first document to the package, runs in a test in milliseconds.
- Prompts and the rules that check their answers change in the same crate.
- The core is larger. Its modules are separate, and `docs/map.md` lists them.
