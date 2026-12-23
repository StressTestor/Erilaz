//! `erilaz repl` (SPEC 17).

use std::io::{BufRead, Write};
use std::rc::Rc;

use erilaz_checker::types::{Spelling, type_text};
use erilaz_checker::{Session, Type, check};
use erilaz_core::runes::{ident_text, keys_to_runes};
use erilaz_core::{Diagnostic, SourceFile, Style};
use erilaz_fmt::format_chunk;
use erilaz_lexer::{Token, lex};
use erilaz_runtime::{Interp, Stop, printable};
use erilaz_syntax::{Chunk, parse_chunk};

use crate::cli::Launch;
use crate::{exit, report, streams};

const PROMPT: &str = "erilaz> ";
const MORE: &str = "   ...> ";
const COMMANDS: &str = "\
:help       list the commands
:quit, :q   leave the REPL
:type e     print the type of e without running it
:bindings   list the top-level bindings with their types
:grants     list the active grants
:ascii      switch the echo and the values between runes and ASCII
";

struct Repl {
    interp: Interp,
    session: Session,
    grants: Vec<String>,
    entries: usize,
}

/// Read entries until the input ends or `:quit`.
pub fn repl(launch: Launch) -> i32 {
    let grants = launch
        .grants
        .list()
        .into_iter()
        .map(|(access, what)| format!("{}={what}", access.flag()))
        .collect();
    let mut repl = Repl {
        interp: Interp::new(streams(), launch.grants, Vec::new(), launch.budget),
        session: Session::default(),
        grants,
        entries: 0,
    };
    let name = keys_to_runes("erilaz").unwrap_or_default();
    repl.say(&format!(
        "{name} erilaz {}  (:help lists the commands)\n",
        env!("CARGO_PKG_VERSION")
    ));
    let mut entry: Vec<u8> = Vec::new();
    loop {
        repl.say(if entry.is_empty() { PROMPT } else { MORE });
        let _ = repl.interp.io.out.flush();
        let before = entry.len();
        let read = repl.interp.io.input.read_until(b'\n', &mut entry);
        let ended = !matches!(read, Ok(n) if n > 0);
        if ended {
            repl.say("\n");
        }
        if before == 0
            && let Some(command) = std::str::from_utf8(&entry)
                .ok()
                .and_then(|e| e.trim().strip_prefix(':'))
        {
            if matches!(command, "quit" | "q") {
                break;
            }
            let command = command.to_string();
            repl.command(&command);
            entry.clear();
        } else if let Some(code) = repl.entry(&mut entry, ended) {
            let _ = repl.interp.io.out.flush();
            return code;
        }
        if ended {
            break;
        }
    }
    let _ = repl.interp.io.out.flush();
    exit::OK
}

impl Repl {
    fn say(&mut self, text: &str) {
        let _ = self.interp.io.out.write_all(text.as_bytes());
    }

    fn file(&self, entry: &[u8]) -> Rc<SourceFile> {
        SourceFile::new(
            &format!("entry{}", self.entries),
            &String::from_utf8_lossy(entry),
        )
    }

    fn report(&mut self, file: &SourceFile, diags: &[Diagnostic]) {
        let _ = self.interp.io.out.flush();
        report(file, diags);
    }

    /// Run what was read, unless it goes on. Gives an exit code when the session ends.
    fn entry(&mut self, entry: &mut Vec<u8>, ended: bool) -> Option<i32> {
        let parsed = lex(entry).and_then(|tokens| Ok((parse_chunk(&tokens)?, tokens)));
        let (chunk, tokens) = match parsed {
            Err(d) if d.incomplete && !ended => return None,
            Err(d) => {
                self.entries = self.entries.saturating_add(1);
                self.report(&self.file(entry), &[d]);
                entry.clear();
                return None;
            }
            Ok(parsed) => parsed,
        };
        let source = std::mem::take(entry);
        if chunk.tops.is_empty() && chunk.tail.is_none() {
            return None;
        }
        self.entries = self.entries.saturating_add(1);
        self.echo(&source, &chunk, &tokens);
        let file = self.file(&source);
        let before = self.session.clone();
        let program = match check(&mut self.session, &chunk) {
            Ok(program) => program,
            Err(diags) => {
                self.report(&file, &diags);
                return None;
            }
        };
        let bindings: Vec<(Rc<str>, u32, Type)> = program
            .bindings
            .iter()
            .filter_map(|(n, id, ty)| Some((Rc::clone(n), *id, program.types.get(*ty)?.clone())))
            .collect();
        let defs = Rc::new(self.session.defs.clone());
        match self.interp.run(program, file, defs) {
            Ok(tail) => {
                for (name, id, ty) in bindings {
                    let value = self.interp.global(id);
                    let shown = self.shown(&value);
                    let (name, ty) = (ident_text(&name, self.interp.style), self.spelled(&ty));
                    self.say(&format!("{name}: {ty} = {shown}\n"));
                }
                if let Some((value, ty)) = tail {
                    let (shown, ty) = (self.shown(&value), self.spelled(&ty));
                    self.say(&format!("{shown} : {ty}\n"));
                }
                None
            }
            Err(Stop::Exit(code)) => Some(code),
            Err(stop) => {
                self.session = before;
                let _ = crate::run::finish(&mut self.interp, stop);
                None
            }
        }
    }

    fn shown(&self, value: &erilaz_runtime::Value) -> String {
        self.interp
            .show(value)
            .map_or_else(|| "(too long to print)".to_string(), |s| printable(&s))
    }

    fn spelled(&self, ty: &Type) -> String {
        type_text(ty, &self.session.defs, Spelling::Source(self.interp.style))
    }

    /// Show an entry that was typed in ASCII in runes. In `:ascii` mode it is not shown.
    fn echo(&mut self, source: &[u8], chunk: &Chunk, tokens: &[Token]) {
        let ascii = tokens.iter().any(|t| t.ascii);
        if !ascii || self.interp.style == Style::Ascii {
            return;
        }
        if let Ok(runes) = format_chunk(source, chunk, tokens, false) {
            self.say(&runes);
            if !runes.ends_with('\n') {
                self.say("\n");
            }
        }
    }

    fn command(&mut self, command: &str) {
        let (name, rest) = command.split_once(' ').unwrap_or((command, ""));
        match name {
            "help" => self.say(COMMANDS),
            "type" => self.type_of(rest),
            "bindings" => {
                let lines: String = self
                    .session
                    .bindings()
                    .iter()
                    .map(|(name, ty)| {
                        format!(
                            "{}: {}\n",
                            ident_text(name, self.interp.style),
                            self.spelled(ty)
                        )
                    })
                    .collect();
                self.say(if lines.is_empty() { "none\n" } else { &lines });
            }
            "grants" if self.grants.is_empty() => self.say("none\n"),
            "grants" => {
                let list = self.grants.join("\n");
                self.say(&format!("{}\n", printable(&list)));
            }
            "ascii" => {
                self.interp.style = match self.interp.style {
                    Style::Rune => Style::Ascii,
                    Style::Ascii => Style::Rune,
                };
            }
            _ => self.say("there is no such command; :help lists them\n"),
        }
    }

    fn type_of(&mut self, source: &str) {
        let file = SourceFile::new("type", source);
        let mut session = self.session.clone();
        let checked = lex(source.as_bytes())
            .and_then(|tokens| parse_chunk(&tokens))
            .map_err(|d| vec![d])
            .and_then(|chunk| check(&mut session, &chunk));
        match checked {
            Err(diags) => self.report(&file, &diags),
            Ok(program) => match program
                .tail
                .and_then(|(_, ty)| program.types.get(ty).cloned())
            {
                Some(ty) => {
                    let ty = self.spelled(&ty);
                    self.say(&format!("{ty}\n"));
                }
                None => self.say("this is not an expression\n"),
            },
        }
    }
}
