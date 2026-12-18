use std::env;
use std::io::{self, Read};
use std::process;

fn main() {
    let name = env!("CARGO_BIN_NAME");
    let args = env::args().skip(1).collect::<Vec<_>>();
    let first = args.first();
    let extra = args.get(1);
    match (first.map(String::as_str), extra) {
        (Some("--self-test"), None) => {
            match codex_claude_context::run_self_test() {
                Ok(()) => println!("{name} self-test passed"),
                Err(error) => {
                    eprintln!("[{name}] self-test failed: {error}");
                    process::exit(1);
                }
            }
            return;
        }
        (Some("--version" | "-V"), None) => {
            println!("{name} {}", env!("CARGO_PKG_VERSION"));
            return;
        }
        (Some("--help" | "-h"), None) => {
            println!(
                "{name} {}\n\nUsage: {name} [hook | list [--json | --model] | read NAME | show NAME [ARGS...] | rules PATH... | --help | --version | --self-test]\n\nReads a Codex hook payload from stdin and writes hook output to stdout.",
                env!("CARGO_PKG_VERSION")
            );
            return;
        }
        (Some("list" | "read" | "show" | "rules"), _) => {
            match codex_claude_context::inspect(&args) {
                Ok(text) => println!("{text}"),
                Err(error) => {
                    eprintln!("{name}: {error}");
                    process::exit(1)
                }
            }
            return;
        }
        (None, None) | (Some("hook"), None) => {}
        _ => {
            eprintln!("{name}: invalid arguments; use --help");
            process::exit(2);
        }
    }

    // Fail open: a context-injection hook must never block the developer's
    // tool call, so a runtime error is reported on stderr and the process
    // still exits 0. CLI validation and self-test failures may exit nonzero.
    if let Err(error) = run_cli() {
        eprintln!("[{name}] {error}");
    }
}

/// Read the hook payload from stdin, run the hook, and print any output JSON.
fn run_cli() -> Result<(), String> {
    let mut text = String::new();
    io::stdin()
        .take(4 * 1024 * 1024 + 1)
        .read_to_string(&mut text)
        .map_err(|error| format!("failed to read stdin: {error}"))?;

    if text.len() > 4 * 1024 * 1024 {
        return Err("hook payload exceeds 4 MiB".into());
    }
    if let Some(rendered) = codex_claude_context::run(&text)? {
        println!("{rendered}");
    }

    Ok(())
}
