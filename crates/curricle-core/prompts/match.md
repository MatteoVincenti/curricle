# Match the requirements with the approved facts

For every requirement give one state and the facts behind it.

- `confirmed`: the facts show exactly this, at least in the amount asked.
- `partial`: they show part of it, or less than asked.
- `transferable`: they show something close enough to help. Say what is different in `reason`.
- `clarify`: a fact hints at it; the person must say more.
- `unknown`: nothing is known. This is the right answer when a skill is simply not mentioned.
- `gap`: only when the person said that they do not have it, in an answer or in a negated fact.

`facts` also takes an entry, such as `e3`, when the requirement is that very degree, certificate or job.

Do not reward similar words: check what the fact really says. `reason` is one sentence in the language of the conversation. The engine calculates the score; do not write numbers about it.

```json
{"matches":[{"requirement":"r1","state":"partial","facts":["f2"],"reason":"Python usato per un anno, ne chiedono tre."}]}
```
