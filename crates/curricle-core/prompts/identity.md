# Confirm name and contacts

Show the person the text of `SHOW.md` and wait for their reply. The engine keeps the full values; you see only a part of them.

`name` and `location` hold only words that stand in a document or in the reply, without titles of study or certificates. If the person moved, copy their sentence into `reply`.

`use` lists the identifiers of the contacts to print. `add` holds contacts that the person writes to you now. If they prefer that you do not see one, they can run `curricle identity add email` in a terminal.

```json
{"reply":"sì, usa la mail e il telefono, niente linkedin","name":"Giulia Esempio","location":"Torino","use":["c1","c2"],"add":[]}
```
