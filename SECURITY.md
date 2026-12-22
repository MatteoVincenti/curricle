# Security

## Report a vulnerability

Use [Report a vulnerability](https://github.com/MatteoVincenti/curricle/security/advisories/new) in the Security tab. Only the maintainer reads it. Do not open a public issue, and do not include real career documents.

Say which version you use (`curricle --version`), what an attacker can do, and the steps with invented data. The project has one maintainer and cannot promise a response time.

## Supported versions

Only the latest release receives security fixes. A fix is published as a new version, with an advisory when users must act.

## In scope

A way to make the engine:

- print a claim that has no approved evidence, without an error;
- run something that it read in a document, a page or an answer;
- read or write outside the workspace, the package and its own installed files;
- reach an address of the local network;
- hang the computer or fill its memory with a document;
- put text that nobody approved into the PDF or the DOCX;
- show a masked contact to the agent.

## Out of scope

- A program that can already write to the workspace.
- An agent that lies about what the person said. [The protocol](docs/task-protocol.md) explains the limit and the strict mode.
- An agent persuaded by a document to use its own tools outside Curricle.
- A writing rule that misses a phrase. That is a bug report.

The whole analysis is in [docs/threat-model.md](docs/threat-model.md).

## How the repository is protected

- `main` accepts contributions only through a pull request with passing checks. Nobody can delete the branch or rewrite its history.
- Version tags cannot be moved or deleted, and published releases are immutable.
- Workflows start without permissions and use only actions of GitHub, pinned to a full commit.
- Dependency updates wait 14 days after their release; security fixes do not wait. `deny.toml` lists every accepted advisory with its reason.
- Secret scanning blocks a push that contains a known credential.
