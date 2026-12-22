# Reference architecture and agent harnesses

How comparable tools ship a native engine with a skill, and what each AI harness can load, ask and run.

The claims come from [`sources.json`](sources.json), read on 2026-12-22. "Snippet" marks a claim taken from a search result whose page was not opened.

## Claims

### `imp-engine-distribution`

Impeccable (Apache-2.0) ships one Rust binary for 5 targets (darwin arm64/x64, linux arm64/x64 musl, windows x64) as GitHub Release assets engine-vX with .sha256 sidecars, republished as npm optionalDependencies @impeccable/cli-<os>-<arch> behind a Node shim. Skill folders carry only sh/cmd launchers plus VERSION and engine-checksums.txt; binaries are never tracked.

- Source: [pbakaus/impeccable release-engine.yml, cli/bin/cli.js, CLAUDE.md](https://github.com/pbakaus/impeccable/blob/main/.github/workflows/release-engine.yml), published 2026-12-22 (last push)
- Evidence: source-code, confidence high
- Limits: ENGINE_VERSION 0.1.55 at read time; windows-arm64 runs the x64 binary
- Decision: Copy the shape: GitHub Releases as origin, checksum manifest committed inside the skill, launcher in the skill, optional npm platform packages later.

### `imp-launcher-resolution`

The sh launcher resolves in order: $IMPECCABLE_BIN (hard fail if not executable), sibling scripts/bin/<os>-<arch>/, ~/.impeccable/bin/impeccable, version cache ~/.impeccable/bin/<VERSION>/, PATH, then download. Candidates are probed with an `engine-probe` handshake for identity and version; downloads are verified against the manifest shipped in the skill, not a sidecar fetched with the binary, with a .verified stamp to avoid rehashing on every hook run.

- Source: [skill/scripts/impeccable header; CLAUDE.md](https://github.com/pbakaus/impeccable/blob/main/skill/scripts/impeccable), published 2026-12-22
- Evidence: source-code, confidence high
- Limits: The launcher is large (about 30 KB with OpenAI-plugin special cases)
- Decision: Implement engine-probe, pinned version, fail-closed checksum and env override; leave out marketplace-specific branches.

### `imp-skill-generation`

One source skill/SKILL.src.md plus reference/*.md is compiled by a Bun build into about 20 provider folders using a provider table (config dir, allowed frontmatter fields, placeholders such as {{scripts_path}} and {{ask_instruction}}, XML-like provider blocks, hook and agent formats). Generated folders are committed to main only by release PRs.

- Source: [scripts/lib/transformers/providers.js, factory.js, utils.js, AGENTS.md](https://github.com/pbakaus/impeccable/blob/main/scripts/lib/transformers/providers.js), published 2026-12-22
- Evidence: source-code, confidence high
- Limits: Committed copies hold the last released skill, not current source, and inflate the tree (6019 entries)
- Decision: Borrow the single source and small transform table, but emit only 2 to 3 targets and do not commit generated copies beyond what installers need.

### `imp-contract-oracle`

Verb behaviour is specified in docs/CLI-CONTRACT.md (args, env, stdout/stderr bytes, exit codes, files, network) and pinned by golden replay tests in tests/oracle (cases, golden, reviewed DELTAS.md). Detector rules are a static registry in Rust (id, category, severity, scopes, name, description, skill section) with downstream rule packs; each new rule needs a fixture with at least four flag and five false-positive shapes before implementation.

- Source: [docs/CLI-CONTRACT.md, tests/oracle, crates/foundation/src/registry.rs, AGENTS.md](https://github.com/pbakaus/impeccable/blob/main/docs/CLI-CONTRACT.md), published 2026-12-22
- Evidence: source-code, confidence high
- Limits: Contract is prose inherited from a JS port and very long
- Decision: Declare lint rules as data in one registry per language with should-flag/should-pass fixtures; golden-test JSON output; keep the contract as versioned JSON Schemas rather than prose.

### `imp-version-sync`

Components are versioned independently (skill-v, cli-v, ext-v, engine-v tags). ENGINE_VERSION must equal the Cargo workspace version, Cargo.lock, skill/scripts/VERSION and the npm optionalDependencies pins; release.mjs and the workflow refuse mismatches; a validator checks skill/plugin manifest versions against .claude-plugin/plugin.json.

- Source: [scripts/release.mjs, scripts/lib/validate-plugin-versions.js, release-engine.yml](https://github.com/pbakaus/impeccable/blob/main/scripts/release.mjs), published 2026-12-22
- Evidence: source-code, confidence high
- Limits: Four release trains are more than a new project needs
- Decision: Use one version for binary, skill and plugin until there is a reason to split; enforce with a CI check.

### `agentskills-frontmatter`

SKILL.md frontmatter: name (required, 1-64, lowercase alphanumerics and hyphens, no leading/trailing/double hyphen, must match directory), description (required, 1-1024), license, compatibility (1-500), metadata (string map), allowed-tools (space-separated, experimental). Progressive disclosure: about 100 tokens of metadata, body under 5000 tokens and 500 lines, references one level deep in scripts/, references/, assets/.

- Source: [Agent Skills specification](https://agentskills.io/specification), published unknown
- Evidence: standard, confidence high
- Limits: Harnesses add their own fields and limits
- Decision: Use only the six spec fields in the portable source.

### `agentskills-validator`

The validator is `skills-ref validate <dir>` (Python); it rejects any frontmatter key outside the six and enforces name and directory match. Its README says it is for demonstration only, not production.

- Source: [agentskills/agentskills skills-ref](https://github.com/agentskills/agentskills/tree/main/skills-ref), published unknown (repo pushed 2026-11-04)
- Evidence: source-code, confidence high
- Limits: Demonstration library
- Decision: Re-implement the few checks in our own xtask; optionally run skills-ref as a non-blocking CI cross-check.

### `vercel-skills-cli`

skills 1.12.2 (MIT, Node >=22.20) discovers SKILL.md in the repo root, skills/ (up to 3 levels), several dot-dirs including .agents/skills and .claude/skills, paths declared in .claude-plugin manifests and skills.sh.json, with a recursive fallback. It installs by symlink by default (--copy available); flags include -g, -a, -s, -l, --all, -y, --exclude, --rename.

- Source: [vercel-labs/skills docs](https://github.com/vercel-labs/skills/blob/main/docs/commands.md), published 2026-12-22
- Evidence: source-code, confidence high
- Limits: Copies only skill folders: no binary, hooks or subagents. Telemetry on by default (DISABLE_TELEMETRY/DO_NOT_TRACK)
- Decision: Put the canonical skill at skills/<name>/ with a self-bootstrapping launcher inside it; document `npx skills add owner/repo` as secondary to `<cli> install`.

### `claude-skills-plugins`

Claude Code loads skills from .claude/skills (project), ~/.claude/skills and plugin skills/; .agents/skills is not mentioned in the skills page. description plus when_to_use truncate at 1,536 chars; the listing budget is 1% of context; after compaction 5,000 tokens per skill and 25,000 total are re-attached. Custom commands are merged into skills. Plugins use .claude-plugin/plugin.json (skills, agents, hooks/hooks.json, .mcp.json, bin/ on PATH) and .claude-plugin/marketplace.json (name, owner, plugins[] with name and source).

- Source: [Claude Code docs: skills, plugin manifest, marketplace reference](https://code.claude.com/docs/en/skills), published unknown (references v2.1.335+)
- Evidence: official-doc, confidence high
- Limits: claude.ai and Cowork refuse plugins with a top-level bin/
- Decision: Ship a marketplace.json plus plugin; keep the launcher under the skill's scripts/ rather than plugin bin/.

### `claude-subagents-questions`

Claude Code subagents are Markdown with YAML in .claude/agents or ~/.claude/agents (name, description required; tools, disallowedTools, model, effort, maxTurns, permissionMode, skills, hooks, memory, isolation and others). Plugin subagents ignore hooks, mcpServers, permissionMode. AskUserQuestion takes 1-4 questions with 2-4 options, header up to 12 chars, and is unavailable to subagents.

- Source: [Claude Code docs: sub-agents, agent-sdk/user-input](https://code.claude.com/docs/en/sub-agents), published unknown
- Evidence: official-doc, confidence high
- Limits: Other harnesses differ
- Decision: Ask the user only from the main skill thread; subagents return open questions as structured data.

### `claude-headless`

`claude -p --output-format json --json-schema '<schema>'` returns the object in structured_output, which is absent if the run yields no valid output. --bare skips hooks, skills, subagents, MCP and CLAUDE.md and is announced as the future -p default.

- Source: [Claude Code headless docs](https://code.claude.com/docs/en/headless), published unknown
- Evidence: official-doc, confidence high
- Limits: Without --bare, -p runs project hooks and MCP servers even in untrusted folders
- Decision: Use headless only in evals; check for structured_output; with --bare pass skill content explicitly.

### `claude-hooks`

Command hooks block with exit 2 (stderr goes to Claude); exit 1 is non-blocking. Hook additionalContext/stdout strings are capped at 10,000 chars. PostToolUse matching Edit|Write does not fire for files changed by Bash. Handlers support `if` permission filters and exec form via args.

- Source: [Claude Code hooks reference](https://code.claude.com/docs/en/hooks), published unknown
- Evidence: official-doc, confidence high
- Limits: Event set and fields change often
- Decision: PostToolUse runs rustfmt silently; a Stop hook runs clippy/tests and exits 2 with a truncated failure list.

### `claude-context-files`

Target under 200 lines per CLAUDE.md; imports do not reduce context cost. .claude/rules/*.md with `paths` frontmatter load only when matching files are read or edited. AGENTS.md is read directly (v2.1.277+) only when no CLAUDE.md or CLAUDE.local.md exists; otherwise import it with @AGENTS.md.

- Source: [Claude Code memory docs](https://code.claude.com/docs/en/memory), published unknown
- Evidence: official-doc, confidence high
- Limits: Path rules do not load on sed-style edits
- Decision: Root AGENTS.md as source, CLAUDE.md containing @AGENTS.md plus few Claude-only lines, path rules per crate area.

### `claude-workflows`

Dynamic workflows are JS files in .claude/workflows (or ~/.claude/workflows) starting with a literal `export const meta = {name, description}` and using agent()/pipeline()/parallel(); no filesystem or module access, 16 concurrent agents by default, 1,000 agent calls per run. From 2027-02-16 agent schemas over 4,096 chars fail in auto mode.

- Source: [Claude Code workflows docs](https://code.claude.com/docs/en/workflows), published unknown
- Evidence: official-doc, confidence high
- Limits: Claude Code specific
- Decision: Add workflows only for repeated fan-out jobs such as rule-fixture review; never make the product depend on them.

### `codex-skills`

Codex reads .agents/skills from CWD up to repo root, ~/.agents/skills and /etc/codex/skills. Since Codex CLI 0.176.0 the initial skill list omits descriptions by default (features.omit_skill_descriptions), so implicit activation relies on the name. Optional agents/openai.yaml sets UI metadata, allow_implicit_invocation and tool dependencies.

- Source: [Build skills (OpenAI docs)](https://learn.chatgpt.com/docs/build-skills), published unknown (latest release rust-v0.179.0, 2026-12-17)
- Evidence: official-doc, confidence high
- Limits: Default may change
- Decision: Choose a skill name that states the task (for example resume-career), and tell users to invoke it with $name.

### `codex-agents-hooks-exec`

Codex reads AGENTS.md/AGENTS.override.md with a 32 KiB default cap; custom agents are TOML in .codex/agents or ~/.codex/agents (name, description, developer_instructions required); hooks live in .codex/hooks.json or config.toml, are on by default and need trust per definition hash; `codex exec --output-schema file -o out.json` gives structured output, read-only sandbox by default, and requires a Git repo unless --skip-git-repo-check.

- Source: [OpenAI docs: AGENTS.md, subagents, hooks, non-interactive mode](https://learn.chatgpt.com/docs/non-interactive-mode), published unknown
- Evidence: official-doc, confidence high
- Limits: Delegation generally needs an explicit request
- Decision: Do not require subagents or hooks on Codex; keep AGENTS.md well under 32 KiB.

### `codex-questions`

Codex has a request_user_input tool (1-3 questions, 2-3 options each) whose availability depends on mode; default-mode instructions tell the model to prefer assumptions and to ask required questions as plain text.

- Source: [openai/codex request_user_input_spec.rs and default.md](https://github.com/openai/codex/blob/main/codex-rs/collaboration-mode-templates/templates/default.md), published 2026-12
- Evidence: source-code, confidence medium
- Limits: Read from main branch, not a release tag; public docs pages searched did not mention the tool
- Decision: Write the interview as harness-neutral: use a question tool if present, else one plain question; CLI records unanswered items.

### `agent-plugins-standard`

Agent Plugins is a vendor-neutral package format (current 1.1.0): root plugin.json with $schema and name, skills/*/SKILL.md, mcp.json, hooks.json in 1.1.0. OpenAI, VS Code/Copilot CLI and Cursor/Grok document support (several cite 1.0.0).

- Source: [agentplugins/agent-plugins-spec](https://github.com/agentplugins/agent-plugins-spec/blob/main/spec/1.1.0.md), published unknown (repo pushed 2026-12-16)
- Evidence: standard, confidence medium
- Limits: Client support for 1.1.0 hooks varies; custom agents and commands are not portable; repo licence is reported as NOASSERTION; Claude Code support not found
- Decision: Ship root plugin.json (1.0.0 schema for widest support) plus .claude-plugin/; keep hooks client-specific.

### `gemini-cli-status`

Gemini CLI is now for Gemini Code Assist Standard/Enterprise, Code Assist for GitHub and paid API/Vertex keys; free and Google AI Pro/Ultra users moved to Antigravity CLI on 2026-06-18, and the README says it is not tuned for Gemini 4+.

- Source: [google-gemini/gemini-cli README](https://github.com/google-gemini/gemini-cli/blob/main/README.md), published unknown (v0.74.1 released 2026-12-17)
- Evidence: official-doc, confidence high
- Limits: Enterprise usage still exists
- Decision: Replace Gemini CLI with Antigravity as the first-class Google target; keep Gemini covered through .agents/skills only.

### `antigravity-surface`

Antigravity uses .agents/skills (workspace), ~/.gemini/config/skills and ~/.agents/skills (global); agents in .agents/agents and ~/.gemini/config/agents; hooks in .agents/hooks.json; plugins with plugin.json in .agents/plugins; `agy -p --output-format json --json-schema` returns structured_output.

- Source: [Antigravity docs](https://antigravity.google/docs/skills), published unknown
- Evidence: official-doc, confidence high
- Limits: Plugin docs show an Antigravity-specific $schema; skill bodies truncated at 24,000 bytes when preloaded
- Decision: Keep SKILL.md under 24,000 bytes so it fits every harness.

### `cursor-renamed-grok-build`

Cursor was renamed Grok Build on 2026-11-30. The desktop Agents Window reads .agents/skills and .cursor/skills (plus .claude/.codex compatibility); the Grok Build terminal UI documents ./.grok/skills, ~/.grok/skills, plugins and configured paths, and the Agents Window page says ~/.agents/skills is the one directory both read.

- Source: [grok.com news and docs.grok.com skills pages](https://docs.grok.com/build/agents-window/skills), published 2026-11-30 (announcement); docs unknown
- Evidence: official-doc, confidence medium
- Limits: Two surfaces with conflicting-looking path lists; TUI project-level .agents support unverified
- Decision: Call the target Grok Build (formerly Cursor); test both surfaces before claiming support.

### `copilot-surface`

Copilot (CLI and cloud) loads project skills from .github/skills, .claude/skills or .agents/skills and personal ones from ~/.copilot/skills or ~/.agents/skills; custom agents from .github/agents, ~/.copilot/agents and .claude/agents (30,000-char prompt); hooks from .github/hooks/*.json; CLI has ask_user, --no-ask-user and --output-format json, with no schema flag found.

- Source: [GitHub Docs: about agent skills, custom agents, hooks, CLI reference](https://docs.github.com/en/copilot/concepts/agents/about-agent-skills), published unknown (CLI v1.0.129, 2026-12-18)
- Evidence: official-doc, confidence high
- Limits: VS Code behaviour depends on the selected harness
- Decision: .agents/skills is enough for Copilot; no Copilot-specific skill copy.

### `opencode-v2`

OpenCode v2 reads skills from .opencode/skills, .claude/skills, .agents/skills and global equivalents; skill ID comes from the path; agents in .opencode/agents (mode primary/subagent/all), commands in .opencode/commands, a `question` tool, `opencode run --format json`; no schema-constrained output flag was found.

- Source: [anomalyco/opencode docs source](https://opencode.ai/docs/skills/), published unknown (v2.6.7, 2026-12-22)
- Evidence: official-doc, confidence high
- Limits: V1 agent frontmatter is deprecated
- Decision: No OpenCode-specific copy needed for the skill.

### `mcp-versions`

The current MCP specification is 2026-07-28. The official Rust SDK rmcp is at 3.17.0 (released 2026-12-22), Apache-2.0, MSRV 1.88, edition 2024, implementing 2026-07-28 and compatible with 2025-11-25.

- Source: [modelcontextprotocol releases, rust-sdk README, crates.io](https://github.com/modelcontextprotocol/rust-sdk), published 2026-12-22
- Evidence: registry-api, confidence high
- Limits: rmcp 3.x had breaking changes and releases often
- Decision: Defer MCP; keep core logic in a library crate and add a stdio server behind a cargo feature pinned to rmcp 3.x.

## Working notes

Condensed from the research pass of 2026-12-22. They informed the design; the code and the other documents are authoritative.

### 1. Impeccable internals (read from main, 2026-12-22)

Layout: `crates/` (cli, common, context, hook, live, skills, detect, html, browser, foundation, core, wasm, bundle, mcp, agents, xtask ...), `skill/` (SKILL.src.md, reference/, scripts/, agents/), `scripts/` (build.js, lib/transformers/, release*.mjs), `cli/` (npm shim + platform-packages templates), `tests/` (oracle/, fixtures/antipatterns/), `plugin/`, `.claude-plugin/`, committed harness dirs. Licence Apache-2.0 (NOTICE.md carries third-party attribution).

Cargo: `[workspace.package] version=0.1.55, edition 2021, publish=false`; release profile `lto="fat", codegen-units=1, strip=true, panic="abort"`; a `ci` profile without LTO.

Release workflow (tag `engine-v*`): matrix macos-15 (both Apple targets), Linux `*-unknown-linux-musl` (arm64 via cross), windows-x64-msvc; checks tag == ENGINE_VERSION == Cargo version; smoke `engine-probe` must print `impeccable-engine <ver>`; Windows Authenticode via Azure OIDC in a separate job that does not check out code; actions pinned by SHA; `gh release create` uploads all assets then publishes. Assets `impeccable-<os>-<arch>[.exe]` + `.sha256`.
Checksum manifest `skill/scripts/engine-checksums.txt`: `<version> <asset> <sha256>` per line, written after release by `check-engine-release.mjs --record`.
npm: `bin: cli/bin/cli.js`; optionalDependencies pin exact engine version; each platform package has `os`, `cpu`, `bin/`. Shim order: IMPECCABLE_BIN, platform package (seeds cache), `~/.impeccable/bin/<v>/`, download (fail closed without digest; tmp + rename). `--version` answered by shim. `IMPECCABLE_SHIM_DEPTH` prevents recursion.
Launcher exports `IMPECCABLE_SKILL_DIR` and `IMPECCABLE_SELF` so the binary finds reference files and prints commands that work in this install. `.cmd` twin for Windows.
Skill bundle: `dist/universal.zip` + `universal.zip.sig.json` (Ed25519 over digest, length, version, name, key id; public keys compiled into the binary).

Command contract: the skill runs `{{scripts_path}}/impeccable <verb>`. Step 1 is `context`, which prints directive lines the skill keys on (feature flags and mode rules are delivered as engine output because a printed line is followed more reliably than an extra file read, per their CLAUDE.md). `detect` exit 0 clean, 2 findings, 1 error; outputs `--json`, `--sarif`, `--github`, `--gitlab`; `--list-rules`; inline ignore comments with `--report-unused-ignores`; project config `.impeccable/config.json`. `doctor` findings shape `{id, artifact, path, severity, summary, fix}`, severity auto|mention|route.
Rules: `Antipattern { id, category, scopes, severity, name, description, skill_section, skill_guideline }` static slice; `RulePack` trait; `<!-- rule:id -->` markers on skill lines, stripped at build, for eval traceability.
Token budget: `scripts/token-budget.json` caps bytes per LLM-facing file (SKILL.src.md 7700).
Skill: description written "Use when ... Not for ..."; a shorter `claude-code-description` for Claude's listing budget; `allowed-tools` omitted for Claude Code (their comment: blocks activation in non-interactive sessions, issue #736; not independently verified). Body: Setup, command routing table linking `reference/<cmd>.md`, "launcher unavailable" fallback, quoting rules for shell args.
Agents: canonical `skill/agents/*.md` emitted as Claude .md, Codex .toml, Copilot .agent.md, Cursor .md, plus `reference/degraded/*.md` to run the role inline where there are no subagents. Worth borrowing.
Plugin: `.claude-plugin/marketplace.json` has `plugins[0].source: "./plugin"`; `plugin/.claude-plugin/plugin.json` `skills: "./skills/"`; `plugin/hooks/hooks.json` SessionStart/PostToolUse(Edit|Write)/Stop using `${CLAUDE_PLUGIN_ROOT}`, timeouts 5/5/30 s. README warns hooks run outside model approval and can download the engine.
Observed drift: committed `.codex/hooks.json` points at `.codex/skills/impeccable/...` while docs/HARNESSES.md says `.agents/skills`; HARNESSES.md (verified 2026-04 to 2026-12) still says Codex hooks are flagged and off on Windows, which current Codex docs contradict.

### 2. Capability matrix (P = project, G = global)

| Harness | Skills P / G | Reads .agents/skills | Subagents P / G | Hooks P / G | Plugin | Ask-user tool | Headless schema |
|---|---|---|---|---|---|---|---|
| Claude Code | `.claude/skills` / `~/.claude/skills` | not documented | `.claude/agents/*.md` / `~/.claude/agents` | `.claude/settings.json` / `~/.claude/settings.json` | `.claude-plugin/plugin.json` + marketplace.json | AskUserQuestion | `-p --output-format json --json-schema` |
| Codex CLI | `.agents/skills` / `~/.agents/skills` | yes (primary) | `.codex/agents/*.toml` / `~/.codex/agents` | `.codex/hooks.json` / `~/.codex/hooks.json` | root plugin.json or `.codex-plugin/`; marketplace `.agents/plugins/marketplace.json` | request_user_input (mode-dependent) | `exec --output-schema f -o f` |
| Antigravity | `.agents/skills` / `~/.gemini/config/skills`, `~/.agents/skills` | yes | `.agents/agents` / `~/.gemini/config/agents` | `.agents/hooks.json` / `~/.gemini/config/hooks.json` | plugin.json in `.agents/plugins` / `~/.gemini/config/plugins`; `agy plugin install` | not checked | `agy -p --json-schema` |
| Gemini CLI | `.gemini/skills` or `.agents/skills` / `~/.gemini/skills` or `~/.agents/skills` | yes (.agents wins) | `.gemini/agents/*.md` / `~/.gemini/agents` | `.gemini/settings.json` / `~/.gemini/settings.json` | extension `gemini-extension.json` (skills/, agents/, commands/*.toml, hooks/hooks.json) | ask_user (1-4 q, 2-4 opts) | `-p --output-format json` only |
| Copilot CLI | `.github/skills`, `.claude/skills`, `.agents/skills` / `~/.copilot/skills`, `~/.agents/skills` | yes | `.github/agents/*.agent.md` / `~/.copilot/agents` | `.github/hooks/*.json` / `~/.copilot/hooks` | plugin.json; marketplace in `.github/plugin/` or `.claude-plugin/` | ask_user | none found |
| VS Code | depends on harness: Copilot `.github/skills`; Claude `.claude/skills`; Codex `.agents/skills`; Local reads all three | partly | `.github/agents`, `.claude/agents` | `.github/hooks/*.json` | Agent Plugins, Copilot, Claude formats | #vscode/askQuestions | n/a |
| Grok Build (ex Cursor) window | `.agents/skills`, `.cursor/skills` (+.claude, .codex) / `~/.agents/skills`, `~/.cursor/skills` | yes | `.cursor/agents`, `.claude/agents` / `~/.cursor/agents`, `~/.claude/agents` | `.cursor/hooks.json` / `~/.cursor/hooks.json` | root plugin.json or `.cursor-plugin/` | not verified | n/a |
| Grok Build TUI | `.grok/skills` / `~/.grok/skills`, `~/.agents/skills` | global yes; project unverified | not checked | `.grok/hooks/*.json` | `grok plugin` | not verified | `grok -p --output-format json`, no schema documented |
| OpenCode v2 | `.opencode/skills`, `.claude/skills`, `.agents/skills` / `~/.config/opencode/skills`, `~/.claude/skills`, `~/.agents/skills` | yes | `.opencode/agents/*.md` / `~/.config/opencode/agents` | JS plugins `.opencode/plugins` | same | question | `run --format json`, no schema found |

Rules/instructions: Claude `.claude/rules/*.md` (`paths`); Codex AGENTS.md (32 KiB); Grok window `.cursor/rules/*.mdc` (description, globs, alwaysApply); Gemini GEMINI.md, configurable `context.fileName` incl. AGENTS.md; Antigravity GEMINI.md + AGENTS.md; OpenCode AGENTS.md.
Commands: Claude `.claude/commands` (= skills); Gemini `.gemini/commands/*.toml` (`prompt`, `description`, `{{args}}`); OpenCode `.opencode/commands/*.md`; Codex custom prompts deprecated in favour of skills.

Doc URLs: code.claude.com/docs/en/{skills,sub-agents,hooks,headless,plugins/manifest-reference,plugins/marketplace-reference,memory,workflows}; learn.chatgpt.com/docs/{build-skills,agent-configuration/subagents,agent-configuration/agents-md,hooks,non-interactive-mode}; developers.openai.com/plugins/build/plugins; antigravity.google/docs/{skills,subagents,hooks,plugins,build-plugins,cli/headless,cli/gcli-migration}; github.com/google-gemini/gemini-cli/tree/main/docs/{cli/skills.md,core/subagents.md,hooks/index.md,extensions/reference.md,cli/custom-commands.md,tools/ask-user.md}; docs.github.com/en/copilot/reference/{custom-agents-configuration,hooks-reference,copilot-cli-reference/cli-plugin-reference,copilot-cli-reference/cli-command-reference}; github.com/microsoft/vscode-docs/tree/main/docs/agents/reference (DateApproved 12/15/2026); docs.grok.com/build/{agents-window/skills,agents-window/subagents,agents-window/hooks,agents-window/reference/plugins,features/skills-plugins-marketplaces,cli/headless-scripting}; opencode.ai/docs/{skills,agents}.

Hook exit semantics differ: Claude exit 2 blocks; Copilot exit 2 is a warning except preToolUse/permissionRequest; Grok window exit 2 denies, others fail open; Gemini uses BeforeTool/AfterTool and ms timeouts (default 60000), Codex seconds (default 600). Do not share one hook manifest.

### 3. npx skills
Agents sharing project `.agents/skills`: amp, antigravity, antigravity-cli, codex, cursor, gemini-cli, github-copilot, opencode, warp, zed and many others. Claude Code -> `.claude/skills` / `~/.claude/skills`. Lockfile `skills-lock.json` v2 with `computedHash` per skill. `metadata.internal: true` hides a skill (use for repo-development skills so they are not offered to end users, important because discovery scans `.claude/skills` and `.agents/skills`).

### 6. Token-efficient repo harness
- AGENTS.md + `CLAUDE.md` = `@AGENTS.md`. Put only what the agent cannot infer: commands, crate map, invariants (core never calls an LLM).
- `.claude/rules/lint-rules.md` with `paths: ["crates/lint/**","fixtures/lint/**"]`.
- Scripts: print one summary line, full log to a file under target/ (impeccable's test-rust-changed pattern). Claude inlines about 30,000 chars of Bash output by default (`bashOutputMaxChars`, up to 128,000); hook text capped at 10,000.
- Commands: `cargo fmt --all -- --check`; `cargo clippy --workspace --all-targets --message-format=short -q -- -D warnings`; `cargo nextest run --status-level fail --final-status-level fail --failure-output final` (cargo-nextest 0.9.154; status levels none,fail,retry,slow,pass,skip,all confirmed; verify exact flag values at implementation).
- Keep the Stop hook fast; guard against loops with `stop_hook_active` (from prior knowledge, confirm in hooks reference).
- Project skills with `disable-model-invocation: true` for release procedures; subagents with restricted `tools` for read-only review; `context: fork` for noisy skills.
- Delete per-worktree target dirs: impeccable reports 10-25 GB each.

### MCP
rmcp 3.17.0: features include server (default), macros, transport-io (stdio), elicitation, skills-fs, skill-digest; `cargo add rmcp --features server`.
