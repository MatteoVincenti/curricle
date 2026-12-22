//! What the hooks of Claude Code call. A hook reads JSON on stdin; exit code 2 sends its message to the agent.

use std::io::Read as _;
use std::path::Path;
use std::process::ExitCode;

use serde_json::Value;

use crate::{check, output, root, text};

pub(crate) fn run(event: &str) -> ExitCode {
    let mut input = String::new();
    let _ = std::io::stdin().read_to_string(&mut input);
    let input: Value = serde_json::from_str(&input).unwrap_or_default();
    match event {
        "format" => format(&input),
        "stop" => stop(&input),
        _ => ExitCode::SUCCESS,
    }
}

/// Format the file that was just written. A file that does not parse yet is left alone.
fn format(input: &Value) -> ExitCode {
    let path = input["tool_input"]["file_path"].as_str().unwrap_or_default();
    if Path::new(path).extension().is_some_and(|e| e == "rs") && Path::new(path).starts_with(root()) {
        let _ = output("rustfmt", &["--edition", "2024", path]);
    }
    ExitCode::SUCCESS
}

/// Check the changes before the agent says that it is done. Only once per turn, or it would never end.
fn stop(input: &Value) -> ExitCode {
    let clean = text("git", &["status", "--porcelain"]).is_ok_and(|s| s.trim().is_empty());
    if input["stop_hook_active"] == true || clean {
        return ExitCode::SUCCESS;
    }
    match check::run(true) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!(
                "The changes do not pass `cargo xtask check --changed`. Correct them, or say why they stay.\n{message}"
            );
            ExitCode::from(2)
        }
    }
}
