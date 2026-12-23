# Releasing

For the maintainer. An agent prepares a version with the skill `release` and stops before step 3.

1. **Prepare.** Version in `Cargo.toml`, section in `CHANGELOG.md`, `cargo xtask check`, `cargo xtask eval`, `cargo xtask release-check`, `cargo deny check`. One pull request.
2. **Simulate.** Run the workflow "Release" on `main` with `publish` off. It builds the five programs on their own systems, sends each through the whole scenario, installs from the archives and from the npm packages, and publishes nothing. Read the log.
3. **Tag.** `git tag -a v0.1.0 -m "v0.1.0"` on the merged commit, then `git push origin v0.1.0`. A version tag cannot be moved or deleted.
4. **Publish on GitHub.** Run "Release" on the tag with `publish` on, and approve the environment `release`. The job checks the tag, writes attestations and publishes. A published release cannot change: a mistake needs a new version.
5. **crates.io.** `cargo publish --workspace --exclude xtask` publishes the five crates in order.
6. **npm.** Download the artifacts `npm-*` of the same run. Publish the five platform packages first, then `curricle`: `npm publish FILE.tgz --access public`. After the first time, set this repository as trusted publisher of each package, so that no token is needed.
7. **Check.** On a computer without the repository: `cargo install curricle`, `npm install -g curricle`, `gh attestation verify FILE --repo MatteoVincenti/curricle`. Then change the installation in `README.md`, `docs/user-guide.md` and the two copies of the skill (`crates/curricle/assets/skill/SKILL.md`, `plugin/skills/curricle-resume/SKILL.md`).

## What a release contains

| File | Content |
|---|---|
| `curricle-VERSION-TARGET.tar.gz` or `.zip` | program, licences, notices of every library, completions |
| `curricle-VERSION.cdx.json` | bill of materials, CycloneDX 1.6 |
| `SHA256SUMS` | checksums, also the subject of the attestation |

The npm packages have no install script and download nothing. The program for macOS is not notarised and the one for Windows is not signed.

## Settings that the workflow needs

An environment named `release` with the maintainer as required reviewer and only tags `v*` allowed. No secrets.
