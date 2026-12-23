//! Development tasks. One line when all is well, only the failures when it is not.
//!
//! `cargo xtask` prints the list. Complete logs are in `target/xtask/`.

#![allow(clippy::print_stdout, clippy::print_stderr, reason = "a program for the terminal")]

mod check;
mod dist;
mod docs;
mod generate;
mod hook;
mod privacy;
mod release;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Output};

pub(crate) type Result<T = ()> = std::result::Result<T, String>;

const HELP: &str = "\
cargo xtask check [--changed]   format, lints, tests, privacy, documents, generated files
cargo xtask generate            write docs/map.md, docs/schemas and the plugin again
cargo xtask new rule|adr NAME   start a writing rule or a decision record
cargo xtask eval                measure the engine on the fixtures, into docs/evaluation-results.md
cargo xtask licenses            write the notices of the linked libraries into dist/
cargo xtask package TARGET      archive and npm package of a program already built
cargo xtask assemble            npm launcher, bill of materials and checksums
cargo xtask privacy [--staged]  look for personal data and private paths
cargo xtask privacy --commits A..B   the same in the files and messages of those commits
cargo xtask privacy --pushed    the same in the commits that `git push` sends (for the pre-push hook)
cargo xtask hooks               install the Git hooks of this repository
cargo xtask release-check       versions, licences, notices and package contents";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args.as_slice() {
        ["check"] => check::run(false),
        ["check", "--changed"] => check::run(true),
        ["generate"] => generate::run(false),
        // The part of `check` that is not a cargo command of its own.
        ["verify"] => docs::run().and_then(|()| generate::run(true)),
        ["new", kind, name] => generate::new(kind, name),
        ["eval"] => generate::eval(),
        ["licenses"] => generate::licenses(),
        ["package", target] => dist::package(target),
        ["assemble"] => dist::npm().and_then(|()| dist::sbom()).and_then(|()| dist::checksums()),
        ["privacy"] => privacy::run(false),
        ["privacy", "--staged"] => privacy::run(true),
        ["privacy", "--commits", range] => privacy::range(range),
        ["privacy", "--pushed"] => privacy::pushed(),
        ["hooks"] => hooks(),
        ["release-check"] => release::run(),
        ["hook", event] => return hook::run(event),
        _ => {
            println!("{HELP}");
            return if args.is_empty() { ExitCode::SUCCESS } else { ExitCode::from(2) };
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

/// The root of the repository.
pub(crate) fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap_or(Path::new("."))
}

pub(crate) fn read(path: impl AsRef<Path>) -> Result<String> {
    let path = root().join(path);
    std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))
}

pub(crate) fn write(path: impl AsRef<Path>, text: &str) -> Result {
    let path = root().join(path);
    std::fs::create_dir_all(path.parent().unwrap_or(root()))
        .and_then(|()| std::fs::write(&path, text))
        .map_err(|e| format!("{}: {e}", path.display()))
}

pub(crate) fn output(program: &str, args: &[&str]) -> Result<Output> {
    Command::new(program).args(args).current_dir(root()).output().map_err(|e| format!("{program}: {e}"))
}

pub(crate) fn text(program: &str, args: &[&str]) -> Result<String> {
    let out = output(program, args)?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).into_owned())
    }
}

/// Files that Git tracks or would track.
pub(crate) fn files() -> Result<Vec<PathBuf>> {
    let list = text("git", &["ls-files", "-z", "--cached", "--others", "--exclude-standard"])?;
    let mut files: Vec<PathBuf> = list
        .split('\0')
        .filter(|f| !f.is_empty())
        .map(PathBuf::from)
        .filter(|f| root().join(f).is_file())
        .collect();
    files.sort();
    files.dedup();
    Ok(files)
}

fn hooks() -> Result {
    text("git", &["config", "core.hooksPath", ".githooks"])?;
    println!("Git now uses .githooks");
    Ok(())
}
