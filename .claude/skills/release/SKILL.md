---
name: release
description: Prepare a version of Curricle. Publishing stays with the maintainer.
metadata:
  internal: true
disable-model-invocation: true
---

1. `git status` is clean and `main` is green.
2. Version in `Cargo.toml` (`workspace.package` and the four pinned crates), then `cargo update --workspace`.
3. `CHANGELOG.md`: move the entries of "Unreleased" under `## [VERSION] - DATE`. The workflow refuses to publish without the date. Write what changes for a person, with the migrations.
4. `cargo xtask generate`, `cargo xtask eval`, `cargo xtask check`, `cargo xtask release-check`, `cargo deny check`.
5. Pull request `chore(release): VERSION`. After the merge, run the workflow "Release" by hand with `publish` off: it builds, installs and tests every archive, and publishes nothing.
6. Stop here. Tell the maintainer that the version is ready, with the link to the run. The tag and the publication are theirs: `docs/releasing.md`.
