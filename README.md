# codex-claude-context

**Use your Claude Code rules, skills and commands in Codex.** This Codex CLI plugin reads the Markdown files you already keep in `.claude/`. Install it once per Codex profile. You can keep using the same files in both tools without copying them or changing your projects.

- **Rules** load when a supported tool targets a matching file. Codex sees them on its next model request, after it has chosen that tool call.
- **Skills and commands** appear in a short list that Codex receives when a session starts. Codex can use the descriptions to choose relevant instructions. To request one yourself, start a prompt with `claude:review src/app.ts`, where `review` is the name of a skill or command.

[Supported features](#which-claude-code-features-work) · [Install](#quick-start) · [Examples](#use-a-skill-or-command) · [Troubleshooting](#troubleshooting) · [Development](#development)

## Which Claude Code features work?

**Project** means files in the repository you’re working on. **Personal** means files in your home directory, such as `~/.claude/skills/`. The table describes what this plugin imports into Codex.

| Claude Code feature | Project | Personal | What Codex receives |
| --- | :---: | :---: | --- |
| [Rules](#how-rules-work) · `.claude/rules/**/*.md` | ✅ | [Opt-in](#personal-and-shared-rules) | The rule body on the first matching tool call. |
| Rule filters · `paths` | ✅ | Opt-in | Only matching instructions. The plugin checks filename patterns before loading each rule. |
| [Skills](#use-a-skill-or-command) · `.claude/skills/**/SKILL.md` | ✅ | ✅ | A catalog entry for eligible items at session start. The instructions load on demand. |
| [Commands](#use-a-skill-or-command) · `.claude/commands/**/*.md` | ✅ | ✅ | A catalog entry for eligible items at session start and instructions on demand. Use `claude:NAME` in place of `/NAME`. |
| [Skill and command front matter](#what-codex-sees) | Partial | Partial | The resolved name, `description` and `argument-hint`. The raw YAML stays out of context. |
| [Invocation controls](#who-can-load-an-item) | ✅ | ✅ | `disable-model-invocation` and `user-invocable` control discovery and loading. |
| Arguments | Partial | Partial | The plugin substitutes `$ARGUMENTS`. Positional variables such as `$1` stay literal. |
| `CLAUDE.md` and `CLAUDE.local.md` | Opt-in | — | [Codex already supports both as project fallback filenames](https://developers.openai.com/codex/guides/agents-md/#customize-fallback-filenames). Configure `project_doc_fallback_filenames = ["CLAUDE.md", "CLAUDE.local.md"]` in Codex’s `config.toml`. Codex loads at most one file per directory, giving `AGENTS.override.md` and `AGENTS.md` priority. |
| Claude agents, hooks and MCP server settings | — | — | The plugin does not import these definitions. |
| Model selection and tool permissions | — | — | Codex keeps its own model and approval settings. |

✅ Supported by default · **Opt-in** Requires configuration · **Partial** Selected features only · **—** Unsupported

> **Before enabling the plugin**, review the Claude files in projects you work on. Codex delivers hook text to the model with the **developer** role. This includes catalog descriptions, matching rules and explicitly requested instructions. The plugin treats embedded shell commands as text, but an agent could still act on those instructions. See the [security review](SECURITY.md).

## Quick start

The plugin has two parts. A **local executable** reads your Claude files. The **Codex plugin** tells Codex when to call it. Both are required for the setup below.

These shell commands are for macOS or Linux. You’ll need Git, Nix with flakes enabled, network access for the build checks, and a Codex CLI with plugin and hook support. Tested with Codex CLI 0.177.4.

### 1. Build the executable

Run these commands in a terminal. If you already cloned this repository, start in its root and skip the first two lines.

```sh
git clone https://github.com/bentefay/codex-claude-context.git
cd codex-claude-context
./cli/bin/run check
./cli/bin/run build
export PATH="$PWD/target/release:$PATH"
codex-claude-context --self-test
```

You should see `codex-claude-context self-test passed`. The `export` makes the executable available in this terminal until you close it. For future sessions, add the absolute path to `target/release` to the `PATH` used by Codex, or place the executable in a trusted directory already on that path.

### 2. Register the plugin with Codex

Stay in the plugin checkout. The first command registers this directory as a local plugin source. The second enables the plugin in the current Codex profile.

```sh
codex plugin marketplace add "$PWD"
codex plugin add codex-claude-context@claude-context
```

Keep the checkout in place while using it as your local source. If you already configured these hooks manually, [remove the duplicate registrations](#migration-and-manual-hooks).

### 3. Try it in your own project

In the **same terminal**, change to the root of a project that contains a `.claude/` directory. Replace the example path below with your project’s path.

```sh
cd /path/to/your/project
codex-claude-context list
codex
```

Review the plugin’s hooks in Codex using `/hooks` when prompted. Pick a name without a `[background]` or `[disabled]` label and type `claude:NAME` as a normal Codex prompt. If your project only has rules, an empty list is expected. [Check which rules match a file](#how-rules-work) instead.

**Using Orca?** Orca may launch Codex with a different profile directory (`CODEX_HOME`) or executable search path (`PATH`) from your terminal. Register the plugin in the profile Orca uses and make sure Orca can find the executable. Personal Claude files still come from your home directory.

## Use a skill or command

Here are two examples of how filenames translate into prompts. Type the prompts in **Codex**, with `claude:` at the very start of your message.

| Existing file | Example Codex prompt |
| --- | --- |
| `.claude/skills/review/SKILL.md` | `claude:review src/app.ts` |
| `.claude/commands/team/plan.md` | `claude:team/plan adding a cache` |

The default name comes from the skill directory or the command path without `.md`. A `name` in the file’s header overrides that default. Use `codex-claude-context list` in a terminal to see the exact names.

### What Codex sees

For both skills and commands, the plugin separates **front matter** (the YAML header between the two `---` lines) from the **body** (the instructions below it).

Suppose `.claude/commands/team/plan.md` contains this Markdown.

```md
---
description: Plan a change and identify tests
argument-hint: [change]
---
Propose a plan for $ARGUMENTS. Include one regression test.
```

**At session start**, the plugin adds this line to the catalog that Codex receives.

```text
["team/plan","commands","project","[change]","Plan a change and identify tests"]
```

The fields are name, item type, scope, argument hint and description. Codex can see what the command is for before it reads the instructions. The plugin ignores other header fields such as `model` and `allowed-tools`.

**When you send** `claude:team/plan adding a cache`, the plugin sends a JSON document alongside your prompt. Its `body` field contains the following text.

```text
Propose a plan for adding a cache. Include one regression test.
```

Each literal `$ARGUMENTS` becomes the text after the name. If the body has no placeholder, the plugin appends the arguments at the end. It strips the YAML header in either case.

**When Codex picks a skill or command itself**, it can run `codex-claude-context read team/plan`. The instructions arrive as tool output. The plugin leaves `$ARGUMENTS` in this template so Codex can use your message without passing your words through a shell.

Both routes include the source path for resolving relative references, the name, scope, item type and a `truncated` flag. For an example of each message in a real Codex request, see [How Codex receives context](docs/codex-context.md).

### Who can load an item?

Use these top-level flags in the Markdown header of either a skill or a command.

| Header setting | Listed for Codex and available via `read` | You can request it with `claude:NAME` |
| --- | :---: | :---: |
| Neither flag set | Yes | Yes |
| `disable-model-invocation: true` | No | Yes |
| `user-invocable: false` | Yes, as background guidance | No |
| Both restrictions set | No | No |

Use simple `true` or `false` values. The plugin reads a subset of YAML. A duplicate or invalid boolean disables both routes for the selected name. These controls govern plugin behavior only. Anyone with file access can still inspect the source with `show`.

### Discovery and refresh

- **Where it looks.** The plugin searches from the session’s starting directory up to the nearest Git root, then checks your home directory. Outside Git it checks only the starting directory and home. It searches recursively within each `.claude/skills/` and `.claude/commands/` directory.
- **Which definition wins.** The closest directory wins for each name. Within the same directory, skills take precedence over commands, then sorted file paths break ties. Run `codex-claude-context list --json` to see the selected paths.
- **When changes appear.** Each prompt checks for new, changed or removed catalog entries. Loading an item reads its current body from disk. The plugin cannot retract text already sent to the model.
- **What appears in the Codex skill menu.** The plugin adds `codex-claude-context:load` to read an item by name and `codex-claude-context:reload` to refresh the full list. Imported names stay in the session catalog so projects sharing a Codex profile do not see each other’s entries in the menu.

The short catalog holds 4,800 bytes. It shortens descriptions before dropping entries. The plugin folds indented descriptions onto one line and limits descriptions to 140 characters and hints to 64. Both loading routes include up to 12,000 characters of the body. Use the [inspection commands](#inspect-files-from-a-terminal) for the full list or a longer body.

## How rules work

A rule is a Markdown file containing instructions for Codex. Its optional `paths` header selects the files it applies to. For example, a project could have this rule in `apps/journal/.claude/rules/frontend.md`.

```md
---
paths:
  - "src/**/*.css"
  - "src/**/*.svelte"
---

Keep component styles in the matching stylesheet.
```

The patterns are relative to `apps/journal/`, the directory containing `.claude/`. From the repository root, check the rule against a file without starting Codex.

```sh
codex-claude-context rules apps/journal/src/App.svelte
```

The output should include the path to `frontend.md`. When a tool first targets `App.svelte`, Codex shows you the loaded rule’s path. On the next model request, Codex receives the rule and a scope note so it can check the preceding action. A sibling file such as `apps/portfolio/src/App.svelte` does not match this rule.

**If a rule must guide the first edit**, ask Codex to read the file before editing, or put the requirement in your existing startup instructions such as `AGENTS.md`. Use sandbox and approval settings for actions you need to prevent.

- **Search direction matters.** Rule discovery starts where you launched Codex and follows the touched path down into nested directories. It never searches parents. Start at the repository root to include root rules.
- **Matching rules accumulate.** A rule without `paths` applies to any touched file in its directory tree. For filters, use one pattern, an inline list or a block list. Supported patterns include `*`, `**`, `?` and `{a,b}`.
- **Each rule loads once per session.** Resuming keeps the loaded set. Starting fresh, clearing the session, compacting context or ending the session resets it. Codex shows invalid rule warnings once per session. Hook errors do not block tools.

### Personal and shared rules

Personal skills and commands are discovered automatically. To include personal **rules**, launch Codex with the extra rules directory set explicitly.

```sh
CODEX_CLAUDE_CONTEXT_EXTRA_DIRS="$HOME/.claude/rules" codex
```

Separate multiple directories with `:` on macOS/Linux or `;` on Windows. External rules match relative to the session’s working directory. An explicitly listed project rules directory keeps its original scope. The plugin skips symlinked project rule directories and rule files, but allows explicitly configured shared directory symlinks.

<details>
<summary>Which tool calls trigger rules?</summary>

The default matcher covers `Bash`, `apply_patch`, `Edit`, `Write` and `MultiEdit`. The hook reads direct path fields and patch headers. MCP tools require a custom matcher and a direct `path`, `file_path` or `filePath` field.

Bash detection recognizes common readers such as `cat`, `nl`, `less`, `more`, `sed`, `head`, `tail`, `rg` and `grep`. A direct `cd` before `&&` or `;` changes the base for later paths. Redirections, groups and complex conditionals can be missed.

Direct `git diff`, `git show`, `git log` and `git blame` need a literal `--` before pathspecs. For `find`, supply explicit roots before the first predicate or operator. Directory operands expand to at most 200 files each, skipping `.git`, `node_modules`, `dist` and unreadable directories.

</details>

<details>
<summary>Rule size limits and session storage</summary>

Each rule body has a 6,000-character budget including any truncation notice. Each batch has a 12,000-character budget. A deferred rule remains eligible on the next matching call. The plugin preserves code examples and neutralizes literal `</rule>` closers.

State defaults to `~/.cache/codex-claude-context/` and respects `XDG_CACHE_HOME`. To override it, set `CODEX_CLAUDE_CONTEXT_CACHE` to a dedicated, private, absolute directory. Reset events sweep state idle for seven days. A lock becomes stale after 60 seconds.

</details>

## Inspect files from a terminal

Run these read-only commands from your project. They do not change what the current Codex session has loaded.

| Command | What it shows |
| --- | --- |
| `codex-claude-context list` | All discovered skills and commands, including items omitted from the short catalog. |
| `codex-claude-context list --json` | The same entries with source paths and invocation flags. |
| `codex-claude-context list --model` | The complete list of model-invocable items in JSON. |
| `codex-claude-context read team/plan` | Guidance for Codex with the original argument placeholders. |
| `codex-claude-context show team/plan 'adding a cache'` | The full command body with arguments substituted. Quote arguments for your shell. |
| `codex-claude-context rules src/app.ts docs/guide.md` | Paths to rules matching either file, including rules already loaded. |

## Troubleshooting

| Symptom | What to check |
| --- | --- |
| The self-test passes but Codex loads nothing. | Check `/hooks` in Codex. Confirm the plugin is enabled in the right profile and that the launching environment can find `codex-claude-context` on `PATH`. |
| A skill or command is missing. | Run `codex-claude-context list --json` from the session’s starting directory. Check for a different `name`, a closer definition with the same name, or a skipped file reported on stderr. |
| A command works in Claude Code as `/plan` but fails in Codex. | Use `claude:plan` at the start of a normal message. Nested names include their directory, for example `claude:team/plan`. |
| A rule matches in the CLI but does not appear again. | Check whether it already loaded this session. For a first match, check the tool name, launch directory and [tool detection limits](#how-rules-work). |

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
matcher = "startup|resume|clear|compact|fork"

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
