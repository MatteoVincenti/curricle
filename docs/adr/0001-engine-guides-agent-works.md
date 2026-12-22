# 1. The engine guides, the agent works

Status: accepted, 2026-12-22

## Context

People already pay for an agent. A tool that calls a model needs a key, a second bill and a server to trust. A skill made only of instructions depends on the agent to follow a long procedure, to count, and to remember what it did: long conversations are cut, and models agree with themselves.

## Decision

The engine is a local program that never calls a model. It keeps the state and returns one step at a time. The agent does the work that needs language and hands in a JSON file, which is checked against the sources and accepted whole or not at all.

## Consequences

- Any agent with a shell works. A conversation can be lost at any point.
- The instructions live in the program and are read when needed: the skill stays small.
- Tests replay recorded answers, so no test needs a model.
- Each step is a round trip. The engine prints short packets directly to save one.
- The engine cannot know whether the agent is honest. The documents say it.
