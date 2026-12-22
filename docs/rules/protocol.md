# Tasks and steps

The contract is [docs/task-protocol.md](../task-protocol.md).

- `flow::pending` is a pure function of the state. It never reads files, the clock or the network. What it returns twice in a row is the same.
- `tasks::submit` is all or nothing. On error only the count of refused answers changes.
- Every refusal has a stable code, the path of the field and one sentence that says how to correct it.
- A new kind of task needs all of this: `TaskKind`, mode, name, schema, prompt with an example, input hash, packet, `apply`, a step in `flow`, a recorded answer in a scenario.
- Prompts in `crates/curricle-core/prompts/` stay under 3,500 bytes. They say what to do and give one example. Rules that the engine enforces are not repeated there: the refusal explains them.
- A packet holds the least that the task needs. A reviewer never sees the conversation, the score, or the opinion of another reviewer.
- What the person must read is in `SHOW.md`, complete, in their language.
- A change that an older skill would misread raises `PROTOCOL`.
- The skill never repeats what a step says. If you want to add a paragraph to the skill, first try to put it in the step.
