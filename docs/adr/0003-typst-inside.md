# 3. Typst inside the program, our own DOCX

Status: accepted, 2026-12-22

## Context

A browser gives good pages and weighs hundreds of megabytes. LaTeX needs an installation. Drawing a PDF by hand means writing line breaking and tagging. Typst 0.15 is a Rust library that writes tagged PDF/A-2a and PDF/UA-1. For DOCX, the known crate brings a version of `zip` with security advisories.

## Decision

Typst is linked into the program, with two embedded font families and no access to files, packages, network or clock. The DOCX is written by us: a few hundred lines for the few constructs that a resume needs.

## Consequences

- One file to install, the same bytes for the same input.
- About 300 dependencies, a long first build and a program of about 54 MB, 23 MB compressed. Seven advisories about unmaintained or old crates are accepted in `deny.toml` with their reason: they read only our own data.
- Only `curricle-render` depends on Typst, so the rest builds and tests quickly.
- The DOCX is checked by our reader and by the text tools of macOS, not by Word itself.
