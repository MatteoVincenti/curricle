# Map of the code

Written by `cargo xtask generate` from the first sentence of each file. Read it before you open files.

**crates/curricle/src/**
- `child.rs`: Documents are parsed in a child process with a memory budget and a deadline
- `cli.rs`: The commands
- `files.rs`: Printing the resume and reading it back
- `folder.rs`: A folder of documents given to `ingest`: which files are read, and why the others are not
- `import.rs`: Documents, pages and postings enter here
- `inspect.rs`: Commands that only read: where the work stands, what is known, what the engine can do
- `install.rs`: Puts the skill where AI agents look for it, remembers what it wrote, and takes back only that
- `main.rs`: `curricle`: the command line of the engine
- `markdown.rs`: The passages of a text for the writing rules: in Markdown, the marks of structure are not words
- `out.rs`: What the program says and how it ends
- `overwrite.rs`: What an export finds in its folder: a file of the person is not replaced without being asked
- `package.rs`: What leaves the workspace: the application package, backups, and deletions
- `person.rs`: What only the person does, in a terminal: approvals in strict mode, private contacts, settings
- `steps.rs`: `next` and `submit`: the loop between the engine and the agent
- `workspace.rs`: The `.career` folder

**crates/curricle/tests/**
- `acceptance.rs`: The acceptance scenario of the project, with the real program and recorded answers instead of an AI

**crates/curricle/tests/common/**
- `mod.rs`: Runs the real program in an empty folder

**crates/curricle/tests/**
- `contract.rs` (long): The command contract of `docs/cli-contract.md`, tried with the real program
- `documents.rs`: What the documents of the project show is what the program says
- `evaluation.rs` (long): Measures the engine on synthetic fixtures and prints the report of `cargo xtask eval`
- `install.rs`: The installer, in a temporary home and folder: it writes its own files and takes back only those
- `personas.rs`: Every other scenario of `fixtures/scenarios`, replayed with the real program up to its package
- `readers.rs`: Programs written by other people read the files: `pdftotext` in CI on Linux, `textutil` on macOS
- `security.rs` (long): `docs/threat-model.md`, tried with the real program on inputs that are built here
- `workspace.rs` (long): The `.career` folder and what leaves it: damage, locks, permissions, backups, deletions and exports

**crates/curricle-core/src/**
- `ats.rs`: Checks of a rendered resume, made on the file itself and never on the intention
- `contacts.rs`: Contacts and personal identifiers: found by the engine, hidden from the agent, inserted by the engine
- `dates.rs`: Months and periods: read them from prose, print them, count them without counting overlaps twice
- `document.rs`: What a reader found in a file
- `flow.rs`: What happens next
- `forget.rs`: Removal of a source, or of one approved fact, with everything that rests on it
- `guard.rs` (long): Rules against text that claims more than its evidence: team results, "at least", credentials, hidden marks
- `job.rs`: What a posting asks for, and which facts answer it
- `jsonresume.rs`: Export in the JSON Resume format (schema 1.0.0)
- `ledger.rs` (long): The evidence ledger: nothing enters the knowledge base unless the engine finds it in a source
- `lib.rs`: The part of Curricle that decides: which facts are supported, how a job matches, what happens next
- `model.rs` (long): The career: one document that holds everything Curricle knows, as it is stored
- `print.rs`: The printable resume: only what an employer may see
- `report.rs`: Reports for the person: the eight measures, the evidence behind each line, the final audit, the comparison of versions
- `resume.rs` (long): The resume: prose written by the agent, everything else inserted by the engine
- `say.rs`: Sentences that the person reads, in the two languages of the first release
- `score.rs`: Scores that a person can redo with a pencil
- `tasks.rs` (long): The contract between the engine and the agent: what a task contains, and what its answer may change
- `testing.rs`: A small synthetic career shared by the tests of this crate
- `view.rs` (long): Compact texts for agents, and the pages that a person reads before deciding

**crates/curricle-core/tests/**
- `adversarial.rs` (long): A careless or dishonest agent: one test for each guarantee of `docs/rules/evidence.md` and each attack
- `claims.rs`: Sentences that say or deny that a person did something: no false one that we know passes without a question

**crates/curricle-core/tests/common/**
- `claims.rs`: What the engine does with one sentence that is true or false of a person
- `mod.rs`: A small world of one invented person, built through the checks of the ledger
- `replay.rs`: Replays the recorded answers of a scenario against the engine, with no program and no files written

**crates/curricle-core/tests/**
- `left_open.rs`: What a person never had, failed or left to others, told in many ways: refused, or asked one by one
- `paraphrases.rs`: Honest rewordings that the checks must accept: each one refused is work that a person pays for
- `properties.rs`: What must hold for any answer, any mapping and any text, tried on generated ones
- `scenario.rs`: The whole flow without any I/O: recorded answers of an agent and of a person, replayed against the engine
- `taken_back.rs` (long): What the person refused or corrected does not come back
- `unseen.rs`: What the person never saw, denied or corrected must not be printed: the attacks of the last review

**crates/curricle-ingest/src/data/**
- `csv.rs`: CSV rows, with the files of a LinkedIn export written as resume blocks
- `resume.rs`: JSON Resume v1 written as the blocks a resume has
- `tree.rs`: One ordered tree for JSON, YAML and TOML

**crates/curricle-ingest/src/**
- `data.rs`: Structured files as labelled lines, in the order they were written

**crates/curricle-ingest/src/docx/**
- `body.rs`: WordprocessingML to light Markdown
- `package.rs`: The zip container
- `xml.rs`: A small XML tree with local names only

**crates/curricle-ingest/src/**
- `docx.rs`: DOCX reading: a few parts of the zip, inflated in memory with a budget, then walked as trees

**crates/curricle-ingest/src/html/**
- `markdown.rs`: Headings, lists, table rows and link text; everything else is paragraphs

**crates/curricle-ingest/src/**
- `html.rs`: HTML to light Markdown: hidden elements are removed first, then the article is looked for
- `lib.rs`: Readers for untrusted input: documents, structured files and web pages

**crates/curricle-ingest/src/pdf/**
- `device.rs`: Collects the glyphs of one page and decides which of them a reader can see
- `layout.rs`: From placed glyphs to lines in reading order

**crates/curricle-ingest/src/**
- `pdf.rs`: PDF reading with hayro, and pdf-extract as a second opinion
- `tests.rs`: 
- `text.rs`: Plain text and Markdown: decoding, and the comments that Markdown hides

**crates/curricle-ingest/src/web/**
- `address.rs`: Which addresses belong to the public internet
- `tests.rs`: 

**crates/curricle-ingest/src/**
- `web.rs`: Fetch one page the person asked for, without letting the address reach anything local

**crates/curricle-ingest/tests/**
- `properties.rs`: No input may panic a reader or get past its limits

**crates/curricle-render/src/**
- `docx.rs`: A small Word writer: named styles, one bullet list, hyperlinks, core properties
- `lib.rs`: Draw a [`PrintDoc`] as PDF or DOCX
- `typeset.rs`: Typst, embedded: a world with our templates and fonts and nothing else

**crates/curricle-render/tests/common/**
- `mod.rs`: Invented people and companies, and readers of the rendered files

**crates/curricle-render/tests/**
- `determinism.rs`: The same document gives the same bytes, also in another process
- `docx.rs`: The DOCX, unpacked and parsed
- `pdf.rs`: The PDF, read back by two independent readers

**crates/curricle-text/src/**
- `chars.rs`: Classify every character that a reader cannot see or that a parser may misread
- `denial.rs`: What a sentence denies, wishes or tells of others, so that it proves nothing for the person
- `lang.rs`: The two supported languages and a small detector based on function words
- `lib.rs`: Text handling shared by every other crate: character hygiene, sentences, numbers, wording levels
- `lint.rs` (long): Editorial rules for resume prose in English and Italian
- `normalize.rs`: Turn raw text into the form that quotes are verified against, and report every change
- `numbers.rs`: Read figures from English and Italian prose so that they can be compared by value and unit
- `plain.rs` (long): The plain forms in which a resume says what somebody did or had
- `sentence.rs`: Split text into the units that a quote is widened to: sentences and list items
- `stems.rs`: Compare wording by stems, to show which words a sentence adds to the facts behind it
- `style.rs`: Measures of a person's writing, used to describe their voice with numbers instead of adjectives
- `terms.rs`: Names in prose: known technologies with their aliases, and tokens that look like proper names
- `wording.rs`: Words that change how much a sentence claims: responsibility, negation, hedging, proficiency

**crates/curricle-text/tests/**
- `corpus.rs`: Invented resumes: ordinary writing must stay nearly silent, stock phrases must not

**xtask/src/**
- `check.rs`: The checks that a change must pass
- `dist.rs`: Archives, npm packages, checksums and the bill of materials of a release
- `docs.rs`: Documents say what the program does: links, commands and sizes are checked
- `generate.rs`: Files written from other files
- `hook.rs`: What the hooks of Claude Code call
- `main.rs`: Development tasks
- `privacy.rs`: Nothing personal enters the repository: no private paths, no real contacts, no unknown documents
- `release.rs`: What must hold before a version is published
