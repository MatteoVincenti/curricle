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

This writes one skill for each agent that it finds. `curricle install --dry-run` shows the files first, `--agent claude` or `--agent codex` chooses one, `--global` installs for every folder. With `--allow`, Claude Code can run `next`, `submit`, `status`, `render` and `export` without asking, and can write under `.career/state/tasks/`. Approvals go through `submit`, so only strict mode (`curricle config --strict true`) keeps the agent from approving in your name.

Open your agent there and say: *help me with my resume*. If it does not start by itself, type `/curricle-resume` in Claude Code or `$curricle-resume` in Codex.

## Install as a Claude Code plugin

Claude Code can take the skill from the plugin instead. In Claude Code:

```text
/plugin marketplace add MatteoVincenti/curricle
/plugin install curricle@curricle
```

The plugin holds only the skill: install the program with `cargo install` as above. Do not also run `curricle install` for Claude Code, or it has the skill twice; `curricle doctor` reports that.

## What happens

1. **Documents.** Give the agent old resumes, a LinkedIn export, certificates, a personal page. PDF, DOCX, Markdown, text, HTML, JSON, YAML, TOML and CSV are read. `curricle ingest FOLDER` takes the documents of a folder; `--recursive` includes its subfolders and `--exclude NAME` leaves out a file or a folder; a name that matches nothing stops the import. A scan without text is refused: OCR is not included.
2. **Facts.** The agent extracts them. Each one shows the words of the document that support it. You confirm, correct or reject. Items marked ⚠ are decided one at a time, most often because their sentence does not say plainly that you did it: a degree that may not be finished, work that a colleague may have led, or only an unusual way of telling. Two documents that disagree and words written by somebody else are marked too. Expect about one item in five or six. The mark is a question and not an accusation: when the item is true, say so. You can go back at any moment, whatever page is open: say that an approved fact is wrong, how things really were, that a "no" of yours was a mistake, or something that no document says. A job goes and comes back with its facts. New words are read like a document and shown to you before they are used, and a text that was open is written again. The same holds when the files are already exported: tell the agent what has to change. A corrected figure or a "no" brings back the old fact that it contradicts, and a line that comes close to something you refused is shown to you with it.
3. **Voice.** Choose tone and person, or give two or three texts that you wrote. You approve the resulting guide.
4. **Posting.** Paste it or give its address. You see what it asks and how you compare, with open questions as a range.
5. **Interview.** Short questions about what is missing. "I don't know" and "no" are good answers: a "no" is stored so that nobody asks again.
6. **Text.** A draft from approved facts, read by separate reviewers, then shown to you. Ask for changes in your own words. What your facts do not support is not written, and the next page says why.
7. **Files.** You choose among three templates. The engine prints PDF and DOCX, reads them back, and shows the result.
8. **Package.** `applications/NAME/` holds your PDF and DOCX. `private/` holds the report, the evidence and the list of versions. Do not send `private/`. `curricle export` never overwrites a file that Curricle did not write, unless you add `--replace`. It does replace what Curricle wrote there. When you have sent a version, tell the agent: it keeps that one apart with `curricle export --to applications/sent-NAME-DATE`, and later exports leave it alone. A folder chosen in this way holds one version: another one is refused there, unless you add `--replace`.

If you edit the DOCX by hand, nothing checks your change against your facts: `curricle ats FILE` only shows what a parser reads. To keep the guarantee, tell the agent what to change instead.

When they call you for an interview, open the version that you sent and ask the agent to prepare you with it. `curricle evidence` shows your own words behind each line, `curricle gaps` what they asked for and you could not show, and `private/` in the folder of that version holds the posting and your answers.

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

`curricle approve` lets you answer or decide in the terminal, without the agent. To accept approvals only from there, run `curricle config --strict true`. A "no" of yours can still arrive through the agent, because it only takes something away. The whole list is in the [command contract](cli-contract.md).

## Configuration

`curricle config` alone shows the settings of the workspace. Each option changes one:

| Option | Effect |
|---|---|
| `--lang en`, `--lang it` | Language of the conversation |
| `--reviews quick`, `standard`, `full` | Readings of a draft: evidence alone; evidence, recruiter, hiring manager and editor; all fourteen |
| `--strict true`, `false` | Accept approvals only from `curricle approve`. Turning it off needs your terminal |
| `--forbid WORD` | A word that must never appear |
| `--allow PHRASE` | A phrase that no writing rule reports; also lifts a forbidden word |
| `--disable RULE`, `--enable RULE` | Turn a writing rule off or on again |

## Versions of one resume

`curricle compose --variant technical` writes another version from the same facts: `balanced`, `technical`, `leadership`, `impact`, `concise`, `complete`, `transition`. `curricle compare` shows what changed and which requirements each one covers.

## A contact that the agent must not see

```bash
curricle identity add phone
```

It asks for the value in the terminal. The agent sees only a shortened hint: for a phone the last four digits, for an email the first two letters and the domain. A link is shown whole.

## Templates

| Template | For | Look |
|---|---|---|
| Classic ATS | most applications | sans serif, plain headings, one page for most careers |
| Technical Specialist | technical work | skills first, title and employer on one line, compact |
| Executive | management, consulting | serif, centred name, wide margins |

A4 and Letter, English and Italian. All are PDF/A-2a and PDF/UA-1. Examples made from invented people are in [examples](examples/README.md).

## What is in .career

`.career/` is the workspace. On macOS and Linux only you can read it, and its `.gitignore` keeps it out of Git.

| Inside | Content |
|---|---|
| `career.json` | The state: facts, approvals, postings and drafts. Do not edit it |
| `PROFILE.md` | A readable summary. Edits to it are not read |
| `originals/` | Copies of the documents that you imported, contacts included |
| `texts/` | The text taken from each document and posting |
| `state/tasks/` | The files of the step that the agent is working on |
| `applications/` | Working files of each version, with previews |
| `lock` | Lets one command run at a time |

The package that you send is outside, in `applications/`.

```bash
curricle backup ~/career-backup
curricle restore ~/career-backup
curricle forget s2 --dry-run
curricle delete
```

`curricle forget f7` takes back one approved fact that turned out wrong. `forget s2` removes a document, the facts that rest on it and the texts that use them, and lists the copies that it cannot reach, such as exported packages and backups. `delete` works also on a damaged workspace. Backups are not encrypted.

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
| `workspace_busy` | Another command is running: wait for it to end, or stop that process. Do not remove `.career/lock` |
| `state_modified_externally` | Somebody edited `career.json`. Undo the edit, or run `curricle restore FOLDER` with a backup: the damaged `.career` is first moved to `.career-damaged-DATE` |
| `attempts_exhausted` | The agent failed three times. `curricle task retry` gives it three more |

## Update and remove

```bash
cargo install --git https://github.com/MatteoVincenti/curricle curricle --force
curricle update
curricle uninstall
cargo uninstall curricle
```

If you installed with `--global`, also run `curricle uninstall --global` before `cargo uninstall`. `uninstall` removes only the files that it installed and that nobody changed. Your `.career/` stays until you run `curricle delete`.
