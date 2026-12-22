# 9. Our own workflows for releases

Status: accepted, 2026-12-22

## Context

Release tools generate workflows with installers that are piped into a shell, and use actions of several authors. This repository allows only actions of GitHub, pinned to a commit.

## Decision

A hand written workflow builds five archives on runners of their own system, installs and tries each one, writes checksums, an SBOM and attestations, and prepares npm packages that contain the program and no install script. Publishing is a separate job that waits for the maintainer.

## Consequences

- Every line can be read and explained.
- We maintain it ourselves.
- macOS programs are not notarised and Windows programs are not signed: the system may warn. `docs/user-guide.md` will say so when archives are published.
