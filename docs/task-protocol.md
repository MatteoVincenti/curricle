# Protocol between engine and agent

Version 1. Any program that can run commands and write a file can be the agent.

## The loop

```text
curricle next --protocol 1  →  one step
   think | ask | approve    →  write answer.json, curricle submit ID  →  the next step
   run                      →  run the command, curricle next
   wait | blocked | done    →  stop, talk to the person
```

`next` changes nothing when it is called twice. `submit` prints the next step after it accepts an answer. The plain output is made for a language model; `--json` has the same content with stable fields (`curricle schema step`).

| Step | Who works | Tasks |
|---|---|---|
| `think` | the agent | extract, voice-guide, analyze-job, match, plan-interview, discover, compose, revise, review |
| `ask` | the person answers | ask, choose-layout |
| `approve` | the person decides | confirm-facts, confirm-identity, confirm-voice, confirm-job, confirm-draft, confirm-final |
| `run` | the engine | render, export |
| `wait` | the person | `need_documents`, `need_samples`, `need_job`, `approve_in_terminal`, `file_check_failed` |
| `blocked` | the person | `attempts_exhausted` |

## A task

A task is a folder, `.career/state/tasks/ID/`. It lives until its answer is accepted.

| File | Content |
|---|---|
| `TASK.md` | What to do, the limits, an example of the answer, the list of inputs |
| other `.md` | Inputs. Long ones are split under 18 kB, because agents cut long outputs |
| `SHOW.md` | For `ask` and `approve`: the text for the person, complete, in their language |
| `schema.json` | JSON schema of the answer, also from `curricle schema NAME` |
| `answer.json` | Written by the agent |

Each task carries a hash of what it was made from. If the state changes, the answer is refused with `stale_task`.

What a task declares, and where:

| Element | Where |
|---|---|
| Identifier, type, attempt | the step |
| Version of protocol and data | the step, `curricle capabilities` |
| Input and sources | the list in `TASK.md`; each source with its identifier |
| Allowed operations, limits, evidence needed | `TASK.md` |
| Output and validation | `schema.json`; the refusal lists each broken rule |
| Privacy | contacts and identifiers are already masked in the inputs |
| Completion | exit code 0 from `submit` |

## Answers

An answer is a UTF-8 JSON file under 1 MB. A byte order mark is accepted; UTF-16 and lost characters (U+FFFD) are refused with an explanation, because some shells produce them.

It is accepted whole or not at all. Unknown fields are refused. A refusal lists up to 20 problems and says how many more there are. After three refusals the step is `blocked`: the person decides whether to try again. The first six answers that do not have the shape of the schema cost no attempt, because each refusal names one mistake of shape only.

Wherever the person answers, `decisions` may also name something that the page does not show: a fact or a job of before, with `reject`, `edit` or, for one that was refused, `approve`, which asks it again; and `new`, whose `note` is read like a document. A job goes and comes back with its facts, and what the person had refused by itself stays refused. A page that got no answer of its own, only `reply` and at least one of these `decisions`, is asked again. If a text was open and this changes what it may say, it is written again, and its writer receives the text before and the requests. A request that reaches the writer as a change of the text, but says how things were, goes back the same way: `decisions` in the answer to `revise`, with the words of the person.

`reply` and `note` hold the words of the person. The engine stores them and cannot verify who wrote them. In strict mode (`curricle config --strict true`) approvals are accepted only from `curricle approve` in a terminal. That raises the cost of a false approval; it does not exclude it, because an agent with a shell can control a terminal and can edit files.

## Testing without a model

`fixtures/scenarios/*/steps.json` hold recorded answers. The tests replay them against the engine and against the real program. Any answer to any task can be written by hand.
