#![forbid(unsafe_code)]
#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::unreachable,
        clippy::todo,
        clippy::unimplemented,
        clippy::indexing_slicing,
        clippy::arithmetic_side_effects,
        clippy::string_slice
    )
)]
//! The `erilaz` command: run, check and format scripts, and the REPL.
//!
//! Every stage runs on the thread with the stack of the host, which [`main`] starts.

pub mod cli;
mod fmt;
mod repl;
mod run;

use std::io::{IsTerminal, Write};

use erilaz_core::diag::render;
use erilaz_core::{Diagnostic, SourceFile, with_host_stack};

/// The exit codes of `SPEC.md` 15.3.
pub mod exit {
    /// Success.
    pub const OK: i32 = 0;
    /// Wrong command line, or an input file that could not be read.
    pub const USAGE: i32 = 1;
    /// The program has a diagnostic and did not run.
    pub const SOURCE: i32 = 2;
    /// Runtime error.
    pub const RUNTIME: i32 = 3;
    /// Privilege denied.
    pub const DENIED: i32 = 4;
    /// `fmt --check` found a file that is not formatted.
    pub const UNFORMATTED: i32 = 5;
    /// Internal error.
    pub const INTERNAL: i32 = 6;
}

/// Do what a command line asks, and give the exit code.
pub fn main(args: Vec<String>) -> i32 {
    let command = match cli::parse(args) {
        Ok(command) => command,
        Err(message) => {
            complain(&format!("erilaz: {message}\n\n{}", cli::USAGE));
            return exit::USAGE;
        }
    };
    with_host_stack(move || match command {
        cli::Command::Help => say(cli::HELP),
        cli::Command::Version => say(&format!("erilaz {}\n", env!("CARGO_PKG_VERSION"))),
        cli::Command::Run { file, args, launch } => run::run(&file, args, launch),
        cli::Command::Check { file, grants } => run::check(&file, grants),
        cli::Command::Fmt {
            paths,
            check,
            ascii,
        } => fmt::fmt(&paths, check, ascii),
        cli::Command::Repl { launch } => repl::repl(launch),
    })
    .unwrap_or_else(|failure| {
        complain(&format!("error: {}\n", failure.diagnostic().message));
        exit::INTERNAL
    })
}

/// Write to stdout. A reader that is gone is no error.
fn say(text: &str) -> i32 {
    let _ = std::io::stdout().write_all(text.as_bytes());
    exit::OK
}

fn complain(text: &str) {
    let _ = std::io::stderr().write_all(text.as_bytes());
}

/// Print diagnostics to stderr.
fn report(file: &SourceFile, diags: &[Diagnostic]) {
    complain(&render(file, diags));
}

/// The streams of the process.
fn streams() -> erilaz_runtime::Io {
    let out = std::io::stdout();
    let out: Box<dyn Write> = if out.is_terminal() {
        Box::new(out)
    } else {
        Box::new(std::io::BufWriter::with_capacity(1 << 16, out))
    };
    erilaz_runtime::Io {
        out,
        err: Box::new(std::io::stderr()),
        input: Box::new(std::io::BufReader::new(std::io::stdin())),
    }
}
