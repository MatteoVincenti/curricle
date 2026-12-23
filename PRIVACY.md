# Privacy

**What your agent reads goes to its provider.** When you use Curricle with Claude Code, Codex or another agent, the text of your documents, your answers and the drafts are sent to that provider under your own plan and settings. Curricle cannot prevent this: it is how an agent works. Before you import a document, ask yourself whether you may share it, in particular when it belongs to an employer or names other people.

## What Curricle does

- It runs on your computer. It has no server, account, telemetry, advertising or update check.
- It uses the network only to open the address that you give it. That site sees your address, as when you open it in a browser.
- It stores everything in `.career/` in your folder and keeps that folder out of Git. On macOS and Linux only your user can read it; on Windows it has the permissions of the folder around it. The files are not encrypted: use the disk encryption of your system.
- It replaces emails, phone numbers, links, Italian tax codes and IBANs with labels in what it gives to the agent. In the pages that you must approve, an email and a phone number are shortened, and a link is whole, because you have to read it to choose it. It does not recognise every format, and it does not hide names, addresses or employers.
- `curricle identity add` stores a contact that is never given to the agent.
- It has no field for age, health, religion, origin, family, photograph or other characteristics that an employer may not use. If your documents contain them, their text is stored with the rest. `curricle forget` removes a document and everything taken from it.

## Deleting

`curricle forget SOURCE` deletes one document and what rests on it. `curricle delete` deletes the workspace. Both list first what they will delete. They cannot reach packages that you exported, backups, copies made by your system, or what your provider keeps: ask the provider.

## Other people

References, colleagues and clients appear in career documents. Import only what you need. The package for the employer contains only text that you approved.
