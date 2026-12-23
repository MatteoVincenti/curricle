//! Documents are parsed in a child process with a memory budget and a deadline. A hostile file can exhaust the
//! memory or the stack, and no library can catch that from inside.

use std::alloc::{GlobalAlloc, Layout, System};
use std::io::{Read, Write};
use std::process::{Command, ExitCode, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::{Duration, Instant};

use curricle_core::document::Extracted;
use curricle_ingest::{Error, Limits};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::out::{Exit, Failure, Result};

const COMMAND: &str = "__parse";
const MEMORY: usize = 768 << 20;
const DEADLINE: Duration = Duration::from_secs(45);
/// More than any text that the limits let through, with its layout.
const MAX_REPLY: u64 = 64 << 20;
/// How the child ends when a document needs more memory than its budget.
const OVER_BUDGET: i32 = 9;

/// Counts the bytes in use. `setrlimit` does not bound memory on macOS, so the budget is enforced here.
struct Budget;

static USED: AtomicUsize = AtomicUsize::new(0);
static LIMIT: AtomicUsize = AtomicUsize::new(usize::MAX);

#[global_allocator]
static ALLOCATOR: Budget = Budget;

// SAFETY: this is the signature of the C library, and the function only ends the process.
#[allow(unsafe_code, reason = "the only way out that runs nothing else and needs no memory")]
unsafe extern "C" {
    safe fn _exit(code: i32) -> !;
}

// SAFETY: every call is forwarded to the system allocator with the same layout, or does not return.
#[allow(unsafe_code, reason = "a global allocator cannot be written without it")]
unsafe impl GlobalAlloc for Budget {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if USED.fetch_add(layout.size(), Relaxed).saturating_add(layout.size()) > LIMIT.load(Relaxed) {
            // Only a child has a limit. Without memory the standard library would abort, and macOS and Windows
            // keep a crash report of each process that aborts: one for every document that is refused.
            _exit(OVER_BUDGET);
        }
        // SAFETY: the caller upholds the contract of `alloc`.
        let block = unsafe { System.alloc(layout) };
        if block.is_null() {
            USED.fetch_sub(layout.size(), Relaxed);
        }
        block
    }

    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        // SAFETY: `block` came from `System.alloc` with this layout.
        unsafe { System.dealloc(block, layout) };
        USED.fetch_sub(layout.size(), Relaxed);
    }
}

#[derive(Serialize, Deserialize)]
enum Reply<T> {
    Done(T),
    Failed { code: String, message: String },
}

/// Allow this many more bytes in this process than are in use now.
fn budget(more: usize) {
    LIMIT.store(USED.load(Relaxed).saturating_add(more), Relaxed);
}

/// The child's side: read a document from stdin and answer on stdout. `None` in every other process.
pub(crate) fn serve() -> Option<ExitCode> {
    // `args` would panic on an argument that is not Unicode, before `clap` can refuse it.
    let mut args = std::env::args_os().skip(1);
    if args.next()? != COMMAND {
        return None;
    }
    let mut text = || args.next().unwrap_or_default().to_string_lossy().into_owned();
    let (mode, name) = (text(), text());
    budget(MEMORY);
    let limits = Limits::default();
    let mut bytes = Vec::new();
    let read = std::io::stdin().lock().take(limits.max_bytes as u64 + 1).read_to_end(&mut bytes);
    let reply = match (read, mode.as_str()) {
        (Err(e), _) => encode::<()>(Err(Error::Corrupt(e.to_string()))),
        (Ok(_), "second") => encode(curricle_ingest::second_reader(&bytes, &limits)),
        (Ok(_), _) => encode(curricle_ingest::read(&name, &bytes, &limits)),
    };
    let sent = std::io::stdout().lock().write_all(&reply);
    Some(if sent.is_ok() { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

fn encode<T: Serialize>(result: std::result::Result<T, Error>) -> Vec<u8> {
    let reply = match result {
        Ok(value) => Reply::Done(value),
        Err(e) => Reply::Failed { code: e.code().into(), message: e.to_string() },
    };
    serde_json::to_vec(&reply).unwrap_or_default()
}

/// Read a document in reading order.
pub(crate) fn read(name: &str, bytes: &[u8]) -> Result<Extracted> {
    ask("read", name, bytes)
}

/// Read a PDF with the independent reader.
pub(crate) fn second(bytes: &[u8]) -> Result<String> {
    ask("second", "", bytes)
}

fn ask<T: DeserializeOwned>(mode: &str, name: &str, bytes: &[u8]) -> Result<T> {
    let mut command = Command::new(std::env::current_exe()?);
    command
        .args([COMMAND, mode, name])
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if let Some(root) = std::env::var_os("SystemRoot") {
        command.env("SystemRoot", root);
    }
    exchange(command, bytes, DEADLINE)
}

/// Run a child, give it the bytes and take its answer, unless it dies or takes too long.
fn exchange<T: DeserializeOwned>(mut command: Command, bytes: &[u8], deadline: Duration) -> Result<T> {
    let refuse = |code: &str, message: &str| Failure::new(Exit::Input, code, message);
    let mut child = command.spawn()?;
    let (stdin, stdout) = (child.stdin.take(), child.stdout.take());
    let (reply, status) = std::thread::scope(|scope| {
        scope.spawn(move || {
            // The child stops reading when the file is too large; the error it reports is the useful one.
            let _ = stdin.map(|mut pipe| pipe.write_all(bytes));
        });
        let reader = scope.spawn(move || {
            let mut reply = Vec::new();
            let _ = stdout.map(|pipe| pipe.take(MAX_REPLY).read_to_end(&mut reply));
            reply
        });
        let started = Instant::now();
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break Some(status),
                Ok(None) if started.elapsed() < deadline && !reader.is_finished() => {
                    std::thread::sleep(Duration::from_millis(5))
                }
                // The reply is complete, or the time is over.
                Ok(None) if reader.is_finished() && started.elapsed() < deadline => break child.wait().ok(),
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
            }
        };
        (reader.join().unwrap_or_default(), status)
    });
    let Some(status) = status else { return Err(refuse("timeout", "reading the document took too long")) };
    match serde_json::from_slice(&reply) {
        Ok(Reply::Done(value)) => Ok(value),
        Ok(Reply::Failed { code, message }) => Err(refuse(&code, &message)),
        Err(_) if status.code() == Some(OVER_BUDGET) => {
            Err(refuse("limit_exceeded", "the document needs more memory than allowed"))
        }
        Err(_) if !status.success() => Err(refuse("limit_exceeded", "the document crashes its reader")),
        Err(e) => Err(refuse("corrupt", &e.to_string())),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::print_stdout, reason = "test code")]
mod tests {
    use super::*;

    /// Set only for the child of a test, so that the helpers below do nothing in a normal run.
    const ROLE: &str = "CURRICLE_TEST_CHILD";

    fn playing(role: &str) -> bool {
        std::env::var(ROLE).is_ok_and(|r| r == role)
    }

    /// This test binary again, running one helper as if it were the child.
    fn child(helper: &str) -> Command {
        let mut c = Command::new(std::env::current_exe().unwrap());
        c.args([&format!("child::tests::{helper}"), "--exact", "--nocapture"])
            .env(ROLE, helper)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        c
    }

    #[test]
    fn hungry() {
        if playing("hungry") {
            budget(16 << 20);
            std::hint::black_box(vec![1u8; 64 << 20]);
            println!("the budget let it through");
        }
    }

    #[test]
    fn sleeping() {
        if playing("sleeping") {
            std::thread::sleep(Duration::from_secs(20));
        }
    }

    #[test]
    fn a_child_over_its_memory_budget_is_refused_and_the_parent_goes_on() {
        let error = exchange::<String>(child("hungry"), b"", DEADLINE).unwrap_err();
        assert_eq!((error.exit, error.code.as_str()), (Exit::Input, "limit_exceeded"), "{}", error.message);
    }

    #[test]
    fn a_child_over_its_memory_budget_ends_without_a_crash() {
        let ended = child("hungry").output().unwrap();
        // A process that aborts ends with a signal or with a code of the system.
        assert_eq!(ended.status.code(), Some(OVER_BUDGET));
        assert!(!String::from_utf8_lossy(&ended.stdout).contains("let it through"));
    }

    #[test]
    fn a_child_over_its_deadline_is_killed() {
        let started = Instant::now();
        let error = exchange::<String>(child("sleeping"), b"", Duration::from_millis(300)).unwrap_err();
        assert_eq!((error.exit, error.code.as_str()), (Exit::Input, "timeout"), "{}", error.message);
        assert!(started.elapsed() < Duration::from_secs(10));
    }
}
