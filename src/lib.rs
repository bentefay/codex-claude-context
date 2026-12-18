//! Claude skills, commands and path-scoped rules for the Codex CLI.
//!
//! Codex invokes the `codex-claude-context` binary for `PreToolUse`,
//! `SessionStart`, `UserPromptSubmit`, `SessionEnd`, and `PostCompact` events (wired in
//! `.codex/config.toml`). The hook payload arrives as JSON on stdin. For
//! `PreToolUse` the hook inspects the paths a tool is about to touch; whenever
//! a touched path matches a rule under `cwd/.claude/rules` or a nested project
//! scope, that rule's body is emitted once per session as `additionalContext`,
//! giving the agent the relevant guidance just in time. The same output reports
//! the successfully injected rule paths to the user through `systemMessage`.
//! Which rules were already injected is cached per session; the cache is
//! cleared on `SessionStart`/`SessionEnd`/`PostCompact`.
//!
//! # Failure model
//!
//! This is a context-injection hook, never a gate: a failure must not block
//! the developer's tool call. The binary therefore reports any error on stderr
//! and still exits `0` ("fail open"). Errors stay explicit and contextualized
//! so they remain actionable — nothing is swallowed silently.
//!
//! # Module map
//!
//! - `catalog` — metadata discovery and lazy item loading.
//! - `hook` — event dispatch and orchestration.
//! - `payload` — typed access to the JSON hook payload.
//! - `rules` — rule discovery, front matter parsing, and path matching.
//! - `glob` — the glob matcher (`*`, `**`, `?`, `{a,b}`).
//! - `touched` — extraction of the paths a tool call is about to touch.
//! - `render` — rendering matched rules within the injection budget.
//! - `session` — session identity, injected-rule state, locking, and cache
//!   hygiene.
//! - `pathutil` — small path string helpers.
//! - `selftest` — the end-to-end `--self-test` scenario.

mod catalog;
mod glob;
mod hook;
mod pathutil;
mod payload;
mod render;
mod rules;
mod selftest;
mod session;
mod touched;

use std::env;

pub use selftest::run_self_test;

/// Result of a hook operation. The error is a human-readable, contextualized
/// message meant for the hook user's stderr (see the crate-level failure
/// model); a structured error type would add nothing because every error
/// funnels into a single `eprintln!`.
pub type HookResult<T> = Result<T, String>;

/// Run the hook against the raw stdin payload, returning the JSON line to
/// print on stdout, if any.
///
/// # Errors
///
/// Propagates failures parsing the payload, resolving the working directory,
/// running the hook, or serializing its output.
pub fn run(input_text: &str) -> HookResult<Option<String>> {
    let input = payload::parse_json_object(input_text)?;
    let fallback_cwd =
        env::current_dir().map_err(|error| format!("failed to read current directory: {error}"))?;

    hook::run_hook(&input, &fallback_cwd)?
        .map(|output| {
            serde_json::to_string(&output)
                .map_err(|error| format!("failed to render hook output: {error}"))
        })
        .transpose()
}

/// Read-only commands, evaluated against the invocation directory.
pub fn inspect(args: &[String]) -> HookResult<String> {
    let cwd = env::current_dir().map_err(|e| e.to_string())?;
    match args {
        [action, paths @ ..] if action == "rules" && !paths.is_empty() => {
            let scan = rules::scan_rules(&cwd, paths);
            for diagnostic in scan.diagnostics {
                eprintln!("{}: {}", diagnostic.key, diagnostic.reason)
            }
            Ok(scan
                .rules
                .into_iter()
                .filter(|rule| {
                    paths
                        .iter()
                        .any(|path| rules::rule_matches(rule, path, &cwd))
                })
                .map(|rule| rule.key)
                .collect::<Vec<_>>()
                .join("\n"))
        }
        [action] if action == "list" => Ok(catalog::Catalog::discover(&cwd).list(false)),
        [action, flag] if action == "list" && flag == "--json" => {
            Ok(catalog::Catalog::discover(&cwd).list(true))
        }
        [action, flag] if action == "list" && flag == "--model" => {
            Ok(catalog::Catalog::discover(&cwd).model_list())
        }
        [action, name] if action == "read" => catalog::Catalog::discover(&cwd).guidance(name, None),
        [action, name, rest @ ..] if action == "show" => {
            catalog::Catalog::discover(&cwd).show(name, &rest.join(" "))
        }
        _ => Err(
            "expected list [--json | --model], read NAME, show NAME [ARGS...] or rules PATH..."
                .into(),
        ),
    }
}
