# codex-claude-context

Use existing Claude rules, skills and commands in Codex without adding files to the projects you work on. One plugin calls a local Rust binary. It loads matching rules on tool use, advertises a short catalog on session start and loads requested instructions on demand. It leaves `CLAUDE.md` handling to your existing configuration.

This MIT fork builds on [Augustin BENGOLEA's codex-path-rules](https://github.com/bengous/codex-path-rules). The catalog and reload workflow were inspired by [vforge/claude-skills-to-codex](https://github.com/vforge/claude-skills-to-codex). See [LICENSE](LICENSE), [dependency notices](THIRD_PARTY_LICENSES) and the [security review](SECURITY.md).

## Use the plugin

Start in a trusted checkout of this fork with Nix flakes enabled. The build uses the pinned devenv shell. The plugin requires the binary on a trusted PATH inherited by Codex. For a temporary PATH in your current shell, run

```sh
cli/bin/run check
cli/bin/run build
export PATH="$PWD/target/release:$PATH"
codex-claude-context --self-test
```

To enable the plugin in the selected Codex profile, run the following from the same checkout. These two commands change that profile. Review the hooks in Codex before trusting them.

```sh
codex plugin marketplace add "$PWD"
codex plugin add codex-claude-context@claude-context
```

Use the same `CODEX_HOME` and PATH that your Codex client uses. Orca can run with a separate profile and a different PATH from your shell. The plugin reads global Claude files from the user home independently of `CODEX_HOME`. It never populates any user's skill directory. Start Codex in the consumer worktree. Tested with Codex CLI 0.177.4. Older clients may lack plugin hooks or support for `PreToolUse` context ([openai/codex#20692](https://github.com/openai/codex/pull/20692)).

## Discover and use instructions

From the project directory, inspect what Codex can see without changing session state.

```sh
codex-claude-context list
codex-claude-context list --json
codex-claude-context show review
codex-claude-context show team/plan 'add a cache test'
codex-claude-context rules src/app.ts docs/guide.md
```

- Type `claude:team/plan add a cache test` at the start of a normal Codex prompt. The prompt hook inserts the requested body and substitutes literal `$ARGUMENTS` once per occurrence. It appends arguments if there is no placeholder. The binary does no shell evaluation. Quote CLI arguments for your own shell.
- The native skills `codex-claude-context:load` and `codex-claude-context:reload` let Codex read an item or refresh the full list. Individual imported items appear in the session catalog. Generating individual native wrappers under a shared profile would expose project names and paths to other worktrees.
- The catalog includes recursive `.claude/skills/**/SKILL.md` and `.claude/commands/**/*.md`. It searches from the starting directory up to the nearest Git root (including a worktree's `.git` file), then the user home. Outside Git it uses the starting directory and home. Closest scope wins by name, then skills before commands, then sorted paths.
- Front matter supports simple `name`, `description` and `argument-hint` fields including indented description lines. The default name is the relative skill directory or command path without `.md`, using forward slashes. The loader ignores Claude permissions, model settings and hooks. It does not implement general YAML, Claude slash commands or positional expansion.
- Each prompt rechecks metadata and refreshes changed catalogs, including removals. Bodies are read from disk on request. The hook sends about 4.8 KB of catalog metadata and up to 12,000 characters of a requested body. Use `list --json` for the full index and source paths, and `show` for complete text. Treat all project content as untrusted.

## Migration and manual hooks

The old `codex-path-rules` binary name remains available as a compatibility build. Both binaries accept plain stdin JSON with no arguments or the `hook` subcommand. New `CODEX_CLAUDE_CONTEXT_EXTRA_DIRS` and `CODEX_CLAUDE_CONTEXT_CACHE` settings take priority over `CODEX_PATH_RULES_EXTRA_DIRS` and `CODEX_PATH_RULES_CACHE`. The new cache namespace and hashed session IDs start fresh. Switch between sessions to avoid duplicate injections. Existing checkout names can stay unchanged.

Use one wiring method. Remove duplicate manual registrations when switching to the plugin. For manual wiring, put the following in the active profile's `config.toml` (normally `~/.codex/config.toml`). The plugin supplies the same hooks plus the two native skills.


```toml
[features]
hooks = true

[[hooks.PreToolUse]]
matcher = "^(Bash|apply_patch|Edit|Write|MultiEdit)$"

[[hooks.PreToolUse.hooks]]
additionalContextLimit = 18000
type = "command"
command = "codex-claude-context hook"
timeout = 10

# Prompt refresh and explicit claude:NAME requests
[[hooks.UserPromptSubmit]]
[[hooks.UserPromptSubmit.hooks]]
type = "command"
command = "codex-claude-context hook"
additionalContextLimit = 18000
timeout = 10

# Resume refreshes the catalog while retaining injected rules.
[[hooks.SessionStart]]
matcher = "startup|resume|clear|compact"

[[hooks.SessionStart.hooks]]
additionalContextLimit = 18000
type = "command"
command = "codex-claude-context hook"
timeout = 10
statusMessage = "Refreshing Claude catalog"

[[hooks.SessionEnd]]

[[hooks.SessionEnd.hooks]]
type = "command"
command = "codex-claude-context hook"
timeout = 10
statusMessage = "Cleaning path rules state"

# Compaction rewrites the context, so previously injected rules may be gone.
[[hooks.PostCompact]]
matcher = "manual|auto"

[[hooks.PostCompact.hooks]]
type = "command"
command = "codex-claude-context hook"
timeout = 10
statusMessage = "Resetting path rules"
```

Codex requires project-local hooks to be trusted before they run. Use `/hooks` in the Codex CLI when prompted.

Nested project rules are discovered automatically and do not need extra configuration. To load shared rule directories outside the current project, set `CODEX_CLAUDE_CONTEXT_EXTRA_DIRS` in the environment that launches Codex:

```sh
CODEX_CLAUDE_CONTEXT_EXTRA_DIRS="$HOME/.claude/rules" codex
```

`$HOME/.claude/rules` is Claude Code's user-level rules directory. You can use any existing custom directory instead.

Multiple directories use the platform path separator (`:` on macOS/Linux, `;` on Windows). For example, on macOS/Linux:

```sh
CODEX_CLAUDE_CONTEXT_EXTRA_DIRS="$HOME/work/agent-rules:$HOME/.claude/rules" codex
```

On macOS/Linux, you can also pin the variable on the hook command itself:

```toml
[[hooks.PreToolUse.hooks]]
additionalContextLimit = 18000
type = "command"
command = "CODEX_CLAUDE_CONTEXT_EXTRA_DIRS=$HOME/work/agent-rules codex-claude-context"
timeout = 10
```

## Rule Files

Create Markdown files under `.claude/rules/`:

```md
---
paths:
  - "src/**/*.css"
  - "src/**/*.svelte"
---

# Frontend rules

Keep component styles in the matching stylesheet.
```

In a monorepo, a rule at `apps/journal/.claude/rules/svelte.md` uses paths relative to `apps/journal`. For example, `src/**/*.svelte` matches `apps/journal/src/App.svelte` but not `apps/portfolio/src/App.svelte`.

When a matching path is touched, Codex receives:

```xml
<rule>
# Frontend rules

Keep component styles in the matching stylesheet.
</rule>
```

Codex also shows this human-facing message only when the rule is actually injected:

```text
Path rules loaded:
- .claude/rules/frontend.md
```

## Behavior

- Reads Markdown rules recursively under `cwd/.claude/rules/`, then under each nested `.claude/rules/` directory along a touched path. It does not scan unrelated project subtrees. Project rule directory symlinks and symlinked rule files are ignored; explicitly configured shared directory symlinks remain allowed.
- Matches each project rule relative to the directory that contains its `.claude/` directory. A nested rule without `paths:` applies throughout that nested scope, not the whole project.
- Also reads Markdown rules from each directory in `CODEX_CLAUDE_CONTEXT_EXTRA_DIRS`, after project-local rules. Relative extra directories resolve against the hook `cwd`. A shared directory outside the project keeps its globs relative to `cwd`; an extra directory that names a project's own `.claude/rules` keeps that directory's project scope instead. Repeated rule paths and aliases are de-duplicated.
- Supports `paths:` as a scalar, block list, or inline list; globs support `*`, `**`, `?`, and `{a,b}` brace alternation.
- Rules without front matter apply throughout their rule scope. A leading `---` opens front matter and must have a closing fence.
- Reports every successfully injected rule through `systemMessage`. Project rule paths are relative to `cwd`; shared external rule paths stay absolute. Already-injected rules stay silent, and deferred rules are reported only when a later batch injects them.
- Skips malformed rules and empty `paths:` values without blocking the tool call. An unreadable rule directory also leaves valid rules available. Codex shows each rule warning once per session through `systemMessage`; warnings are never added to agent context.
- Injects each rule once per session; resets on `SessionStart` (startup/clear), `SessionEnd`, and `PostCompact`.
- Budgets injection at 6000 characters per rule and 12000 per batch. A rule that does not fit the current batch is deferred: it stays eligible and is injected by the next matching tool call, never silently lost.
- Rule bodies reach the model verbatim, except literal `</rule>` sequences, which are neutralized so a rule cannot break out of its wrapper block.
- Fails open: hook errors are printed to stderr and never block the tool call.
- Caches state under `~/.cache/codex-claude-context/` (respects `XDG_CACHE_HOME`; override with `CODEX_CLAUDE_CONTEXT_CACHE`). Session state idle for 7 days is swept on reset events, and lock directories leaked by a killed hook are broken after 60 seconds.

For `Bash`, path detection is intentionally lightweight. It recognizes common read commands such as `cat`, `nl`, `less`, `more`, `sed`, `head`, `tail`, `rg`, and `grep`. A direct `cd <dir>` segment before `&&` or `;` updates the base for later paths. The hook also reads pathspecs after a literal `--` for direct `git diff`, `git show`, `git log`, and `git blame` commands, plus explicit contiguous roots before the first predicate or operator in `find`. For edits, it reads path fields and patch headers from `apply_patch`, `Edit`, `Write`, and `MultiEdit` payloads.

## Known limitations

- Project rule discovery starts at the hook `cwd`; it does not search parent directories or detect a Git root. Start Codex from the intended project root when parent rules must apply.
- The reference matcher excludes MCP tools because their names and input schemas vary by server. To cover one, add its tool name to the matcher; path extraction can read only direct `path`, `file_path`, or `filePath` fields from an otherwise unrecognized tool input.
- Bash path extraction is a best-effort lexer, not a full shell parser. Only the commands listed above and direct `cd` segments have dedicated handling; redirections, grouped commands, and complex conditional chains may be missed or misclassified.
- Git detection handles only direct `git diff`, `git show`, `git log`, and `git blame` commands with a literal `--`. Global Git options, other subcommands, paths before `--`, and `REV:path` are ignored.
- Find detection reads explicit roots until the first predicate or operator. It does not infer the default `.` root or handle global options.
- Each directory operand expands to the directory itself and at most 200 files beneath it. `.git`, `node_modules`, `dist`, and unreadable directories are skipped.

## Development

`cli/bin/run doctor` reports the pinned tools. Use `setup` to check and fetch the lock, `audit` for dependency policy, `format` to format, `test` for locked tests, `check` for all CI checks and `build` for release binaries. Network access is required for fresh registry and advisory checks. The development shell is also available with `scripts/devenv shell`.

`cli/bin/run e2e` requires a local Codex CLI. Set `CODEX_REAL_BIN` to its absolute path if a wrapper normally selects a live profile. The test installs the local marketplace only in a disposable home. It queries the app-server, then runs Codex against a loopback Responses fixture to verify catalog, command and rule delivery. It uses synthetic inputs and bypasses hook trust only in the disposable environment.

Release archives include both binary names and license notices. Verify SHA256SUMS before use. Artifacts are unsigned. No published release of the fork is required for the local workflow.
