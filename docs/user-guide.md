# User guide

You talk with your AI agent. Curricle runs on your computer, tells the agent what to do, and refuses what your documents do not support.

## Install

You need Rust 1.92 or later and one agent: Claude Code or Codex.

```bash
cargo install --git https://github.com/MatteoVincenti/curricle curricle
```

Then, in the folder where you want to keep your career:

```bash
curricle install
```

This writes one skill for each agent that it finds. `curricle install --dry-run` shows the files first, `--agent claude` or `--agent codex` chooses one, `--global` installs for every folder. With `--allow`, Claude Code can run the Curricle commands without asking each time; it cannot approve or delete for you.

Open your agent there and say: *help me with my resume*. If it does not start by itself, type `/curricle-resume` in Claude Code or `$curricle-resume` in Codex.

## What happens

1. **Documents.** Give the agent old resumes, a LinkedIn export, certificates, a personal page. PDF, DOCX, Markdown, text, HTML, JSON, YAML, TOML and CSV are read. A scan without text is refused: OCR is not included.
2. **Facts.** The agent extracts them. Each one shows the words of the document that support it. You confirm, correct or reject. Facts with a warning are decided one at a time.
3. **Voice.** Choose tone and person, or give two or three texts that you wrote. You approve the resulting guide.
4. **Posting.** Paste it or give its address. You see what it asks and how you compare, with open questions as a range.
5. **Interview.** Short questions about what is missing. "I don't know" and "no" are good answers: a "no" is stored so that nobody asks again.
6. **Text.** A draft from approved facts, read by separate reviewers, then shown to you. Ask for changes in your own words.
7. **Files.** You choose among three templates. The engine prints PDF and DOCX, reads them back, and shows the result.
8. **Package.** `applications/NAME/` holds your PDF and DOCX. `private/` holds the report, the evidence and the list of versions. Do not send `private/`.

You can stop at any time. Tomorrow, ask the agent to go on.

Curricle never sends an application.

## Useful commands

```bash
curricle status
curricle evidence f3
curricle gaps
curricle compare
curricle render --preview
curricle approve
```

`curricle approve` lets you answer or decide in the terminal, without the agent. To accept decisions only from there, run `curricle config --strict true`. The whole list is in the [command contract](cli-contract.md).

## Versions of one resume

`curricle compose --variant technical` writes another version from the same facts: `balanced`, `technical`, `leadership`, `impact`, `concise`, `complete`, `transition`. `curricle compare` shows what changed and which requirements each one covers.

## A contact that the agent must not see

```bash
curricle identity add phone
```

It asks for the value in the terminal. The agent sees only that a phone number exists.

## Templates

| Template | For | Look |
|---|---|---|
| Classic ATS | most applications | sans serif, plain headings, one page for most careers |
| Technical Specialist | technical work | skills first, title and employer on one line, compact |
| Executive | management, consulting | serif, centred name, wide margins |

A4 and Letter, English and Italian. All are PDF/A-2a and PDF/UA-1. Examples made from invented people are in [examples](examples/README.md).

## Where things are

`.career/` holds everything, with permissions for you only and a rule that keeps it out of Git. `PROFILE.md` inside is a readable summary.

```bash
curricle backup ~/career-backup
curricle restore ~/career-backup
curricle forget s2 --dry-run
curricle delete
```

`forget` removes a document, the facts that rest on it and the texts that use them, and lists the copies that it cannot reach, such as exported packages and backups. Backups are not encrypted.

## Writing rules

`curricle lint` lists the findings with the reason. Turn a rule off with `curricle config --disable RULE`, ban a word with `curricle config --forbid "synergy"`. The rules report habits that readers find empty or heavy. They do not detect AI, and Curricle does not promise that a text passes a detector. Texts written with some models can carry a statistical watermark that no cleaning of characters removes: see [the research](research/unicode-provenance.md).

## When something is wrong

```bash
curricle doctor
```

| Message | Meaning |
|---|---|
| `network_blocked` | The sandbox of the agent has no network. Paste the text, or run the command yourself |
| `read_only_fs` | The agent cannot write in this folder. Change its sandbox or permission mode |
| `scanned_document` | The PDF has images and no text |
| `workspace_busy` | Another command is running. If it is not, remove `.career/lock` |
| `state_modified_externally` | Somebody edited `career.json`. Restore a backup, or undo the edit |
| `attempts_exhausted` | The agent failed three times. `curricle task retry` gives it three more |

## Update and remove

```bash
cargo install --git https://github.com/MatteoVincenti/curricle curricle --force
curricle update
curricle uninstall
cargo uninstall curricle
```

`uninstall` removes only the files that it installed and that nobody changed. Your `.career/` stays until you run `curricle delete`.
