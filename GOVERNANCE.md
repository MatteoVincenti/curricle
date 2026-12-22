# Governance

Curricle has one maintainer, [@MatteoVincenti](https://github.com/MatteoVincenti), who decides on changes and releases. This page says how, so that nobody has to guess.

- **Decisions.** Discussed in issues and pull requests. The ones that are hard to reverse are recorded in `docs/adr/` with their reason. An objection with a test, a source or a concrete case weighs more than a preference.
- **What does not change with a majority.** The engine calls no model and sends no data. A sentence needs an approved fact. No promise about interviews, filters or detectors. A change to one of these needs a new decision record and a new major version.
- **Releases.** Made by the maintainer from a green `main`, by the steps in `docs/releasing.md`.
- **New maintainers.** Someone who has sent good changes for some time and reviewed those of others can be invited. This page and `CODEOWNERS` will name them.
- **If the maintainer disappears.** The licences allow anyone to continue the project under another name.
