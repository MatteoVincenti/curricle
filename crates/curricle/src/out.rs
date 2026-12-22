//! What the program says and how it ends. Results go to stdout, everything else to stderr.
#![allow(clippy::print_stdout, clippy::print_stderr, reason = "the only module that writes to the streams")]

use std::fmt::Display;
use std::io::Write as _;
use std::process::ExitCode;

use curricle_core::ledger::Issue;
use serde::Serialize;
use serde_json::json;

/// Exit codes. They are part of the command contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Exit {
    Internal = 1,
    /// `clap` uses the same number.
    Usage = 2,
    /// The answer or the input breaks a rule. Correct it and try again.
    Refused = 3,
    /// The task belongs to an older state.
    Stale = 4,
    /// Only the person can go on, in a terminal.
    Person = 5,
    /// A check ran and did not pass.
    Check = 6,
    /// The workspace is missing, busy or damaged.
    Workspace = 7,
    /// A file or an address could not be read.
    Input = 8,
}

#[derive(Debug)]
pub(crate) struct Failure {
    pub exit: Exit,
    pub code: String,
    pub message: String,
    pub issues: Vec<Issue>,
}

pub(crate) type Result<T = ()> = std::result::Result<T, Failure>;

impl Failure {
    pub(crate) fn new(exit: Exit, code: &str, message: impl Display) -> Self {
        Self { exit, code: code.into(), message: message.to_string(), issues: Vec::new() }
    }

    pub(crate) fn issues(exit: Exit, code: &str, message: impl Display, issues: Vec<Issue>) -> Self {
        Self { issues, ..Self::new(exit, code, message) }
    }

    pub(crate) fn usage(message: impl Display) -> Self {
        Self::new(Exit::Usage, "usage", message)
    }
}

impl From<std::io::Error> for Failure {
    fn from(e: std::io::Error) -> Self {
        let code = match e.kind() {
            std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::ReadOnlyFilesystem => "read_only_fs",
            _ => "io",
        };
        Self::new(Exit::Internal, code, e)
    }
}

impl From<serde_json::Error> for Failure {
    fn from(e: serde_json::Error) -> Self {
        Self::new(Exit::Internal, "json", e)
    }
}

/// How to print.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Out {
    pub json: bool,
    pub quiet: bool,
    pub verbose: bool,
}

impl Out {
    /// The result of a command: `text` for people and agents, `value` for programs.
    pub(crate) fn result(self, text: impl Display, value: &impl Serialize) -> Result {
        if self.json {
            line(&serde_json::to_string(value)?);
        } else {
            line(clean(&text.to_string()).trim_end());
        }
        Ok(())
    }

    /// Something worth knowing that is not the result.
    pub(crate) fn note(self, text: impl Display) {
        if !self.quiet {
            eprintln!("{}", clean(&text.to_string()));
        }
    }

    pub(crate) fn debug(self, text: impl Display) {
        if self.verbose {
            eprintln!("curricle: {}", clean(&text.to_string()));
        }
    }

    pub(crate) fn failure(self, f: &Failure) -> ExitCode {
        if self.json {
            line(
                &json!({ "error": { "code": f.code, "message": f.message, "issues": f.issues } }).to_string(),
            );
        } else {
            let mut text = format!("error {}: {}", f.code, f.message);
            for i in &f.issues {
                text += &format!("\n- {} {}: {}", i.code, i.path, i.message);
            }
            eprintln!("{}", clean(&text));
        }
        ExitCode::from(f.exit as u8)
    }
}

/// A closed pipe is not an error worth a panic: `curricle profile | head`.
fn line(text: &str) {
    let mut stdout = std::io::stdout().lock();
    let _ = stdout
        .write_all(text.as_bytes())
        .and_then(|()| stdout.write_all(b"\n"))
        .and_then(|()| stdout.flush());
}

/// Documents are untrusted: their text must not drive the terminal.
pub(crate) fn clean(text: &str) -> String {
    text.chars().filter(|c| matches!(c, '\n' | '\t') || !c.is_control()).collect()
}

/// Ask on the terminal. The prompt goes to stderr, so that stdout holds only the result.
pub(crate) fn prompt(text: &str) -> Result<String> {
    eprint!("{}", clean(text));
    std::io::stderr().flush()?;
    let mut answer = String::new();
    if std::io::stdin().read_line(&mut answer)? == 0 {
        return Err(Failure::new(Exit::Person, "interrupted", "the input ended before an answer"));
    }
    Ok(answer.trim().to_string())
}
