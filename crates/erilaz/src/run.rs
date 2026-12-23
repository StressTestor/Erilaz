//! `erilaz run` and `erilaz check`.

use std::io::Write;
use std::path::Path;
use std::rc::Rc;

use erilaz_capability::tool::read_source;
use erilaz_checker::ir::{GrantArg, Program};
use erilaz_checker::tables::Grant;
use erilaz_checker::{Session, check as check_types};
use erilaz_core::limits::MAX_SOURCE_BYTES;
use erilaz_core::{Code, SourceFile};
use erilaz_runtime::{Interp, Stop, quote};
use erilaz_syntax::lex_and_parse;

use crate::cli::Launch;
use crate::{complain, exit, report, say, streams};

/// Read, parse and check a script. What is wrong with it is printed, and the exit code
/// for it given.
fn load(name: &str) -> Result<(Rc<SourceFile>, Session, Program), i32> {
    let bytes = read_source(Path::new(name), MAX_SOURCE_BYTES).map_err(|e| {
        let name = erilaz_core::escape_for_echo(name);
        complain(&format!("erilaz: cannot read `{name}`: {e}\n"));
        exit::USAGE
    })?;
    let file = SourceFile::new(name, &String::from_utf8_lossy(&bytes));
    let chunk = lex_and_parse(&bytes).map_err(|d| {
        report(&file, &[d]);
        exit::SOURCE
    })?;
    let mut session = Session::default();
    match check_types(&mut session, &chunk) {
        Ok(program) => Ok((file, session, program)),
        Err(diags) => {
            report(&file, &diags);
            Err(exit::SOURCE)
        }
    }
}

/// Check a script and run it.
pub fn run(name: &str, args: Vec<String>, launch: Launch) -> i32 {
    let (file, session, program) = match load(name) {
        Ok(loaded) => loaded,
        Err(code) => return code,
    };
    let mut interp = Interp::new(streams(), launch.grants, args, launch.budget);
    let result = interp.run(program, file, Rc::new(session.defs));
    let result = result.map(|_| ()).or_else(|stop| finish(&mut interp, stop));
    // What the program wrote last may still wait here.
    match (interp.io.out.flush(), result) {
        (_, Err(code)) => code,
        (Ok(()), Ok(())) => exit::OK,
        (Err(e), Ok(())) if e.kind() == std::io::ErrorKind::BrokenPipe => exit::OK,
        (Err(_), Ok(())) => {
            complain("error[E3008]: the output could not be written\n");
            exit::RUNTIME
        }
    }
}

/// Say why a program stopped, and give its exit code.
pub(crate) fn finish(interp: &mut Interp, stop: Stop) -> Result<(), i32> {
    let _ = interp.io.out.flush();
    match stop {
        Stop::Exit(code) => Err(code),
        Stop::Fail(failure) => {
            let code = match failure.diagnostic.code {
                Code::E4001 => exit::DENIED,
                Code::E6001 => exit::INTERNAL,
                _ => exit::RUNTIME,
            };
            report(&failure.file, std::slice::from_ref(&failure.diagnostic));
            Err(code)
        }
        Stop::Break | Stop::Continue | Stop::Return => {
            complain("error[E6001]: internal error: a jump left the program\n");
            Err(exit::INTERNAL)
        }
    }
}

/// Check a script, and list the grants it can use.
pub fn check(name: &str, grants: bool) -> i32 {
    let (file, _, program) = match load(name) {
        Ok(loaded) => loaded,
        Err(code) => return code,
    };
    if !grants {
        return exit::OK;
    }
    let mut uses = program.grants;
    uses.sort_by_key(|u| u.span.start);
    uses.dedup_by_key(|u| u.span);
    let rows: Vec<[String; 4]> = uses
        .iter()
        .map(|u| {
            let kind = match u.grant {
                Grant::Read => "read",
                Grant::Write => "write",
                _ => "env",
            };
            let pos = file.pos(u.span.start);
            let arg = match &u.arg {
                GrantArg::Literal(s) => quote(s),
                GrantArg::Computed => "not a literal".to_string(),
                GrantArg::NotCalled => "not called here".to_string(),
            };
            [
                kind.to_string(),
                format!("{}:{}:{}", file.name, pos.line, pos.col),
                format!("\\{}", u.builtin.keys()),
                arg,
            ]
        })
        .collect();
    let width = |f: fn(&[String; 4]) -> &String| {
        rows.iter().map(|r| f(r).chars().count()).max().unwrap_or(0)
    };
    let place = width(|[_, p, _, _]| p);
    let name = width(|[_, _, n, _]| n);
    let mut out = String::new();
    for [kind, p, n, arg] in &rows {
        out.push_str(&format!("{kind:<5}  {p:<place$}   {n:<name$}   {arg}\n"));
    }
    say(&out)
}
