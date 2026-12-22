## What changes and why

<!-- Name the problem first. Link its issue with "Fixes #123" if there is one. -->

## How it was checked

<!-- The commands you ran and what they printed. For a bug: the test that failed before the change. For a template: which pages you looked at. -->

## Checklist

- [ ] Each commit subject follows `type(scope): subject`
- [ ] `cargo xtask check` passes
- [ ] A change of behaviour has a test, and a line under "Unreleased" in `CHANGELOG.md`
- [ ] A new guarantee has a test that fails when the guarantee is removed
- [ ] Documents, skill and help text still describe what the program does
- [ ] Every person, address and document in the change is invented
- [ ] A new dependency is explained above
