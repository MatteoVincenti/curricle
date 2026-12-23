# Execution log

What was done in each phase, with what was really run. Limits are listed, not hidden.

## Phase 0. Prototype and foundations, 2026-12-22

**Done.** Research with sources (`docs/research`), nine decision records, threat model, workspace of five crates and `xtask`, tools for agents that work on the code, community files, CI, public repository with its protections active before the first push.

**Tried first.** Typst 0.15.1 to PDF/A-2a and PDF/UA-1, read back by two extractors and by PDFKit of macOS: same text apart from white space, accents and € included. The same bytes in a debug and in a release build. A release program of 41.9 MB with Typst and the fonts.

**Decisions.** ADR 1 to 9. Prompts and flow moved from the program to the core: ADR 6.

**Not done.** veraPDF and Word were not used. The names on trademark registers were not searched.

## Phase 1. One path from end to end, 2026-12-22

**Done.** Evidence ledger, tasks, flow, storage, child process, commands. The scenario `backend-it` goes from an old resume and a personal page to PDF and DOCX with recorded answers.

**Run.** `cargo test -p curricle-core`: 48 passed. `cargo test -p curricle --test acceptance`: 3 passed, with the real program. Two runs give the same bytes for PDF, DOCX, evidence report and manifest. 31 of 31 checks on the files passed.

**Found and corrected.**
- A denied fact was refused because of the level of its words: levels are not checked on what the person did not do.
- The voice was asked before the contacts were confirmed.
- Importing another document voided approvals, because the hash of an entry covered its quotes.
- Names of folders lost their spaces.
- `gaps` listed only open requirements and not the missing ones.
- `ats FILE` said that the two readers disagreed when only their spaces differed.

## Phase 2. Readers, rules, templates, 2026-12-22

**Done.** Readers for nine formats and for pages, 36 writing rules, three templates, DOCX writer, round trip.

**Run.** `curricle-ingest`: 32 passed, properties also at 30,000 cases. `curricle-render`: 22 passed with `preview`. `curricle-text`: all passed. The three templates were looked at, in Italian on A4.

**Limits.** Text hidden by a clip, by a later shape or by a style sheet is not detected. At most two columns are read in order. HTTPS was not tested against the internet.

## Phase 3. Posting, interview, voice, versions, reviewers, 2026-12-22

**Done.** Reading of the posting with a quote for every requirement, matching and a score that is a range, two rounds of questions with refusals remembered, voice from questions or from samples, four versions of a resume with their comparison, fourteen reviewing roles in three depths, audit with nine gates. Three more scenarios: an analyst who changes work, a manager and a consultant, two of them in English.

**Run.** All four scenarios reach the end with the real program. The attacks of `crates/curricle-core/tests/adversarial.rs` are refused, and each stands beside an honest sentence that passes.

**Found and corrected by agents that looked for holes.** Words that the lists did not hold, such as "drove" and "decuplicato", let a line claim more than its fact. Homonyms such as "lead time" refused honest sentences. What still passes is listed in [rules/evidence.md](rules/evidence.md).

## Phase 4. Integration with agents, 2026-12-22

**Done.** One skill of 5 KB, an installer that keeps a manifest and removes only its own files, narrow permission rules on request, a plugin for Claude Code, a driver that holds a whole conversation with a real agent (`tests/live`).

**Run.** Whole conversations in Italian, with an invented candidate whose replies are fixed and checked against what the engine stored:

| Agent | Turns | Time | Commands and tools | Answers refused by the engine | Output tokens |
|---|---|---|---|---|---|
| Claude Code | 19 | 349 s | 121 | 2 | 27,696 |
| Codex | 21 | 534 s | 75 | 0 | 118,953, as Codex counts them |

Both ended with a PDF and a DOCX that passed every check, and both resumes were read by hand. One conversation each: these are observations, not averages.

**Found and corrected.** The first conversation of each agent stopped before the end, both times because of the script of the candidate: it answered the question about the layout in the wrong language, and it did not confirm two lines one by one, as the engine asks. The conversations also showed two faults of the engine. After a correction such as "they were 42, not 40" the reviewers no longer saw the first sentence. Work that belonged to no job was accepted without asking which one.

**Not done.** GitHub Copilot, Cursor and others were not tried. The skill is written to the open format, and the README says which agents were tested.

## Phase 5. Packages and release, 2026-12-22

**Done.** Archives for five platforms, npm packages without install scripts, checksums, list of components, attestations, notices of every linked library, a workflow that builds and tries all of it and publishes only with a second yes in a protected environment.

**Run.** The workflow ran on GitHub with publishing off. The first run failed in two places: Windows has no `unzip` in that shell, and no arm64 machine of `macos-26` was free. The second, on `macos-15`, built and tried all five archives, wrote the checksums and the list of components, and installed the npm packages on Linux, Windows and macOS. On the version of the last review, on 2026-12-23, it built and tried the five archives again and installed the packages on Linux and Windows. GitHub had no arm64 Mac free for the last job, so that job now runs on an Intel Mac. Nothing was published.

## Phase 6. Last review and measures, 2026-12-22

**Done.** Four agents without knowledge of each other read the finished engine: one attacked the facts, one the program, one followed the documents to the letter, one compared the result with the specification. They reported 41 findings. All were corrected or recorded as decisions, apart from what is listed under "Left".

**The findings that mattered most.**
- What a sentence denied could lend its names: "I never used Kubernetes" was enough to print Kubernetes. `wording::affirmed` now drops denied and planned parts first.
- Two documents with two different figures for the same thing were both approved without a sign. Both are now marked for the person.
- The approval of the text did not cover the name, the contacts and the last line of the page. It now covers the whole page.
- `export` replaced files of the person with the same name. It now looks at every target first and refuses.
- The pre-push check read the working folder and not the commits. It now reads the commits, their messages and the removed files.
- A file given with `submit --file` came back in the error message, so that an agent could read any file through it.
- The skill told people to run an installation command that does not work before the publication.

**Run.** Each correction has a test. For 18 guarantees of the core and 15 of the program and its tools the correction was removed, the test failed, and the code was restored.

**A second check.** Two more agents then attacked the corrected engine, one the facts and one the program. They reported 18 findings, and all were corrected.
- A fact whose own statement repeated the denial still lent the denied tool, and so did wishes ("I want to learn Kubernetes") and denials that follow the name ("Kubernetes no").
- An exam that was not passed, a degree left halfway and an award not won could become entries.
- "A team led by a senior engineer" gave the person the level of a leader. In the other direction, nurses, teachers and cooks who lead people were refused, because the rule knew only the words of an office.
- `ingest --exclude` with a mistyped name, or with the slash that a shell adds, imported the document that the person wanted to keep out, without a word.
- `match --again`, `analyze` and `layout` threw away approved work when another step came first.
- `delete` did not name the older workspaces moved aside, which hold the same personal data.

The new tests were also run on the code before these corrections, and every one failed there.

**A third check, on those corrections alone.** Two readers looked only for what the corrections had broken, and found 14 points.
- They had made the engine too strict. A job was refused because its sentence also told of a wish, "worked as a cook and wanted to learn pastry", and "senza interruzioni con Ansible" lost Ansible. Both kinds pass now, and the rules on denials have their own file, `denial.rs`, with honest and dishonest sentences side by side in its test.
- A field added to the state changed its checksum, so that a workspace of the day before did not open. A new field now stays out of the file until it holds something.
- In strict mode `analyze` still lost approved work. `<!--` in a block of code hid the rest of a file from `lint`.

**A fourth check, and a change of method.** Three readers took the corrections of the third check and the documents, and reported 24 points. Seven of the serious ones were sentences such as "finalist, chosen among ten", "I quit Economics after the second year" or "Marco led the migration", accepted as an award, a degree or work led by the person. Some had passed before, some passed because of the last corrections. Longer lists of words only moved the mistakes. So the engine now has a third outcome: when a sentence leaves the matter open, the item is marked and the person answers for it alone, with the quote in view (ADR 11). The sentences of the readers are the test `left_open.rs`: none that was false passes without a refusal or a question, and none that was honest is refused.
- A second application on the same day could replace the copy of a resume that had been sent. A folder chosen with `--to` now holds one version.
- A prompt named a command that does not exist, `identity set`. The check of the documents now reads the second word of a command too.

**A fifth check, and the rules turned round.** Two readers wrote 247 false and 236 honest sentences without looking at the rules. 169 of the false ones were accepted with no question. The engine looked for words of doubt, and these had none. It now looks for the plain forms of a resume and asks about everything else (ADR 11, `curricle_text::plain`). Six rounds of four writers each then wrote 640 new sentences, always before seeing a result:

| Round | False accepted with no question | Honest asked | Honest refused |
|---|---|---|---|
| 1 | 11 of 320 | 90 of 320 | 15 of 320 |
| 2 | 2 of 320 | 82 of 320 | 15 of 320 |
| 3 | 4 of 320 | 65 of 320 | 19 of 320 |
| 4, half of it dry lines | 15 of 320 | 65 of 320 | 13 of 320 |
| 5 | 6 of 320 | 49 of 320 | 15 of 320 |
| 6, opened when the rules were closed | 3 of 320 | 60 of 320 | 7 of 320 |

After rounds 1 to 5 the rules were corrected in general ways: another subject at the head of the sentence, a tool named before the verb, Italian lines without a verb, work that was done by somebody named after it or by nobody. Rounds 4 to 6 asked for dry lines in half of the false sentences.

**Three readers after round 3.** One read the code, one played the person with six invented resumes, one compared the documents with the program. The person had 22 of 22 entries and 38 of 51 honest facts accepted, 6 asked and 7 refused, and 6 of 30 false items passed with no question, among them "La coordinatrice, Anna Russo, organizzava i turni" as work of the candidate. The code reader found that a Turkish İ stopped the program and that short names of months erased words from titles. The third found four sentences of ADR 11 and of the user guide that promised too much. All were corrected, the faults of the program with tests.

**Two readers after round 5.** One read the rules, one played a cook and a nurse from the documents to the exported files. They reported 18 points, all reproduced, and 17 rules that no test held.
- A line could rest on the wrong half of a sentence. From "My colleague Devon set up our Fourth software, and Tamsin counts stock on Fridays" the person approved the second claim and refused the first, and the first was still printed, because the passage around the approved fact held its words. A passage that tells also of others now lends nothing, and a line or a skill that repeats a refused claim is refused.
- A correction did not retire the old fact: "a team of 8" and "a team of 6" stood approved together, and nothing let the person take one back. The new figure, or a denial, now reopens the old fact, a later answer may reject an approved one, and `curricle forget f7` does the same.
- A degree or a certificate could not answer a requirement, so the person read that it was missing under a draft that printed it. A certificate could also be left out of the resume without a word. Both are corrected.
- "Scadenza non rinnovata" passed as a valid licence because of a mistake in a condition, and a Portuguese document was not seen as foreign.
- Honest work was marked for reasons that did not hold: "ridotto le lesioni da pressione" (as if pressure had done it), "SEM", "inserimento dati a sistema".

Each of those rules was then removed in turn, with the older ones that had no test. The rules that no sentence needed went away, the others have a test. The sentences of round 5 joined the known ones, the rules on them were corrected, and four new writers, who saw neither the rules nor the earlier sentences, wrote a sixth round. It was written while these corrections went on and stayed unread until they were closed. Its result is in the table. No rule was changed because of it, and the corrections that follow left it as it was.

**Two more readers, on those corrections.** One read the changed code, one played a dispatcher and a school cook. They found 11 more points, all reproduced and corrected, each with a test.
- The refused claim still came back when it was joined to an approved one: "Counts stock on Fridays and set up the inventory software". A claim that the person had corrected, rather than refused, came back too, and so did a skill whose refusal was worded as a sentence. Only the words of cited facts now count, and a line that comes close to a refused claim is asked with that claim in view.
- The old fact was reopened once and never again, so a third figure or a second denial left it approved. Each pair of facts is now weighed once.
- Taking back a wrong "no" still forbade what it denied.
- "Coordino due aiuto cuoche" was refused as leading, because "aiuto" reads as helping.
- A fact could be taken back on the page of the facts and not on that of the text, though the instructions said so.
- A backup left out the printed files: after a restore the program said that all was done, and the export failed.
- An empty reason for leaving something out was accepted, "Lingue" was an unusual heading, and "He covered the desk", in a letter, was called a plan.

**Two readers on these corrections in turn.** One read the changes, one played a care assistant and the foreman of an electrical site. No refused or corrected claim was in the files that they exported. Of 63 honest lines set beside refusals about something else, none was refused and 3 were asked. They found 12 points. Ten are corrected, each with a test, and so are the lost requests, seen on the way.
- A refused claim passed when an approved fact held the same words about somebody else: "Set up the inventory software", refused, beside "Used the inventory software that Devon set up", approved. The line is now asked with the refused claim in view.
- The title of another job was enough to say again what was refused in this one.
- A skill of one letter, such as C or R, was never compared with a refusal.
- "Helped the sales assistants with the stock take" counted as the whole work: a mistake made by the correction for "aiuto cuoche".
- "Monday", exempt as a day, passed as the name of the program.
- A request that the writer could not meet was told to nobody, though the instructions promised it. It now stands on the page with its reason.
- On the page of the text a wrong figure could be refused and not corrected. The words of the person are now read as a source, and the text is written again from there.
- When the text was written again because a fact went away, the other requests of the person were lost. The writer now receives them with the text before.
- Taking back a wrong "no" left refused what it had denied. It is now asked again.
- Whoever wrote "Helped residents to dress" at the level of who helps was told to use a plainer verb, and a list of more than 20 problems was cut without saying so.

Two points stay as they are. A refused claim that is joined to an approved one, with part of its words left out, is asked and not refused. The rows of a list of courses are asked also when they name the person.

**Two readers on the way back.** One followed whole sequences of answers in the code, one played two people who change their mind often, up to the exported files. The files held the last figures and none of the old ones. The way back had holes: ten points, and the answer to most of them was one mechanism for every page in place of a rule for each.
- A request about the whole text, written only in the reply, disappeared. The instructions now say that every request needs a decision, and how to name it.
- A person who told something new while reading the text got the same refusal for ever, because their words were never read. They are now read like a document.
- "My no was wrong" was refused as an answer, or lost. It now asks the refused fact again, with a mark that says why.
- What the writer had declined was forgotten when a fact was corrected, and remarks of the rules stood under "you asked for this".
- A fact brought back by a denial that was taken back had no mark, and could be approved by a general yes while another denial still contradicted it.
- The order of two decisions in one answer changed the result. Forgetting the document of a denial did not ask again what it had denied. A line close to a corrected fact was said to be close to a refused one.

A job can now be refused or corrected on any page too.

**Two more readers on the new mechanism.** The files again held the last figures and nothing refused, in English and in Italian. The way back itself still had gaps:
- A job that was refused and then brought back returned without its facts, and nobody was told. It now returns with the facts that left with it, and a fact of a refused job brings the job back.
- A no to something that the text does not cite could put a mark on a line that had none when the person read it, and the answer was refused three times. The text now comes back with the mark.
- "Put that job back", said while answering a question of the interview, was lost. Questions, contacts and layout now take such requests too.
- After the export there was no way to correct a fact: the writer could only decline "it was 5, not 4". The writer now sends such a request to the fact.
- "From 8.1 to 9.2" was refused as the corrected "from 8.1 to 8.9", because figures were compared digit by digit.
- A request with the word "evidence" or "formats" was taken for a remark of a reviewer.
- On the page of the posting, an answer about something else confirmed the posting.
- The Italian page of the files showed a warning in English, and the voice kept an example whose figure had been corrected.

The same two readers then checked these corrections. The one who played the candidates found nothing false or refused in the files, no lost request and no page that could not be left. The one who read the code found that a fact refused by itself, in the same answer as its job, came back with the job and no mark. A refusal now says whether it was of the fact or of the job, and a job that comes back lists what stays refused. Smaller things were corrected with it: facts of a refused job need no answer of their own, a refused job that is corrected is asked again, a page may be left without an answer, and a correction keeps the year that the person did not mention.

One more reading of the code found that the result still depended on the order in which an answer listed its decisions: a fact refused after its job, or a denial taken back before one, brought back what the person had just refused. The order now says nothing, and a test tries every pair of decisions both ways, from three states. The readings of this mechanism end here. A workspace saved by an unmerged version of this branch may bring back a job without its facts; none was ever released.

**The documents against the program.** Two agents that had not seen the work then followed the guides and compared the claims with the code. Eleven were not true, and the program or the text was corrected. The one that mattered: an email or a telephone number written in an answer came back to the agent whole in later steps, while the rules said that every packet hides them. Now it is hidden there, in `evidence` and in `profile`. The others: a critique asked for before another version was written could not be left; `lint` of a file did not know the words that the workspace forbids; a corrected fact kept the words of its old approval; a blocked step did not say why; `install` could stop half way when a file stood in the place of a folder. The texts on strict mode, on permissions in Windows and on `forget` said more than the program does.

**A council on the next feature.** Three agents proposed one feature each, a fourth chose, and a fifth judged as an investor who may say no. It said no twice. `ROADMAP.md` has the reasons.

**Real agents again.** With the rules closed, Claude Code and Codex each held the whole conversation once more: 20 and 21 messages of the candidate, 383 and 489 seconds, 1 and 0 calls refused by the permissions of the agent. Both exported their files, every reply was stored as written, and no line of the two resumes was false when read beside the documents and the replies.

**The scenario of the specification.** The twenty-two steps, with recorded answers in `crates/curricle/tests/acceptance.rs` and with real agents in `tests/live`:

| Steps | What shows them |
|---|---|
| 1. Build and install | `cargo install`, archives and npm packages tried by the release workflow |
| 2 to 6. Workspace, import, text, facts, their sources | `init`, `ingest`, tasks `extract` and `confirm-facts`, `evidence` |
| 7 to 10. Posting, requirements, score, what is missing | `job add`, tasks `analyze-job` and `match`, `curricle match`, `gaps` |
| 11 to 13. Interview, new facts, voice | `interview`, tasks `confirm-facts` and `voice-guide` |
| 14 to 17. Draft, writing rules, separate reviews, proof of each line | `compose`, `lint`, `review`, `audit` |
| 18 to 21. PDF, text read back, order and completeness, report on parsing | `render`, `ats` |
| 22. Approval of the package | tasks `confirm-draft` and `confirm-final`, `export` |

**Left.**
- The DOCX was read by the engine, by `textutil` of macOS and not by Word. The PDF was validated by Typst, `pdftotext` and PDFKit, not by veraPDF.
- Windows and Linux are tested by CI and were not tried by hand.
- That a reviewer is independent is what the agent declares.
- Nobody compared a resume made with Curricle with one made by a plain prompt, and no recruiter judged one.
