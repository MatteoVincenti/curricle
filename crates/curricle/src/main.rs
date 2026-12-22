//! `curricle`: the command line of the engine. See `docs/cli-contract.md`.

mod child;
mod cli;
mod files;
mod import;
mod inspect;
mod install;
mod out;
mod package;
mod person;
mod steps;
mod workspace;

use std::process::ExitCode;

fn main() -> ExitCode {
    if let Some(code) = child::serve() {
        return code;
    }
    cli::run()
}
