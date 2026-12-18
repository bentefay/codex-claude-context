# codex-claude-context

Use your existing Claude Code rules, skills and commands in Codex. Install the plugin once per Codex profile. It reads Markdown in place and leaves your repositories and personal skill directories unchanged.

**Rules load when Codex touches a matching path.** Skills and commands appear in a short catalog at session start. To load one explicitly, start a Codex prompt with `claude:NAME`, for example `claude:review src/app.ts`.

## Which Claude Code features work?

| Claude Code feature | Support | How it works in Codex |
| --- | --- | --- |
| Project rules in `.claude/rules/**/*.md` | Automatic | The first matching tool call loads the rule. A rule without `paths:` applies to any touched path in its scope. |
| Nested rules in a monorepo | Automatic | Codex checks directories along the touched path. Each rule matches relative to the directory containing its `.claude` folder. |
| Rule filters in `paths:` | Supported | Use a single glob, an inline list or a block list. Patterns support `*`, `**`, `?` and `{a,b}`. |
| Personal or shared rules | Opt-in | Add `~/.claude/rules` or other directories to [the extra rules setting](#personal-and-shared-rules). |
| Project and personal skills | Automatic discovery | Reads `.claude/skills/**/SKILL.md` in the project and your home directory. Load the body on demand with `claude:NAME`. |
| Markdown commands and slash commands | Partial | Reads `.claude/commands/**/*.md`. Use `claude:team/plan` for `team/plan.md`. The plugin does not register `/team/plan` in Codex. |
| Command arguments | Partial | Replaces each literal `$ARGUMENTS` with the supplied text, or appends the text if the placeholder is absent. Positional variables such as `$1` stay literal. |
| Skill and command front matter | Selected fields | At session start and on catalog refresh, the plugin injects the resolved name, `description` and `argument-hint` into Codex’s context. It strips the entire YAML header when loading the body. [See an example](#use-a-skill-or-command). |
| Project overrides | Automatic | For a skill or command name, the closest project definition wins over the personal one. Matching rules accumulate. |
| Changes during a session | Automatic for skills and commands | Each prompt checks for catalog changes. Loading an item reads its latest body. Already loaded rules stay in context until reset. |
| `CLAUDE.md` and `CLAUDE.local.md` | External | Keep your existing Codex instruction-file configuration. This plugin does not read those files. |
| Claude hooks, agents, model selection and permissions | Unsupported | The plugin does not import Claude settings, launch agents or grant tool permissions. |
| Embedded shell commands | Never executed by the plugin | Shell syntax stays in the Markdown as text. Review instructions before letting an agent act on them. |

## Quick start

You need Git, Nix with flakes enabled, and a Codex CLI with plugin and hook support. The integration test uses Codex CLI 0.177.4. Older versions may lack [tool hook context support](https://github.com/openai/codex/pull/20692).

### 1. Build the binary

If you already have this checkout, start in its root and skip the first two commands.

```sh
git clone https://github.com/bentefay/codex-claude-context.git
cd codex-claude-context
./cli/bin/run check
./cli/bin/run build
export PATH="$PWD/target/release:$PATH"
codex-claude-context --self-test
```

The export lasts for this shell. For other sessions, put the verified binary on a trusted `PATH` inherited by Codex.

### 2. Enable the plugin

Run these commands from the same checkout. They update the selected Codex profile. Review the hooks in `/hooks` when prompted.

```sh
codex plugin marketplace add "$PWD"
codex plugin add codex-claude-context@claude-context
```

**Using Orca?** Check that the shell installing the plugin uses the same `CODEX_HOME` as the Orca session and that Orca can find the binary on its `PATH`. Personal Claude files always come from your home directory. Worktrees can share a Codex profile without sharing their project catalogs.

### 3. Check your project

From the project where you use Claude Code, run `codex-claude-context list` to see the available skills and commands. Then start a new Codex session there. Start at the project root if you want its rules to apply.

## Use a skill or command

Suppose your project has `.claude/commands/team/plan.md` with this content.

```md
---
description: Plan a change and identify tests
argument-hint: <change>
---
Propose a plan for $ARGUMENTS. Include one regression test.
```

The same two stages apply to **both skills and commands**. Here’s what Codex receives for this file.

| When | Text added to Codex’s context |
| --- | --- |
| At session start or when the catalog changes | `project commands team/plan <change> Plan a change and identify tests` |
| When you start a prompt with `claude:team/plan adding a cache` | `Propose a plan for adding a cache. Include one regression test.` |

The catalog line includes the scope, item type, resolved name, argument hint and description. Here the name comes from the file path. The plugin folds indented descriptions onto one line and limits descriptions to 140 characters and hints to 64. It never injects the raw YAML block. Other fields such as `allowed-tools` and `model` are ignored.

Skills use the same syntax. For example, `.claude/skills/review/SKILL.md` becomes `claude:review` unless its front matter specifies a different `name`.

The Codex skill menu has two entries for this plugin. Choose `codex-claude-context:load` to read an item by name or `codex-claude-context:reload` to refresh the full list. Individual project items stay in the session catalog so their names and paths do not appear in other worktrees’ menus.

### How names are resolved

1. The plugin searches the current directory and its ancestors up to the nearest Git root, including a worktree’s `.git` file. Outside Git, it searches only the current directory before checking your home directory.
2. Within each scope, it scans skills before commands, in sorted path order. The first definition of a name wins.
3. A front matter `name` overrides the default name. Otherwise the plugin uses the relative skill directory or command path without `.md`, with forward slashes for nested items.

The session catalog is limited to about 4.8 KB. An explicit prompt request includes up to 12,000 characters of the item body. Use the CLI to inspect longer entries or find an item omitted from the short catalog.

### Inspect without changing session state

| Run in your project | Result |
| --- | --- |
| `codex-claude-context list` | Show all discovered names, scopes, argument hints and descriptions. |
| `codex-claude-context list --json` | Include source paths so you can check which definition won. |
| `codex-claude-context show team/plan 'adding a cache'` | Preview the full body with arguments substituted. Quote arguments for your shell. |
| `codex-claude-context rules src/app.ts docs/guide.md` | List rules matching either path, regardless of what the session has already loaded. |

## How rules work

A rule in `apps/journal/.claude/rules/frontend.md` might contain the following Markdown.

```md
---
paths:
  - "src/**/*.css"
  - "src/**/*.svelte"
---

Keep component styles in the matching stylesheet.
```

When Codex edits `apps/journal/src/App.svelte`, the plugin sends the rule body to the model and shows you the loaded rule’s path. Editing `apps/portfolio/src/App.svelte` does not load the journal rule.

Rule discovery starts at the hook’s working directory and follows the touched path **down** into nested scopes. Unlike skill discovery, it never searches parents. It skips unrelated subtrees, symlinked project rule directories and symlinked rule files.

### Personal and shared rules

Set `CODEX_CLAUDE_CONTEXT_EXTRA_DIRS` in the environment that launches Codex. For example, on macOS or Linux you can include your personal rules for one session.

```sh
CODEX_CLAUDE_CONTEXT_EXTRA_DIRS="$HOME/.claude/rules" codex
```

Separate multiple directories with `:` on macOS/Linux or `;` on Windows. Relative entries resolve against the hook’s working directory. External rules match relative to that directory. A project’s own `.claude/rules` directory keeps its project scope even when listed explicitly. The plugin deduplicates repeated paths and allows explicitly configured shared directory symlinks.

### Session behavior and limits

- Rules load once per session. Resuming preserves the loaded set. A fresh start, clearing the session, compaction or session end resets it.
- Each body has a 6,000-character budget including any truncation notice. Each batch has a 12,000-character budget. A deferred rule remains eligible on the next matching call. The plugin preserves code examples and neutralizes literal `</rule>` closers.
- Invalid rules produce a warning once per session. Hook errors go to stderr and do not block tools. Review the [security limits](SECURITY.md) before enabling hooks in a project you do not trust.
- State defaults to `~/.cache/codex-claude-context/` and respects `XDG_CACHE_HOME`. To override it, set `CODEX_CLAUDE_CONTEXT_CACHE` to a dedicated, private, absolute directory. Reset events sweep state idle for seven days. A lock becomes stale after 60 seconds.

<details>
<summary>Which tool calls trigger rules?</summary>

The default matcher covers `Bash`, `apply_patch`, `Edit`, `Write` and `MultiEdit`. The hook reads direct path fields and patch headers. MCP tools require a custom matcher and a direct `path`, `file_path` or `filePath` field.

Bash detection recognizes common readers such as `cat`, `nl`, `less`, `more`, `sed`, `head`, `tail`, `rg` and `grep`. A direct `cd` before `&&` or `;` changes the base for later paths. Redirections, groups and complex conditionals can be missed.

Direct `git diff`, `git show`, `git log` and `git blame` need a literal `--` before pathspecs. For `find`, supply explicit roots before the first predicate or operator. Directory operands expand to at most 200 files each, skipping `.git`, `node_modules`, `dist` and unreadable directories.

</details>

## Migration and manual hooks

Existing `CODEX_PATH_RULES_EXTRA_DIRS` and `CODEX_PATH_RULES_CACHE` settings still work. The corresponding `CODEX_CLAUDE_CONTEXT_*` variables take precedence. The new cache namespace starts fresh, so switch between sessions to avoid duplicate injections.

Choose either the plugin or manual hooks. Remove duplicate manual registrations when enabling the plugin. Manual wiring uses the same hook events but omits the two native skills.

<details>
<summary>Manual configuration for the active Codex profile</summary>

Add the following to the active profile’s `config.toml` (normally `~/.codex/config.toml`). The binary accepts hook JSON on stdin with the `hook` subcommand or no arguments.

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

</details>

## Development

Run these commands from the plugin checkout. The developer CLI enters the pinned Nix/devenv shell. Registry and advisory checks need network access.

| Command | Purpose |
| --- | --- |
| `./cli/bin/run doctor` | Report the active tool versions. |
| `./cli/bin/run audit` | Check locked crate ages, checksums, yanks, RustSec advisories and allowed build targets. |
| `./cli/bin/run setup` | Run dependency checks and fetch locked sources. |
| `./cli/bin/run format` | Format Rust code. |
| `./cli/bin/run test` | Run the locked Rust test suite. |
| `./cli/bin/run check` | Run dependency policy, ShellCheck, formatting, Clippy, tests and the self-test. |
| `./cli/bin/run build` | Build release binaries in `target/release/`. |
| `./cli/bin/run e2e` | Verify the plugin in a disposable Codex profile against a local mock model. |

Use `scripts/devenv shell` for an interactive shell. Safe Chain covers npm in that shell. Cargo has separate checks, including a 48-hour minimum publication age.

The end-to-end test requires a local Codex CLI. Set `CODEX_REAL_BIN` to its absolute path if your wrapper selects a live profile. The test bypasses hook trust only in its temporary environment and checks native skill discovery, catalog delivery, command arguments and rule injection.

Release archives are unsigned. Verify `SHA256SUMS` before use.

## Credits

This MIT fork builds on [Augustin BENGOLEA's codex-path-rules](https://github.com/bengous/codex-path-rules). The catalog and reload workflow were inspired by [vforge/claude-skills-to-codex](https://github.com/vforge/claude-skills-to-codex). See [LICENSE](LICENSE), [dependency notices](THIRD_PARTY_LICENSES) and the [security review](SECURITY.md).
