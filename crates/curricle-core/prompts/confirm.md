# Ask the person to confirm

1. Show the person the text of `SHOW.md`, complete and unchanged. Do not summarise it, do not recommend an answer.
2. End your turn and wait for their reply.
3. Write their decisions. `reply` is what they wrote, word for word.

- `approve_rest: true` only if they accepted everything that they did not mention.
- An item marked with ⚠ needs its own decision, and `note` holds the words of the person about it.
- `reject` means that it is wrong or that they do not want it. `edit` means that they corrected it: `note` holds the correction in their own words.
- A change to the page as a whole is an `edit` with the id at its end, such as `resume`.
- If the reply is unclear, ask again instead of guessing.

```json
{"reply":"ok tutto tranne la 3, erano 4 persone. la 5 confermo","approve_rest":true,"decisions":[{"id":"f3","verdict":"edit","note":"erano 4 persone"},{"id":"f5","verdict":"approve","note":"la 5 confermo"}]}
```
