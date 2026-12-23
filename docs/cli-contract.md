# Command contract

Names, exit codes, error codes and JSON fields in this page are stable within a major version. Messages are not.

## Streams and options

Results go to stdout, everything else to stderr. With `--json`, stdout holds one JSON document, or one event per line for `history`, also when the command line is wrong; help and version are always plain text. Control characters and bidirectional controls from documents are removed before printing, also inside JSON strings.

| Option | Effect |
|---|---|
| `-C`, `--workspace FOLDER` | Use this workspace. Also `CURRICLE_WORKSPACE`. Without it, the closest `.career` in this folder or above. `init` without a folder and `restore` write there |
| `--json` | Machine readable output |
| `-q`, `--quiet` | No notes on stderr |
| `-v`, `--verbose` | Every check in reports, timing on stderr |

`completions --json` gives `shell` and `script`. `SOURCE_DATE_EPOCH` fixes the clock, for reproducible runs. No command asks a question unless it is marked "terminal" below; the others never block on input.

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
| 7 | Workspace missing, busy or damaged, or files that would be overwritten | Read the code of the error |
| 8 | A file or an address could not be read | Read the code of the error |

Errors have this form with `--json`: `{"error":{"code":"…","message":"…","issues":[{"code":"…","path":"facts[2].quote","message":"…"}]}}`. A command with exit code 6 prints its report instead, and `export`, which has none, prints the error.

## Commands

**[agent]** marks commands that open a task for an AI agent and print the step. They do nothing alone: without an agent, no meaning is extracted and no text is written.

| Command | What it does |
|---|---|
| `curricle init [FOLDER] --lang en\|it` | Create a workspace |
| `curricle next` | Print the current step. Safe to repeat. `--protocol N` is refused when the engine speaks another |
| `curricle submit TASK [--file F]` | Check and store an answer, print the next step. See below |
| `curricle task show`, `curricle task retry` | Print the open task again; allow three more answers |
| `curricle approve` | Terminal: the person answers or decides without the agent |
| `curricle ingest FILE\|FOLDER\|URL\|-… [--recursive] [--exclude NAME]… [--voice\|--third-party] [--pasted] [--dry-run]` | Import documents, pages or writing samples. See below |
| `curricle ingest --done` | No more documents |
| `curricle normalize FILE\|URL` | Print the clean text |
| `curricle extract SOURCE` | [agent] Read a source again |
| `curricle discover` | [agent] Questions about the career, without a posting |
| `curricle profile`, `curricle evidence [ID]` | What is known; where it comes from |
| `curricle identity add email\|phone\|link [VALUE]` | Terminal without VALUE: a contact that the agent never sees |
| `curricle interview` | [agent] Another round of questions |
| `curricle voice [--again]` | Print the voice; [agent] define it again |
| `curricle config …` | `--lang`, `--reviews quick\|standard\|full`, `--strict true\|false` (terminal to switch off), `--forbid`, `--allow`, `--disable`, `--enable` |
| `curricle job add FILE\|URL\|-`, `curricle job general` | Open an application; `--name`, `--lang` |
| `curricle job list`, `curricle job use ID` | List, with the folder of the last export, and switch |
| `curricle analyze` | [agent] Read the posting again |
| `curricle match [--again]`, `curricle gaps` | The report; [agent] compare again; what is missing |
| `curricle compose [--variant V] [--again]` | [agent] Write a version. Alias `tailor` |
| `curricle refine [REQUEST]` | [agent] Rewrite lines. Aliases `humanize` and `optimize` |
| `curricle lint [FILE]` | Findings of the writing rules, with the words that the workspace forbids or allows; `--lang` for a file. See below |
| `curricle critique [--role R]`, `curricle challenge` | [agent] A separate reading |
| `curricle layout` | [agent] Choose template, paper and length again |
| `curricle render [--preview [--template T]]` | Print and read back; or print drafts in every template |
| `curricle ats [FILE]` | Report on the files, or what parsers read in any PDF or DOCX |
| `curricle compare` | Differences between versions |
| `curricle validate` | Every quote, approval and original file |
| `curricle audit` | The gates before the package |
| `curricle export [--to FOLDER] [--replace] [--dry-run]` | Write the package. Alias `apply`. Nothing is sent. See below |
| `curricle status`, `curricle history` | Where the work stands; what happened |
| `curricle forget SOURCE\|FACT [--dry-run] [--yes]` | Delete a source and everything that rests on it, also in a `PROFILE.md` edited by hand. With a fact, such as `f7`: take back its approval; it returns only if they say that it was right. Terminal without `--yes` |
| `curricle backup FOLDER`, `curricle restore FOLDER` | Copy out and in |
| `curricle delete [--dry-run] [--yes]` | Delete the workspace, also one that does not load. Terminal without `--yes` |
| `curricle install [--agent A]… [--global] [--allow] [--force] [--dry-run]` | Install the skill |
| `curricle update`, `curricle uninstall [--global]` | Refresh or remove the installed skill; both take `--dry-run` |
| `curricle doctor` | Check installation and workspace |
| `curricle schema [NAME]`, `curricle capabilities` | JSON schemas; what this version can do |
| `curricle completions SHELL` | bash, zsh, fish, elvish, powershell |

`humanize` and `optimize` exist because people look for these words. They open the same task as `refine`: apply the writing rules, the voice and the request of the person. They do not try to deceive a detector.

## Import of folders

`ingest FOLDER` reads the files of the folder whose extension is pdf, docx, md, markdown, txt, text, html, htm, xhtml, json, yaml, yml, toml or csv, sorted by name. It leaves out hidden files, symbolic links and the files of packages that `curricle export` wrote, goes into subfolders only with `--recursive`, never enters `.career`, `node_modules` or `.git`, and leaves out every file or folder given to `--exclude`, by its name or by its path. An exclusion that matches nothing stops the command with `exclude_unmatched` before anything is imported, and wildcards are refused with `bad_exclude`. A file of a folder that cannot be read, such as a scan, is skipped; a file named on the command line stops the command. More than 200 documents from folders are refused with `limit_exceeded` and the count. `--dry-run` lists what would be read and what is skipped, with the reason. `--json` gives `documents` and `skipped`.

At most 200 different contacts are kept from one document, and a note says how many were left out. Contacts in file names are hidden in what `ingest` prints.

## Lint of a file

In a Markdown file, headings, list marks, emphasis, comments and front matter are structure and not text: each item of a list is checked as a bullet, a paragraph of whole sentences as a summary. In other files each line is a bullet. The number in a finding is the line of the file where the passage begins.

## Export

The package never replaces a file of the person. Before the first write, every target is looked at: a file that exists is replaced only if it is what Curricle wrote there last time (`private/manifest.json` lists the checksum of each file under `written`) or if it equals what would be written. Otherwise nothing is written and the error is `would_overwrite` (exit 7) with the list of files: export to another folder with `--to`, or use `--replace`. A folder given with `--to` holds one version: when its printed files are others, all of it is refused in the same way, because the person may have sent it. The folder of the workspace itself is refused with `target_blocked`. A target, or a folder on the way below the chosen one, that is a symbolic link is refused with `linked_folder`, also with `--replace`. Where a folder has the name of a file, a file has the name of a folder, or nothing can be written, the error is `target_blocked`. `--dry-run` lists what is new, replaced, equal and refused; `--json` has these lists as `new`, `replaced`, `equal`, `refused`, `linked` and `blocked`. The permission rule of `install --allow` covers `curricle export` alone, not `--replace` or `--to`.

## Damaged or busy workspaces

`workspace_busy` means that another command holds the workspace: wait for it to end, or stop that process. Removing `.career/lock` lets two commands write at once.

A workspace that was edited by hand, is damaged or has lost its `career.json` does not load, and `curricle init` does not reuse it. `curricle restore FOLDER` then moves it to `.career-damaged-DATE` beside it, deleting nothing, and puts the backup in its place; `--json` gives the folder as `moved`. `curricle delete` removes it. `delete` and `forget` name the copies that they leave behind: packages that still exist, and folders moved aside. Without a workspace that loads, `delete` cannot name the packages and says only that they stay. A workspace that loads is never moved.

## Answers and approvals

With `--file` outside the folder of the task, the reasons of a refusal do not repeat keys or values of the file.

`install --allow` lets Claude Code run `curricle submit` without asking, and approvals travel through `submit`. Only `curricle config --strict true` keeps them in the terminal of the person.

## Error codes

Refused answers list one code for each problem. The most common: `schema_invalid`, `quote_not_found`, `number_not_in_quote`, `name_not_in_quote`, `tech_not_in_quote`, `level_too_high`, `statement_above_level`, `polarity_unsupported`, `needs_own_decision`, `decision_missing`, `reply_missing`, `note_missing`, `already_read`, `reason_missing`, `refused_by_the_person`. Each comes with the path of the field and a sentence that says how to correct it. At most 20 are listed, and the message says how many more there are.

A refused answer has `answer_refused` as the code of the error, and these codes in `issues`. An answer that cannot be read at all is `answer_unreadable` and does not count as an attempt.

Others, by exit code:

- 1: `io`, `read_only_fs`, `internal`, `json`, `no_home`, `render.docx`
- 2: `usage`, `bad_exclude`
- 3: `answer_refused`, `answer_unreadable`, `protocol_version_mismatch`, `not_approved`, `no_application`, `no_draft`, `no_match`, `no_knowledge`, `not_rendered`, `unknown_source`, `unknown_item`, `unknown_application`, `unknown_variant`, `unknown_role`, `unknown_rule`, `contact_invalid`, `step_first`, `linked_folder`, `not_a_folder`, `changed_by_hand`, `settings_unreadable`, `render.unsupported-characters`, `render.too-wide`, `render.bad-created`, `render.layout`, `render.pdf`, `render.preview`
- 4: `stale_task`, `duplicate_submit`
- 5: `attempts_exhausted`, `approve_in_terminal`, `terminal_needed`, `confirmation_needed`, `cancelled`, `interrupted`
- 6: `file_check_failed`, `audit_failed`, `file_changed`, `file_missing`, `lint_errors`, `invalid`, `doctor`
- 7: `no_workspace`, `workspace_exists`, `workspace_busy`, `would_overwrite`, `target_blocked`, `workspace_link`, `state_damaged`, `state_modified_externally`, `schema_unsupported`, `text_missing`, `text_changed`
- 8: `file_unreadable`, `no_folder`, `exclude_unmatched`, `target_exists`, `network_blocked`, `blocked_address`, `http_status`, `invalid_url`, `not_text`, `too_large`, `limit_exceeded`, `timeout`, `encrypted`, `corrupt`, `scanned_document`, `empty_document`, `unsupported_format`
