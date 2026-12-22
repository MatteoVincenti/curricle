# 7. Ranges, not a score

Status: accepted, 2026-12-22

## Context

Tools show one number, often called "ATS score". Producers of recruiting software do not publish such a number, and it invites people to repeat words of the posting. A missing piece of information is also not the same as a missing skill.

## Decision

The engine calculates alignment with published weights and returns a range: open questions count as zero in the low value and as one in the high value. Eight measures stay apart. Compatibility checks are findings with a declared basis: verified, documented by a producer, or our own convention.

## Consequences

- An interview has a visible purpose: it narrows the range.
- Two resumes can be compared requirement by requirement.
- The result is harder to read than one number. The weights are conventions, and `docs/scoring.md` says so.
