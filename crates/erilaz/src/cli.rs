//! The command line.

use erilaz_capability::Grants;
use erilaz_runtime::Budget;

/// What a run is given at launch.
#[derive(Clone, Debug, Default)]
pub struct Launch {
    /// The grants.
    pub grants: Grants,
    /// The budget.
    pub budget: Budget,
}

/// What a command line asks for.
#[derive(Clone, Debug)]
pub enum Command {
    /// Print the help.
    Help,
    /// Print the version.
    Version,
    /// Run a script.
    Run {
        /// The script.
        file: String,
        /// Its arguments.
        args: Vec<String>,
        /// Its grants and its budget.
        launch: Launch,
    },
    /// Check a script.
    Check {
        /// The script.
        file: String,
        /// List the grants it can use.
        grants: bool,
    },
    /// Format scripts.
    Fmt {
        /// Files and directories.
        paths: Vec<String>,
        /// Only say which files would change.
        check: bool,
        /// Write the ASCII form.
        ascii: bool,
    },
    /// Start the REPL.
    Repl {
        /// Its grants and its budget.
        launch: Launch,
    },
}

/// The short form, after a wrong command line.
pub const USAGE: &str = "\
usage: erilaz run [grants] <file.erz> [arguments]
       erilaz check [--grants] <file.erz>
       erilaz fmt [--check] [--ascii] <paths>
       erilaz repl [grants]
       erilaz help
";

/// The help.
pub const HELP: &str = "\
Erilaz, a statically typed language written in Norse runes.

usage: erilaz run [grants] <file.erz> [arguments]
           check a script, then run it
       erilaz check [--grants] <file.erz>
           check a script and run nothing; list the grants it can use
       erilaz fmt [--check] [--ascii] <paths>
           write scripts in their canonical form, in runes or in ASCII
       erilaz repl [grants]
           read, check and run one entry at a time

grants (a script has none by default):
       --allow-read=<path>    read a file, or the files under a directory
       --allow-write=<path>   write a file, or the files under a directory
       --allow-env=<NAME>     read one variable of the environment

budget (none by default):
       --max-steps=<n>        how many expressions a run may evaluate
       --max-memory=<bytes>   how much its values may hold

exit codes: 0 success, 1 wrong command line, 2 the script has an error and did
not run, 3 runtime error, 4 no grant, 5 not formatted, 6 a bug in erilaz
";

/// Read a command line, without the name of the program.
pub fn parse(args: Vec<String>) -> Result<Command, String> {
    let mut args = args.into_iter();
    let Some(command) = args.next() else {
        return Err("no command".to_string());
    };
    let rest: Vec<String> = args.collect();
    match command.as_str() {
        "help" | "--help" | "-h" => Ok(Command::Help),
        "version" | "--version" | "-V" => Ok(Command::Version),
        "run" => {
            let mut launch = Launch::default();
            let mut rest = rest.into_iter();
            // Flags come before the script. What comes after it belongs to the script.
            for arg in rest.by_ref() {
                if !arg.starts_with("--") {
                    return Ok(Command::Run {
                        file: arg,
                        args: rest.collect(),
                        launch,
                    });
                }
                launch_flag(&arg, &mut launch)?;
            }
            Err("`run` needs a file".to_string())
        }
        "repl" => {
            let mut launch = Launch::default();
            for arg in &rest {
                launch_flag(arg, &mut launch)?;
            }
            Ok(Command::Repl { launch })
        }
        "check" => {
            let (flags, files) = split(rest, &["--grants"])?;
            match <[String; 1]>::try_from(files) {
                Ok([file]) => Ok(Command::Check {
                    file,
                    grants: !flags.is_empty(),
                }),
                Err(_) => Err("`check` needs one file".to_string()),
            }
        }
        "fmt" => {
            let (flags, paths) = split(rest, &["--check", "--ascii"])?;
            if paths.is_empty() {
                return Err("`fmt` needs a file or a directory".to_string());
            }
            Ok(Command::Fmt {
                paths,
                check: flags.iter().any(|f| f == "--check"),
                ascii: flags.iter().any(|f| f == "--ascii"),
            })
        }
        other => Err(format!("there is no command {}", quoted(other))),
    }
}

/// An argument as a message quotes it.
fn quoted(s: &str) -> String {
    format!("`{}`", erilaz_core::escape_for_echo(s))
}

fn split(args: Vec<String>, known: &[&str]) -> Result<(Vec<String>, Vec<String>), String> {
    let (flags, files): (Vec<String>, Vec<String>) =
        args.into_iter().partition(|a| a.starts_with("--"));
    match flags.iter().find(|f| !known.contains(&f.as_str())) {
        Some(flag) => Err(format!("unknown flag {}", quoted(flag))),
        None => Ok((flags, files)),
    }
}

fn launch_flag(arg: &str, launch: &mut Launch) -> Result<(), String> {
    let (name, value) = match arg.split_once('=') {
        Some((name, value)) => (name, value),
        None => (arg, ""),
    };
    let number = || {
        value
            .bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| value.parse::<u64>().ok())
            .flatten()
            .filter(|n| *n > 0)
            .ok_or_else(|| format!("`{name}` needs a decimal number from 1 up"))
    };
    match name {
        "--allow-read" => launch.grants.allow_read(value),
        "--allow-write" => launch.grants.allow_write(value),
        "--allow-env" => launch.grants.allow_env(value),
        "--max-steps" => {
            launch.budget.steps = Some(number()?);
            Ok(())
        }
        "--max-memory" => {
            launch.budget.memory = Some(number()?);
            Ok(())
        }
        _ => Err(format!("unknown flag {}", quoted(arg))),
    }
}
