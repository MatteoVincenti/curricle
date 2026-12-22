# Command contract

Names, exit codes, error codes and JSON fields in this page are stable within a major version. Messages are not.

## Streams and options

Results go to stdout, everything else to stderr. With `--json`, stdout holds one JSON document, or one event per line for `history`. Control characters from documents are removed before printing.

| Option | Effect |
|---|---|
| `-C`, `--workspace FOLDER` | Use this workspace. Also `CURRICLE_WORKSPACE`. Without it, the closest `.career` in this folder or above |
| `--json` | Machine readable output |
| `-q`, `--quiet` | No notes on stderr |
| `-v`, `--verbose` | Every check in reports, timing on stderr |

`SOURCE_DATE_EPOCH` fixes the clock, for reproducible runs. No command asks a question unless it is marked "terminal" below; the others never block on input.

## Exit codes

| Code | Meaning | What to do |
|---|---|---|
| 0 | Done | |
| 1 | Internal error, or the file system refused | Read the message |
| 2 | Wrong use of the command | `curricle help COMMAND` |
| 3 | The answer or the request breaks a rule. Nothing was stored | Correct the places listed and submit again |
| 4 | The task belongs to an older state | `curricle next` |
| 5 | Only the person can go on, in a terminal | Tell them the command |
| 6 | A check ran and did not pass | Read the report |
| 7 | Workspace missing, busy or damaged | Read the code of the error |
| 8 | A file or an address could not be read | Read the code of the error |

Errors have this form with `--json`: `{"error":{"code":"…","message":"…","issues":[{"code":"…","path":"facts[2].quote","message":"…"}]}}`. A command with exit code 6 prints its report instead.

## Commands

**[agent]** marks commands that open a task for an AI agent and print the step. They do nothing alone: without an agent, no meaning is extracted and no text is written.

| Command | What it does |
|---|---|
| `curricle init [FOLDER] --lang en\|it` | Create a workspace |
| `curricle next` | Print the current step. Safe to repeat |
| `curricle submit TASK [--file F]` | Check and store an answer, print the next step |
| `curricle task show`, `curricle task retry` | Print the open task again; allow three more answers |
| `curricle approve` | Terminal: the person answers or decides without the agent |
| `curricle ingest FILE\|URL\|-… [--voice\|--third-party] [--pasted] [--dry-run]` | Import documents, pages or writing samples |
| `curricle ingest --done` | No more documents |
| `curricle normalize FILE\|URL` | Print the clean text |
| `curricle extract SOURCE` | [agent] Read a source again |
| `curricle discover` | [agent] Questions about the career, without a posting |
| `curricle profile`, `curricle evidence [ID]` | What is known; where it comes from |
| `curricle identity add email\|phone\|link [VALUE]` | Terminal without VALUE: a contact that the agent never sees |
| `curricle interview` | [agent] Another round of questions |
| `curricle voice [--again]` | Print the voice; [agent] define it again |
| `curricle config …` | `--lang`, `--reviews quick\|standard\|full`, `--strict true\|false`, `--forbid`, `--allow`, `--disable`, `--enable` |
| `curricle job add FILE\|URL\|-`, `curricle job general` | Open an application |
| `curricle job list`, `curricle job use ID` | List and switch |
| `curricle analyze` | [agent] Read the posting again |
| `curricle match [--again]`, `curricle gaps` | The report; [agent] compare again; what is missing |
| `curricle compose [--variant V] [--again]` | [agent] Write a version. Alias `tailor` |
| `curricle refine [REQUEST]` | [agent] Rewrite lines. Aliases `humanize` and `optimize` |
| `curricle lint [FILE]` | Findings of the writing rules |
| `curricle critique [--role R]`, `curricle challenge` | [agent] A separate reading |
| `curricle layout` | [agent] Choose template, paper and length again |
| `curricle render [--preview [--template T]]` | Print and read back; or print drafts in every template |
| `curricle ats [FILE]` | Report on the files, or what parsers read in any PDF or DOCX |
| `curricle compare` | Differences between versions |
| `curricle validate` | Every quote, approval and original file |
| `curricle audit` | The gates before the package |
| `curricle export [--to FOLDER] [--dry-run]` | Write the package. Alias `apply`. Nothing is sent |
| `curricle status`, `curricle history` | Where the work stands; what happened |
| `curricle forget SOURCE [--dry-run] [--yes]` | Delete a source and everything that rests on it. Terminal without `--yes` |
| `curricle backup FOLDER`, `curricle restore FOLDER` | Copy out and in |
| `curricle delete [--dry-run] [--yes]` | Delete the workspace. Terminal without `--yes` |
| `curricle install [--agent A]… [--global] [--allow] [--force] [--dry-run]` | Install the skill |
| `curricle update`, `curricle uninstall [--global]` | Refresh or remove the installed skill; both take `--dry-run` |
| `curricle doctor` | Check installation and workspace |
| `curricle schema [NAME]`, `curricle capabilities` | JSON schemas; what this version can do |
| `curricle completions SHELL` | bash, zsh, fish, elvish, powershell |

`humanize` and `optimize` exist because people look for these words. They open the same task as `refine`: apply the writing rules, the voice and the request of the person. They do not try to deceive a detector.

## Error codes

Refused answers list one code for each problem. The most common: `schema_invalid`, `quote_not_found`, `number_not_in_quote`, `name_not_in_quote`, `tech_not_in_quote`, `level_too_high`, `statement_above_level`, `polarity_unsupported`, `needs_own_decision`, `decision_missing`, `reply_missing`. Each comes with the path of the field and a sentence that says how to correct it.

Others: `no_workspace`, `workspace_busy`, `state_modified_externally`, `schema_unsupported`, `stale_task`, `duplicate_submit`, `attempts_exhausted`, `approve_in_terminal`, `terminal_needed`, `confirmation_needed`, `protocol_version_mismatch`, `network_blocked`, `blocked_address`, `too_large`, `limit_exceeded`, `timeout`, `encrypted`, `corrupt`, `scanned_document`, `empty_document`, `unsupported_format`, `read_only_fs`, `file_check_failed`, `audit_failed`, `file_changed`, `render.unsupported-characters`, `render.too-wide`.
