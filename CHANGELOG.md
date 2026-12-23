# Changelog

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow [Semantic Versioning](https://semver.org/). The contract is `docs/cli-contract.md`, with the task protocol and the format of `.career/`.

## [Unreleased]

## [0.1.0] - not published

### Added

- Engine that guides an AI agent one step at a time: documents, facts, voice, posting, interview, text, reviews, files.
- Every fact is tied to a quote of its source, every approval to the hash of what was approved.
- Readers for Markdown, text, HTML, PDF, DOCX, JSON, YAML, TOML, CSV and web pages, in a child process with limits.
- Writing rules for English and Italian, voice guide from answers or samples.
- Three templates for PDF (PDF/A-2a, PDF/UA-1) and DOCX, read back before approval.
- Skill for Claude Code and Codex, with an installer that removes only its own files.
