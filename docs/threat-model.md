# Threat model

## What is worth protecting

1. The truth of the resume. A sentence that the person cannot defend in an interview harms them.
2. Career documents, contacts and identifiers.
3. The computer: files, credentials, other tools and their instructions.

## Who can attack

| Actor | What they control |
|---|---|
| Author of a document, page or posting | Every byte of it, including text that people do not see |
| The agent, by mistake or misled by a document | Every answer, every command that its harness lets it run |
| Author of a dependency or of an action | Code that we build |
| Another program of the same user | Everything. **Out of scope**: it can already read and change the files |

## Threats and controls

| Threat | Control | What remains |
|---|---|---|
| A document tells the agent what to do | Every packet that carries a source, a posting or a writing sample says that it is data and indents each of its lines, so that no line can pass for one of the engine; hidden text is taken out of the text and quoted in a note; answers have a fixed schema, and the engine runs nothing that a document says | The agent reads the notes too, and may still be persuaded to do something outside Curricle: its own permissions are the barrier. |
| A document hides text | Left out of the text and reported: invisible, tiny, off-page, transparent or white-on-light text in a PDF; hidden, tiny, white and deleted text and comments in a DOCX; elements of a page with `hidden`, `aria-hidden`, or an inline style that removes them; comments in Markdown; invisible characters | Not detected: text covered or clipped in a PDF; text hidden by a style sheet, a colour or a position in HTML. The job data that a page declares for search engines is read although a browser does not show it |
| The agent invents or inflates a claim | A quote must exist; numbers, dates, names and tools must be near it; words of responsibility have a ceiling; what a sentence denies proves nothing; the person sees each fact next to its quote, and approves the whole page, from the name to the last line | Meaning, causes, authorship and translation are judged by a reviewer and by the person |
| The agent writes its own source and imports it | `--pasted` marks the source as reported by the agent; the kind of each source is shown with each fact | A file saved by the agent and imported without the option looks like a document of the person. The approval of facts is the barrier |
| The agent approves on behalf of the person | Decisions are refused without the words of the person; marked items cannot be approved in bulk; strict mode accepts approvals from a terminal only | The engine cannot prove who typed. With `install --allow` the agent submits answers, decisions included, without a question from its harness: strict mode is the barrier. See [task protocol](task-protocol.md) |
| A posting becomes evidence | Postings are stored apart and cannot be cited | |
| A file that exhausts memory, stack or time | Parsing in a child process: 768 MiB, 45 seconds, limits on size, pages, entries, compression ratio and text | The step fails, the workspace is untouched |
| A pipe or a device in place of a document | Only regular files are read; a symbolic link to a file is followed and reported | A link that the person did not look at can name any file of theirs |
| An archive that writes outside its folder | Archives are read in memory, never extracted | |
| An address that reaches the local network | Only http and https on ports 80 and 443; private, loopback, link-local and special ranges refused; the address is resolved once and pinned; every redirect is checked again; no proxy | A public server sees the address of the person and the page that they asked for |
| Terminal sequences in a document or in a file name | Control and text-direction characters are removed before printing, also from JSON; line breaks are removed from file names | The text of a document keeps its own line breaks |
| Internal notes in the file for the employer | The PDF and the DOCX are read back: any text, link or metadata that was not approved fails the check | |
| Edits to the workspace by hand or by the agent | The state has a checksum and each quote is checked again at each load | A checksum is not a signature: a program that writes a valid one is not detected |
| Contacts in the prompts | In documents, postings, the notes about them and the answers of the person, email, phone, links, Italian tax code and IBAN are replaced by labels; `identity add` stores a contact that the agent is shown only as a hint | A link is shown whole where contacts are listed and in the preview of the resume. Names, places and unusual formats are not masked, and the agent reads what the person writes in the chat. `normalize` and `ats` print a file as it is. The agent can open the original files if its harness lets it |
| A dependency or an action is compromised | Lock file, `cargo deny`, actions of GitHub only and pinned to a commit, no install scripts in packages, checksums and attestations on releases | |
| The installer damages the setup of other tools | It writes only its own files and, with `--allow`, its own permission rules; it follows no symbolic link; it removes only files that still match what it wrote, its own rules and the empty folders that it made | Adding rules rewrites `settings.local.json` with two-space indentation |

## Privacy

Curricle has no server, no account, no telemetry and no update check. The agent does have a server: what it reads goes to its provider, under the plan and the settings of the person. This is the largest disclosure, and the engine can only reduce it. [PRIVACY.md](../PRIVACY.md) says it first.

## Reporting

See [SECURITY.md](../SECURITY.md).
