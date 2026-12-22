# 5. One file holds the state

Status: accepted, 2026-12-22

## Context

A database would need migrations and a tool to look inside. Many small files can disagree with each other after a crash. People should be able to read, copy and delete their career without us.

## Decision

`.career/career.json` holds everything that was decided, with a checksum, and is replaced in one atomic write. Texts and originals are stored under their hash before the state that names them. Everything else can be made again.

## Consequences

- A crash leaves the old state or the new one.
- Backup is a copy of a folder.
- A change made by hand is detected at the next command. It can be forged by whoever recalculates the checksum: this is a control against accidents, not a signature.
- The whole state is written each time. A career is small enough.
