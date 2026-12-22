# 2. A fact needs a quote, an approval needs a hash

Status: accepted, 2026-12-22

## Context

Asking a model "do not invent" does not stop it, and a second model that checks the first shares its habits. Similar tools check numbers. Inflated responsibility, results borrowed from another position and conditional sentences turned into facts are at least as harmful, and are not numbers.

## Decision

A fact quotes its source. The engine finds the quote, extends it to the whole sentence, and looks there for each number, date, name and tool of the statement. Words of responsibility have levels, and a statement cannot exceed the level of its source. Prose cites facts; a line cites only facts of its own position. Names, titles, dates, contacts, skills and durations are printed by the engine. Every approval stores the hash of what was approved.

## Consequences

- The most common inventions are refused by a program, with a reason.
- The checks work on words. They accept a quote that does not mean what the statement says, and sometimes refuse an honest paraphrase: the refusal explains how to correct it.
- Changing a fact voids the approvals of what cites it.
- Meaning is judged by a separate reviewer and by the person, who sees fact and quote side by side.
