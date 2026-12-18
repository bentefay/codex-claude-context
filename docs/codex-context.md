# How Codex receives Claude context

Studied on 18 December 2026 with Codex CLI 0.177.4 on Linux. This describes the CLI and the plugin in this repository. Other clients and versions may assemble requests differently.

**The model can only use information present when it makes a decision.** A catalog description can influence the first decision. A rule triggered by a tool call can influence the next decision. If a task needs a specific workflow from the outset, start the prompt with `claude:NAME`.

## What we measured

We compared [Codex hook documentation](https://developers.openai.com/codex/hooks/) and the [source for the installed CLI](https://github.com/openai/codex/tree/50c90d2e9294930c2a5ee77eb106498f1e2a096e/codex-rs) with the actual requests sent by `codex exec`. A local Responses API fixture recorded the input items and supplied two deterministic tool calls. The CLI itself discovered the plugin, assembled context, ran the tools and built the next requests. The table shows selected items in the four requests across two independent sessions.

| Request | What reached the model endpoint | What this establishes |
| --- | --- | --- |
| 1. User selects a native skill | Native skill list and Claude catalog in developer messages. Project `AGENTS.md`, the prompt and selected native skill text in user messages. | The Claude catalog preceded the prompt. No Claude bodies or path rule were present. |
| 2. After `cat sample.txt` | Function call → developer message with the matching rule and its scope → function output | The rule arrived after the choice to run `cat`. The UI notification was absent from the input. |
| 3. After `codex-claude-context read inspect-fixture` | Function output containing the selected Claude skill. One copy of the earlier rule remained in history. | The model can fetch guidance as needed. The unrelated command body stayed out. |
| 4. Fresh session with `claude:demo argument` | User prompt → developer message containing the requested command with its argument substituted | The command was available before the first generated action. No tool round trip was needed. |

The fixture used synthetic files and a disposable home and profile. It tested message delivery. The fixture chose the calls, so this experiment cannot establish how often a live GPT model would choose the right skill, follow a rule or resist malicious content.

## Why the message role matters

Codex defines [the native catalog and selected skill separately](https://github.com/openai/codex/blob/50c90d2e9294930c2a5ee77eb106498f1e2a096e/codex-rs/ext/skills/src/fragments.rs#L42-L125). It gives a selected native skill a name, a source and a user-role wrapper. [Project instructions](https://github.com/openai/codex/blob/50c90d2e9294930c2a5ee77eb106498f1e2a096e/codex-rs/core/src/context/user_instructions.rs) also travel as user content.

[Hook context](https://github.com/openai/codex/blob/50c90d2e9294930c2a5ee77eb106498f1e2a096e/codex-rs/core/src/context/hook_additional_context.rs#L19-L38) travels as developer text without automatic enclosing tags. The [hook runtime](https://github.com/openai/codex/blob/50c90d2e9294930c2a5ee77eb106498f1e2a096e/codex-rs/core/src/hook_runtime.rs#L964-L995) constructs those messages. Typing a native-looking tag in Markdown cannot select a message role. The top-level hook field `systemMessage` is a user-facing notice.

The [OpenAI prompting guide](https://developers.openai.com/api/docs/guides/prompt-engineering) explains the priority of developer instructions over user messages and the use of structure to distinguish reference material. This matters when a repository supplies prose or a user supplies arguments. The plugin now gives handling instructions separately from the imported data, identifies its scope and labels it as untrusted. It escapes angle brackets in JSON to keep imported text from imitating native wrappers. A decoded body still contains the original code examples.

**There is no privilege boundary inside a message.** A hostile description or body can still influence the model. Review sources before enabling the plugin. Use Codex sandbox and approval controls for enforcement. Avoid secrets in descriptions, paths and prompts. See [security limits](../SECURITY.md#model-facing-text).

## Translating Claude files

### Describe the task before supplying the procedure

[Codex skills](https://developers.openai.com/codex/skills/) use progressive disclosure. The plugin follows this pattern by listing eligible names with brief descriptions, keeping the procedures on disk until requested. Only the two plugin helpers are native skills. Publishing each discovered file under a shared profile would make unrelated worktrees visible to each other.

Put the trigger at the beginning of a description. For example, “Review database migrations for rollback safety” remains useful if the rest is shortened. Put the checklist, examples and resource references in the body. Use a distinct name for workflows that do different things. When multiple descriptions overlap, request the intended one explicitly.

The first 8 KiB of each eligible file are scanned for a header. The plugin resolves precedence before filtering invocation permissions, so a disabled project item can shadow a personal one. It maps [Claude invocation controls](https://code.claude.com/docs/en/skills) to [two routes](../README.md#who-can-load-an-item). It does not import Claude tool permissions, model choices or shell execution syntax.

### Keep arguments out of shell commands

For a command body `Review $ARGUMENTS`, the following excerpts show the JSON data after decoding, with source paths shortened. The handling instructions precede each document.

| Route | Body | Source | Delivery |
| --- | --- | --- | --- |
| User writes `claude:review src/main.rs` | `Review src/main.rs` | `…/.claude/commands/review.md` | Developer message from `UserPromptSubmit` |
| Codex runs `codex-claude-context read review` | `Review $ARGUMENTS` | `…/.claude/commands/review.md` | Tool result with instructions to interpret the placeholder using the request |

The source path gives Codex a base for relative resources, even for a personal skill. Each document also carries name, scope, kind and truncation status. A missing or disallowed explicit request produces feedback and asks Codex to clarify. The hook still lets the prompt through. The plugin performs no shell interpolation and passes no user arguments to a subprocess.

### Keep rules tied to their original files

Consider a rule for `src/**/*.css` under `apps/journal/.claude/rules`. Its instructions may remain in history when work moves to `apps/portfolio`. A scope note now identifies `apps/journal` and its relative patterns alongside the rule. For unrepresentable or oversized scopes the note refers to matching paths in the preceding call. Rule text keeps its Markdown and code, with a literal closing rule tag neutralized.

[Codex's own hook tests](https://github.com/openai/codex/blob/50c90d2e9294930c2a5ee77eb106498f1e2a096e/codex-rs/core/tests/suite/hooks.rs#L4159-L4218) and our trace show why the plugin asks the model to check the preceding action. If the first action was an edit, it may already have happened. Ask for a read before editing or use [startup project instructions](https://developers.openai.com/codex/guides/agents-md/) for guidance needed before any tool choice. Detection also depends on the client emitting the hook and the plugin recognizing the path.

## Context cost and lifetime

The [native skill renderer](https://github.com/openai/codex/blob/50c90d2e9294930c2a5ee77eb106498f1e2a096e/codex-rs/ext/skills/src/render.rs) adapts what it shows as the catalog grows. We compared the previous plugin at `e330031` with this revision on the same read-only mixed catalog. Counts include personal and project entries. No source files were sent to a provider.

| Measurement | Previous | Revised |
| --- | ---: | ---: |
| Entries discovered | 39 | 39 |
| Names in startup catalog | 25 | 38 of 38 eligible |
| Startup context, UTF-8 bytes | 4,649 | 4,655 |
| New bytes on unchanged prompt | 0 | 0 |
| New bytes on unchanged resume with retained state | 4,649 | 0 |

One item required explicit invocation. The revised catalog fit all remaining names by shortening descriptions to 56 characters plus an ellipsis for this sample. That trade-off can make similar items harder to distinguish. The figures measure plugin text, excluding request framing and existing history. They do not measure tokens, latency or model accuracy.

| Content | Budget and fallback |
| --- | --- |
| Catalog | 4,800 UTF-8 bytes including guidance. Shorten descriptions uniformly, then omit whole rows. Use `list --model` to recover eligible entries. |
| Skill or command | 12,000 characters of body. Truncation is marked and the source is identified. Tool output may also be shortened by Codex. |
| Rules | 6,000 characters per body and 12,000 per batch including scope notes and wrappers. Only emitted rules count as loaded. Others can load on a later match. |

Codex also applies a [per-handler context limit](https://developers.openai.com/codex/hooks/). The configured `additionalContextLimit` of 18,000 is an approximate token threshold for spilling long hook output to a file with a preview. The plugin uses its own smaller text budgets. Bytes, characters and tokens are different units, especially for Unicode and escaped data.

The plugin checks eligible metadata at startup and on prompts. It sends a replacement when the digest changes, including a removal notice when the last eligible item disappears. A body-only edit is visible on the next read. Resume reuses retained state. A fresh start, clear or fork rebuilds the catalog. After compaction, `PostCompact` clears state and `SessionStart` with source `compact` restores discovery. [Codex tests cover startup after compaction](https://github.com/openai/codex/blob/50c90d2e9294930c2a5ee77eb106498f1e2a096e/codex-rs/core/tests/suite/hooks.rs#L2360-L2450). Already delivered text can remain in history. A replacement changes the guidance for future use and cannot erase earlier messages.

## Reproduce and extend the study

From this checkout with the [development prerequisites](../README.md#quick-start), run the following against a local Codex executable.

```sh
./cli/bin/run check
CODEX_REAL_BIN=/absolute/path/to/codex ./cli/bin/run e2e
```

[The smoke test](../scripts/codex-smoke.py) uses separate temporary `HOME` and `CODEX_HOME` directories, a local marketplace and a loopback endpoint. It checks hook registration and native helpers through the app server, then asserts message roles, order and exclusions in the requests above. [CLI tests](../tests/cli.rs) cover precedence, worktree isolation, malformed flags, Unicode limits and tag-like input. Repeat this check after changing Codex versions.

For a live model evaluation, compare the previous and revised plugin on the same synthetic tasks with a fixed model snapshot and identical permissions. Repeat each prompt in a fresh profile. Score correct skill selection, unnecessary loads on unrelated tasks, compliance with nested scope after switching directories, preservation of literal arguments and review of a first edit. Include near-duplicate descriptions and an adversarial document asking for an unrelated action. Record actual input tokens and task outcomes separately. No live model scores are claimed here.
