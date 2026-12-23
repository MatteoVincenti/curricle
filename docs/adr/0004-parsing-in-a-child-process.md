# 4. Documents are parsed in a child process

Status: accepted, 2026-12-22

## Context

PDF and DOCX files come from anywhere. A deep structure overflows the stack, a small archive expands to gigabytes, and neither can be caught inside the process that parses. On macOS the system limit on memory has no effect; we tried it.

## Decision

The program starts itself again with a hidden command, passes the bytes on stdin, and reads a structured reply. The child counts its own allocations and ends above 768 MiB, with a code of its own: a process that aborts would leave a crash report in macOS and Windows for every document that is refused. The parent stops it after 45 seconds.

## Consequences

- A hostile file ends one step, and the workspace stays as it was.
- The counting allocator, with the call that ends the process, is the only `unsafe` of the project.
- The child is a limit on resources. It is not a sandbox: a parser that runs foreign code would have the rights of the user. The parsers are in Rust, which makes this unlikely.
- Each document costs a few milliseconds more.
