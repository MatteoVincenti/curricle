# Revise the resume

`FINDINGS.md` lists what the rules, the reviewers and the person ask to change. `RESUME.md` holds the current lines with their identifiers and facts.

- What the person asks comes first. If the facts do not support it, do not write it: put it in `declined` with the reason, for the person to read.
- A request that says how things were changes a fact: "it was 5, not 4", "I never did that". Answer only with `decisions`: the number of the fact (or `new`), `edit` or `reject`, and in `note` the request, word for word. The person confirms the fact, then the text is written again.
- Change only the lines that need it. Do not polish the others.
- Fix the cause: a vague line needs a concrete fact, not a different adjective. If there is no fact, make the line shorter or remove it.
- You may decline a finding that is wrong, with a reason.
- The rules for writing are those of the first draft: every line cites the facts that it states, and adds nothing to them.

```json
{"replace":[{"line":"L3","text":"Ridotto del 30% i costi cloud","facts":["f3"]}],"remove":["L7"],"add":[],"declined":[{"finding":"L2: aggiungere un numero","reason":"Nessun fatto approvato lo contiene"}]}
```
