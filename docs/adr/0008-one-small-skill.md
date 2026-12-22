# 8. One small skill for every agent

Status: accepted, 2026-12-22

## Context

Most agents read `.agents/skills`; Claude Code reads `.claude/skills`. Long skills cost tokens in every session and grow old when the program changes. Codex shows only the name of a skill, not its description.

## Decision

One `SKILL.md`, the same for all, copied by `curricle install` into the folders that the chosen agents read. It explains the loop and what the engine cannot check. Everything else comes from the step. Its name, `curricle-resume`, says what it is for. Reviewer roles are tasks of the engine and not agent files.

## Consequences

- Nothing to keep in step between providers. `protocol` in the skill lets the engine detect an old copy.
- `allowed-tools` is left out, because it was reported to stop activation without a person at the terminal. `install --allow` adds narrow permission rules for Claude Code when the person asks.
- Agents that have no shell cannot use it.
