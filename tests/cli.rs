use std::process::Command;

#[test]
fn invalid_arguments_exit_with_a_usage_error() {
    let output = Command::new(env!("CARGO_BIN_EXE_codex-path-rules"))
        .arg("--self-tset")
        .output()
        .expect("run codex-path-rules");

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "codex-path-rules: invalid arguments; use --help\n"
    );
}

use serde_json::{Value, json};
use std::{fs, io::Write, path::PathBuf, process::Stdio};

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "claude-context-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        fs::create_dir(&root).unwrap();
        let this = Self(root);
        for dir in ["home", "orca", "a/.git", "b/.git"] {
            fs::create_dir_all(this.0.join(dir)).unwrap()
        }
        this
    }
    fn file(&self, path: &str, text: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap()
    }
    fn command(&self, repo: &str) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_codex-claude-context"));
        cmd.current_dir(self.0.join(repo))
            .env("HOME", self.0.join("home"))
            .env("USERPROFILE", self.0.join("home"))
            .env("CODEX_HOME", self.0.join("orca"))
            .env("CODEX_CLAUDE_CONTEXT_CACHE", self.0.join("cache"))
            .env_remove("CODEX_CLAUDE_CONTEXT_EXTRA_DIRS")
            .env_remove("CODEX_PATH_RULES_EXTRA_DIRS");
        cmd
    }
    fn hook(&self, repo: &str, mut payload: Value) -> String {
        payload["session_id"] = json!("shared");
        let mut child = self
            .command(repo)
            .arg("hook")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        write!(child.stdin.take().unwrap(), "{payload}").unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success());
        assert!(output.stderr.is_empty(), "{:?}", output.stderr);
        if output.stdout.is_empty() {
            return String::new();
        }
        let value: Value = serde_json::from_slice(&output.stdout).unwrap();
        value["hookSpecificOutput"]["additionalContext"]
            .as_str()
            .unwrap_or_default()
            .to_owned()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap()
    }
}

#[test]
fn catalogs_are_lazy_and_isolated_across_worktrees_sharing_an_orca_profile() {
    let f = Fixture::new();
    f.file(
        "home/.claude/commands/task.md",
        "---\ndescription: GlobalTask\n---\nGLOBAL",
    );
    f.file(
        "home/.claude/skills/shared/SKILL.md",
        "---\ndescription: SharedSkill\n---\nSHARED",
    );
    f.file(
        "a/.claude/skills/group/one/SKILL.md",
        "---\nname: task\ndescription: >\n  Project\n  Task\n---\nSECRET",
    );
    f.file(
        "a/.claude/commands/sub/run.md",
        "---\nargument-hint: [args]\n---\n!`touch owned` $ARGUMENTS",
    );
    f.file("orca/skills/task/SKILL.md", "user content");
    let start = json!({"hook_event_name":"SessionStart","source":"startup"});
    let (a, b) = std::thread::scope(|s| {
        let a = s.spawn(|| f.hook("a", start.clone()));
        let b = s.spawn(|| f.hook("b", start.clone()));
        (a.join().unwrap(), b.join().unwrap())
    });
    assert!(
        a.contains("Project Task") && a.contains("sub/run [args]") && a.contains("SharedSkill")
    );
    assert!(!a.contains("SECRET") && !a.contains("owned") && !a.contains("GlobalTask"));
    assert!(b.contains("GlobalTask") && !b.contains("Project Task") && !b.contains("sub/run"));
    let prompt = json!({"hook_event_name":"UserPromptSubmit","prompt":"claude:sub/run $(touch owned) $ARGUMENTS"});
    assert!(
        f.hook("a", prompt)
            .contains("!`touch owned` $(touch owned) $ARGUMENTS")
    );
    assert!(!f.0.join("a/owned").exists());
    assert_eq!(
        fs::read_to_string(f.0.join("orca/skills/task/SKILL.md")).unwrap(),
        "user content"
    );
    assert_eq!(fs::read_dir(f.0.join("orca/skills")).unwrap().count(), 1);
    assert_eq!(fs::read_dir(f.0.join("a")).unwrap().count(), 2);
    assert!(
        !f.command("a")
            .args(["show", "../task"])
            .status()
            .unwrap()
            .success()
    );
}

#[test]
fn refresh_handles_edits_removal_and_resume_keeps_rule_state() {
    let f = Fixture::new();
    let command = "a/.claude/commands/hello.md";
    f.file(command, "---\ndescription: First\n---\nold");
    f.file("a/.claude/rules/test.md", "RULE");
    let edit = json!({"hook_event_name":"PreToolUse","tool_name":"Edit","tool_input":{"path":"x"}});
    let prompt = json!({"hook_event_name":"UserPromptSubmit","prompt":"hello"});
    assert!(
        f.hook("a", json!({"hook_event_name":"SessionStart"}))
            .contains("First")
    );
    assert!(f.hook("a", edit.clone()).contains("RULE"));
    assert!(f.hook("a", prompt.clone()).is_empty());
    f.file(command, "---\ndescription: Second\n---\nnew");
    assert!(f.hook("a", prompt.clone()).contains("Second"));
    f.file(command, "---\ndescription: Second\n---\nnewer");
    assert!(
        f.hook(
            "a",
            json!({"hook_event_name":"UserPromptSubmit","prompt":"claude:hello"})
        )
        .contains("newer")
    );
    fs::remove_file(f.0.join(command)).unwrap();
    assert!(f.hook("a", prompt).contains("No items"));
    f.hook(
        "a",
        json!({"hook_event_name":"SessionStart","source":"resume"}),
    );
    assert!(f.hook("a", edit).is_empty());
    assert!(f.hook("a",json!({"hook_event_name":"PreToolUse","tool_name":"Bash","tool_input":{"command":"FOO=bar"}})).is_empty());
}

#[cfg(unix)]
#[test]
fn symlinked_project_ancestors_and_catalog_entries_are_ignored() {
    use std::os::unix::fs::symlink;
    let f = Fixture::new();
    f.file("outside/.claude/commands/leak.md", "SECRET");
    f.file("outside/.claude/rules/leak.md", "SECRET");
    symlink(f.0.join("outside"), f.0.join("a/link")).unwrap();
    symlink(f.0.join("outside/.claude"), f.0.join("b/.claude")).unwrap();
    f.file("a/.claude/commands/safe.md", "OK");
    symlink(
        f.0.join("outside/.claude/commands/leak.md"),
        f.0.join("a/.claude/commands/leak.md"),
    )
    .unwrap();
    for repo in ["a", "b"] {
        assert!(
            !f.hook(repo, json!({"hook_event_name":"SessionStart"}))
                .contains("leak")
        );
        assert!(f.hook(repo,json!({"hook_event_name":"PreToolUse","tool_name":"Edit","tool_input":{"path":"link/file"}})).is_empty());
    }
}

#[test]
fn inspection_respects_nested_git_boundaries_and_does_not_create_state() {
    let f = Fixture::new();
    f.file(
        "a/.claude/commands/team/test.md",
        "---\ndescription:\n  Test command\n---\nCheck",
    );
    f.file(
        "a/sub/.claude/rules/check.md",
        "---\npaths: **/*.rs\n---\nrule",
    );
    let list = f
        .command("a/sub")
        .args(["list", "--json"])
        .output()
        .unwrap();
    let items: Value = serde_json::from_slice(&list.stdout).unwrap();
    assert_eq!(items[0]["name"], "team/test");
    assert_eq!(items[0]["description"], "Test command");
    let show = f
        .command("a/sub")
        .args(["show", "team/test", "one", "two"])
        .output()
        .unwrap();
    assert_eq!(show.stdout, b"Check\n\nArguments: one two\n");
    let rules = f
        .command("a")
        .args(["rules", "sub/app.rs"])
        .output()
        .unwrap();
    assert!(
        String::from_utf8(rules.stdout)
            .unwrap()
            .trim_end()
            .ends_with("check.md")
    );
    f.file("a/sub/.git", "gitdir: somewhere");
    assert_eq!(
        f.command("a/sub")
            .args(["list", "--json"])
            .output()
            .unwrap()
            .stdout,
        b"[]\n"
    );
    assert!(!f.0.join("cache").exists());
}

#[test]
fn malformed_hook_input_fails_open_and_large_globs_do_not_hide_valid_rules() {
    let f = Fixture::new();
    let mut child = f
        .command("a")
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"{bad").unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success() && output.stdout.is_empty() && !output.stderr.is_empty());
    f.file(
        "a/.claude/rules/invalid.md",
        &format!("---\npaths: {}\n---\nBAD", "{a,b}".repeat(120)),
    );
    f.file("a/.claude/rules/ok.md", "OK");
    let context=f.hook("a",json!({"hook_event_name":"PreToolUse","tool_name":"Edit","tool_input":{"file_path":"file"}}));
    assert!(context.contains("OK") && !context.contains("BAD"));
}

#[test]
fn plugin_matches_package_and_hook_contract() {
    let manifest: Value =
        serde_json::from_str(include_str!("../plugin/.codex-plugin/plugin.json")).unwrap();
    assert_eq!(manifest["name"], env!("CARGO_PKG_NAME"));
    assert_eq!(manifest["version"], env!("CARGO_PKG_VERSION"));
    let hooks: Value = serde_json::from_str(include_str!("../plugin/hooks/hooks.json")).unwrap();
    assert_eq!(
        hooks["hooks"]["PreToolUse"][0]["matcher"],
        "^(Bash|apply_patch|Edit|Write|MultiEdit)$"
    );
    for event in [
        "PreToolUse",
        "SessionStart",
        "UserPromptSubmit",
        "SessionEnd",
        "PostCompact",
    ] {
        assert_eq!(
            hooks["hooks"][event][0]["hooks"][0]["command"],
            "codex-claude-context hook"
        );
    }
}
