# Security

The threat model is [docs/threat-model.md](../threat-model.md). In short: documents, pages, postings and answers of the agent are hostile.

- Bytes from outside are parsed only through `child::read` and `child::second`. The child has a memory budget and a deadline. Never call `curricle_ingest::read` from the parent.
- Every reader takes `Limits`. A loop over input has a bound, and an allocation sized by the input is checked first.
- Only regular files are read as documents: a pipe or a device may never end. A file name is one line.
- Text that a person would not see goes in a note, not in the text.
- `web::fetch` resolves a host once, refuses private and special addresses, connects only to what it checked, and repeats this at each redirect. No proxy, no cookies, ports 80 and 443.
- Text printed on a terminal passes through `out::clean`.
- Contacts and identifiers reach the agent only as hints: `contacts::mask` for every text in a packet, the words of the person included (`view::said`), and for every note about a document.
- Files are written through `workspace::write`: whole or not at all, readable by the owner only on macOS and Linux.
- The installer writes only its own files, records their hashes, and removes only what still matches. It follows no symbolic link, and reads the settings before the first write, so that it either does everything or nothing. It never edits instructions of other tools, and asks nothing on behalf of the person.
- Nothing is executed from the workspace, from a document or from an answer.

A parser bug found by a fixture gets the smallest hostile input as a test. Do not commit real malware or real documents.
