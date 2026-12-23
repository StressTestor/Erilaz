//! No input takes the process down: random bytes, random tokens, damaged programs, and
//! programs at every limit give a result or a diagnostic.

mod common;

use std::io::{BufReader, sink};
use std::rc::Rc;

use common::{Dir, fails, prints, root, script};
use erilaz_capability::Grants;
use erilaz_checker::{Session, check};
use erilaz_core::limits::HOST_STACK_BYTES;
use erilaz_core::{Code, Rng, SourceFile};
use erilaz_runtime::{Budget, Interp, Io, Stop};
use erilaz_syntax::lex_and_parse;

/// How far a source gets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Reached {
    Parser,
    Checker,
    Interpreter,
    End,
}

/// Put a source through the whole pipeline on this thread, with a small budget and
/// without a grant.
fn pipeline(source: &[u8], budget: Budget) -> (Reached, Option<Code>) {
    let chunk = match lex_and_parse(source) {
        Ok(chunk) => chunk,
        Err(d) => return (Reached::Parser, Some(d.code)),
    };
    let mut session = Session::default();
    let program = match check(&mut session, &chunk) {
        Ok(program) => program,
        Err(diags) => {
            let text = String::from_utf8_lossy(source);
            erilaz_core::diag::render(&SourceFile::new("t", &text), &diags);
            return (Reached::Checker, diags.first().map(|d| d.code));
        }
    };
    let io = Io {
        out: Box::new(sink()),
        err: Box::new(sink()),
        input: Box::new(BufReader::new(&b"one\ntwo"[..])),
    };
    let mut interp = Interp::new(io, Grants::default(), Vec::new(), budget);
    let file = SourceFile::new("t", std::str::from_utf8(source).unwrap());
    match interp.run(program, file, Rc::new(session.defs)) {
        Ok(_) | Err(Stop::Exit(_)) => (Reached::End, None),
        Err(Stop::Fail(f)) => {
            assert_ne!(f.diagnostic.code, Code::E6001, "{:?}", f.diagnostic);
            (Reached::Interpreter, Some(f.diagnostic.code))
        }
        Err(other) => panic!("{other:?} left the program"),
    }
}

const SMALL: Budget = Budget {
    steps: Some(20_000),
    memory: Some(4_000_000),
};

fn on_stack<T: Send>(bytes: usize, f: impl FnOnce() -> T + Send) -> T {
    std::thread::scope(|s| {
        std::thread::Builder::new()
            .stack_size(bytes)
            .spawn_scoped(s, f)
            .unwrap()
            .join()
            .unwrap()
    })
}

#[test]
fn random_bytes_and_invalid_utf8_are_reported() {
    on_stack(HOST_STACK_BYTES, || {
        let mut rng = Rng::new(1);
        for _ in 0..5_000 {
            let n = rng.below(60);
            let bytes: Vec<u8> = (0..n).map(|_| rng.next_u64().to_le_bytes()[0]).collect();
            pipeline(&bytes, SMALL);
        }
    });
    let dir = Dir::new();
    dir.write("t.erz", b"\\println(\"\xff\");");
    let ran = dir.run(&["run", "t.erz"]);
    assert_eq!(ran.code, Some(2));
    assert!(ran.err.starts_with("error[E0001]"), "{}", ran.err);
}

/// The tokens of every example, to build damaged programs from.
fn corpus() -> Vec<Vec<String>> {
    let mut out = Vec::new();
    for dir in ["examples", "crates/erilaz/tests/ill_typed"] {
        for entry in std::fs::read_dir(root().join(dir)).unwrap() {
            let path = entry.unwrap().path();
            let name = path.to_str().unwrap();
            if !name.ends_with(".erz") || name.contains("too_complex") {
                continue;
            }
            let source = std::fs::read(&path).unwrap();
            let Ok(tokens) = erilaz_lexer::lex(&source) else {
                continue;
            };
            out.push(
                tokens
                    .iter()
                    .map(|t| {
                        let bytes = &source[t.span.start as usize..t.span.end as usize];
                        String::from_utf8(bytes.to_vec()).unwrap()
                    })
                    .collect(),
            );
        }
    }
    out
}

#[test]
fn damaged_programs_never_panic() {
    let seeds: u64 = std::env::var("ERILAZ_DAMAGE_SEEDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0)
        .max(20_000);
    let corpus = corpus();
    let all: Vec<&String> = corpus.iter().flatten().collect();
    // A name or a literal in the place of another keeps most programs grammatical, so
    // that the damage reaches the checker and the interpreter.
    let is_operand = |t: &str| {
        t.chars().count() > 1 && !t.is_ascii()
            || t.starts_with(['\\', '"', '`', '0', '1', '2', '3'])
    };
    let operands: Vec<&String> = all.iter().copied().filter(|t| is_operand(t)).collect();
    let mut counts = std::collections::BTreeMap::new();
    let results = on_stack(HOST_STACK_BYTES, || {
        let mut results = Vec::new();
        for seed in 0..seeds {
            let mut rng = Rng::new(seed);
            let mut tokens = rng.pick(&corpus).unwrap().clone();
            for _ in 0..=rng.below(3) {
                let at = |rng: &mut Rng, n: usize| rng.below(n.max(1) as u64) as usize;
                let i = at(&mut rng, tokens.len());
                if tokens.is_empty() {
                    break;
                }
                let places: Vec<usize> = (0..tokens.len())
                    .filter(|i| is_operand(&tokens[*i]))
                    .collect();
                if rng.chance(85)
                    && let Some(i) = rng.pick(&places)
                {
                    tokens[*i] = if rng.chance(50) {
                        tokens[*rng.pick(&places).unwrap()].clone()
                    } else {
                        (*rng.pick(&operands).unwrap()).clone()
                    };
                    continue;
                }
                match rng.below(4) {
                    0 => {
                        tokens.remove(i);
                    }
                    1 => tokens[i] = (*rng.pick(&all).unwrap()).clone(),
                    2 => tokens.insert(i, (*rng.pick(&all).unwrap()).clone()),
                    _ => {
                        let j = at(&mut rng, tokens.len());
                        tokens.swap(i, j);
                    }
                }
            }
            results.push(pipeline(tokens.join(" ").as_bytes(), SMALL).0);
        }
        results
    });
    for r in results {
        *counts.entry(r).or_insert(0) += 1;
    }
    // The damage must be small enough that every stage has work.
    for stage in [
        Reached::Parser,
        Reached::Checker,
        Reached::Interpreter,
        Reached::End,
    ] {
        assert!(counts.get(&stage).is_some_and(|n| *n > 100), "{counts:?}");
    }
    println!("{counts:?}");
}

/// Calls whose bodies nest evaluations as deep as they can.
fn deep_programs() -> Vec<String> {
    let chain = "1 + (".repeat(40) + "\\ff(\\nn + 1)" + &")".repeat(40);
    vec![
        format!("fehu \\ff(\\nn: \\int) -> \\int {{ {chain} }}\n\\ff(0);"),
        "fehu \\ff(\\nn: \\int) -> \\int { [\\nn].\\map(|\\xx| { mannaz isaz tiwaz { \
         \\some({ \\xx }) } ehwaz { \\none } { \\some(\\yy) => { raido { gebo { 1 + (0 + \
         (0 + (0 + (0 + \\ff(\\yy + 1))))) }; } 0 }, \\none => 0, } })[0] }\n\\ff(0);"
            .to_string(),
        "fehu \\ff(\\nn: \\int) -> \\int { [1, 2].\\sort_by(|\\aa, \\bb| [\\nn].\\fold(0, \
         |\\zz, \\yy| \\zz + \\ff(\\yy + 1)))[0] }\n\\ff(0);"
            .to_string(),
    ]
}

#[test]
fn the_limits_of_a_run_are_reached_before_the_stack_ends() {
    // A quarter of the stack of the host, in whichever build this is.
    for source in deep_programs() {
        let end = on_stack(HOST_STACK_BYTES / 4, || {
            pipeline(source.as_bytes(), Budget::default())
        });
        assert_eq!(end, (Reached::Interpreter, Some(Code::E3005)), "{source}");
    }
}

#[test]
fn nesting_far_past_the_limits_is_a_diagnostic() {
    for (open, close) in [
        ("(", ")"),
        ("[", "]"),
        ("{", "}"),
        ("-", ""),
        ("|| ", ""),
        ("!", ""),
    ] {
        let source = format!(
            "laukaz _ = {}1{};",
            open.repeat(100_000),
            close.repeat(100_000)
        );
        let ran = script(&[], &source);
        assert_eq!(ran.code, Some(2), "{open}");
        assert!(
            ran.err.starts_with("error[E1"),
            "{open}: {}",
            &ran.err[..60]
        );
    }
    let list = "\\list<".repeat(100_000) + "\\int" + &">".repeat(100_000);
    fails(&[], &format!("laukaz \\xx: {list} = [];"), 2, "E1002");
}

#[test]
fn types_that_grow_with_every_statement_are_stopped() {
    // One level of nesting for each binding.
    let mut source = "laukaz \\x0 = [1];\n".to_string();
    for i in 1..400 {
        source += &format!("laukaz \\x{i} = [\\x{}];\n", i - 1);
    }
    fails(&[], &source, 2, "E2012");
    // Twice the size for each binding.
    let mut source = "laukaz \\x0 = 1;\n".to_string();
    for i in 1..100 {
        let p = i - 1;
        source +=
            &format!("laukaz \\x{i} = isaz tiwaz {{ \\ok(\\x{p}) }} ehwaz {{ \\err(\\x{p}) }};\n");
    }
    fails(&[], &source, 2, "E2012");
    // A long chain of structs that hold each other.
    let mut source = String::new();
    for i in 0..20_000 {
        source += &format!("sowilo \\s{i} {{ \\ff: \\s{} }}\n", i + 1);
    }
    source += "sowilo \\s20000 { \\ff: \\int }\n";
    fails(&[], &source, 2, "E2012");
}

#[test]
fn values_of_any_depth_are_built_shown_compared_and_dropped() {
    let out = prints(
        "sowilo \\link { \\next: \\option<\\link> }\n\
         fehu \\make(\\nn: \\int) -> \\link {\n\
             laukaz uruz \\end = \\link(\\none);\n\
             raido _ ingwaz \\range(\\nn) { \\end = \\link(\\some(\\end)); }\n\
             \\end\n\
         }\n\
         laukaz \\aa = \\make(300000);\n\
         \\println(\\str(\\aa == \\make(300000)));\n\
         \\println(\\str(\\length(\\str(\\aa))));\n",
    );
    assert_eq!(out, "ᛏ\n3600010\n");
    // As JSON it is too deep, and says so.
    let deep = "sowilo \\link { \\next: \\option<\\link> }\n\
         laukaz uruz \\end = \\link(\\none);\n\
         raido _ ingwaz \\range(300) { \\end = \\link(\\some(\\end)); }\n\
         \\println(\\json_str(\\to_json(\\end)));";
    fails(&[], deep, 3, "E3006");
}

#[test]
fn values_that_share_their_parts_stay_small_and_their_text_is_bounded() {
    let grow = "laukaz uruz \\jj = \\to_json(1);\n\
         raido _ ingwaz \\range(60) { \\jj = \\to_json([\\jj, \\jj]); }\n";
    prints(&format!("{grow}\\println(\\str(\\jj == \\jj));"));
    fails(&[], &format!("{grow}\\println(\\str(\\jj));"), 3, "E3006");
}
