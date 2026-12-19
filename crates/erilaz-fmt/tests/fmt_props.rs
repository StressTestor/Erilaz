//! The formatter under generated input.
//!
//! For every generated program, in its rune form and in its ASCII twin:
//!
//! * both parse to the same tree, and format to the same text, in either spelling;
//! * the output parses to the same tree as the input;
//! * formatting the output again gives the same text;
//! * `--ascii` and then runes again gives the canonical file, and the other way round;
//! * every comment, every string and the digits of every literal are the same bytes;
//! * the tokens are the same, parentheses and commas aside;
//! * the canonical file is spelled in runes only, the ASCII form in ASCII only;
//! * the layout is the one the formatter promises (`support/layout.rs`): no line ends
//!   with a space, every line starts at a multiple of the indent, and no line is longer
//!   than the width, except where nothing could be broken.
//!
//! Every test names its seed, so that a failure can be replayed.

#[path = "support/layout.rs"]
mod layout;
#[path = "support/par.rs"]
mod par;
#[path = "support/progs.rs"]
mod progs;

use erilaz_core::{Code, Diagnostic, Rng};
use erilaz_fmt::{format_chunk, format_source};
use erilaz_lexer::{Token, TokenKind, lex};
use erilaz_syntax::ast::*;
use erilaz_syntax::{parse_chunk, parse_source};

/// How many programs the properties are checked on.
const SEEDS: u64 = 2000;

/// How many programs to check: `SEEDS`, or more when `ERILAZ_FMT_SEEDS` asks for it, for
/// a deeper search. It can only raise the number.
fn seeds() -> u64 {
    std::env::var("ERILAZ_FMT_SEEDS")
        .ok()
        .and_then(|asked| asked.parse().ok())
        .filter(|asked| *asked > SEEDS)
        .unwrap_or(SEEDS)
}

thread_local! {
    /// The seed being checked, for the message of a failure.
    static SEED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

fn seed() -> u64 {
    SEED.with(|s| s.get())
}

/// The source around the span of a diagnostic, with the span between `>>>` and `<<<`.
fn excerpt(src: &str, d: &Diagnostic) -> String {
    fn boundary(src: &str, mut at: usize) -> usize {
        while at > 0 && !src.is_char_boundary(at) {
            at -= 1;
        }
        at
    }
    let start = usize::try_from(d.span.start).unwrap_or(0);
    let end = usize::try_from(d.span.end).unwrap_or(0).max(start);
    let from = boundary(src, start.saturating_sub(90));
    let to = boundary(src, (end + 90).min(src.len()));
    format!(
        "seed {}: {} at bytes {start}..{end}\n…{}>>>{}<<<{}…",
        seed(),
        d.message,
        src.get(from..start).unwrap_or(""),
        src.get(start..end).unwrap_or(""),
        src.get(end..to).unwrap_or("")
    )
}

fn tree(src: &str) -> Chunk {
    match parse_source(src.as_bytes()) {
        Ok(chunk) => chunk,
        Err(d) => panic!("does not parse: {}\n{src}", excerpt(src, &d)),
    }
}

fn fmt(src: &str, ascii: bool) -> String {
    match format_source(src.as_bytes(), ascii) {
        Ok(text) => text,
        Err(d) => panic!("not formatted: {}\n{src}", excerpt(src, &d)),
    }
}

/// The first line two texts differ on, with a few lines around it from each.
fn first_difference(a: &str, b: &str) -> String {
    let a: Vec<&str> = a.lines().collect();
    let b: Vec<&str> = b.lines().collect();
    let at = (0..a.len().max(b.len()))
        .find(|i| a.get(*i) != b.get(*i))
        .unwrap_or(0);
    let show = |lines: &[&str]| {
        let from = at.saturating_sub(3);
        let to = (at + 4).min(lines.len());
        lines
            .get(from..to)
            .unwrap_or(&[])
            .iter()
            .enumerate()
            .map(|(i, line)| format!("{:4} {line}", from + i + 1))
            .collect::<Vec<String>>()
            .join("\n")
    };
    format!(
        "the first difference is at line {}:\n--- got:\n{}\n--- want:\n{}",
        at + 1,
        show(&a),
        show(&b)
    )
}

fn tokens(src: &str) -> Vec<Token> {
    match lex(src.as_bytes()) {
        Ok(tokens) => tokens,
        Err(d) => panic!("does not lex: {d:?}\n{src}"),
    }
}

/// Every comment, verbatim, in order.
fn comments(src: &str) -> Vec<String> {
    tokens(src)
        .iter()
        .flat_map(|t| t.lead.iter().map(|c| c.text.to_string()))
        .collect()
}

/// The text of every literal, verbatim, in order: the digits, the radix and the quotes.
fn literals(src: &str) -> Vec<String> {
    let bytes = src.as_bytes();
    tokens(src)
        .iter()
        .filter(|t| {
            matches!(
                t.kind,
                TokenKind::Int(_) | TokenKind::Float(_) | TokenKind::Str(_)
            )
        })
        .map(|t| {
            let text = bytes
                .get(t.span.start as usize..t.span.end as usize)
                .unwrap_or(&[]);
            String::from_utf8_lossy(text).into_owned()
        })
        .collect()
}

/// The tokens that carry meaning: no parentheses, which the formatter may drop or add,
/// and no commas, which it may add at the end of a broken list or drop from a flat one.
fn words(src: &str) -> Vec<TokenKind> {
    tokens(src)
        .into_iter()
        .filter(|t| {
            !matches!(
                t.kind,
                TokenKind::LParen | TokenKind::RParen | TokenKind::Comma | TokenKind::Eof
            )
        })
        .map(|t| t.kind)
        .collect()
}

/// How many keywords and names are not spelled as `ascii` asks.
fn misspelled(src: &str, ascii: bool) -> Vec<String> {
    tokens(src)
        .iter()
        .filter(|t| matches!(t.kind, TokenKind::Keyword(_) | TokenKind::Ident(_)))
        .filter(|t| t.ascii != ascii)
        .map(|t| t.kind.describe())
        .collect()
}

/// The layout of a formatted file: see `support/layout.rs`.
fn check_layout(text: &str, what: &str) {
    if let Some(flaw) = layout::first_flaw(text) {
        panic!("{what}: {flaw}\n{text}");
    }
}

/// Every property, for one program.
fn check(seed: u64, ascii: &str, runes: &str) {
    let what = format!("seed {seed}");
    let tree_ascii = tree(ascii);
    let tree_runes = tree(runes);
    assert_eq!(
        tree_ascii, tree_runes,
        "{what}: the rune form and the ASCII twin parse to different trees"
    );

    let canonical = fmt(ascii, false);
    assert_eq!(
        canonical,
        fmt(runes, false),
        "{what}: the rune form and the ASCII twin format differently in runes"
    );
    let us = fmt(ascii, true);
    assert_eq!(
        us,
        fmt(runes, true),
        "{what}: the rune form and the ASCII twin format differently in ASCII"
    );

    // the output parses to the same tree as the input
    assert_eq!(
        tree(&canonical),
        tree_ascii,
        "{what}: the canonical file parses to another tree\n{ascii}\n{canonical}"
    );
    assert_eq!(
        tree(&us),
        tree_ascii,
        "{what}: the ASCII form parses to another tree\n{ascii}\n{us}"
    );

    // idempotent
    assert_eq!(
        fmt(&canonical, false),
        canonical,
        "{what}: formatting the canonical file again changes it\n{}",
        first_difference(&fmt(&canonical, false), &canonical)
    );
    assert_eq!(
        fmt(&us, true),
        us,
        "{what}: formatting the ASCII form again changes it\n{}",
        first_difference(&fmt(&us, true), &us)
    );

    // `--ascii` and then runes again gives the canonical file, and the other way round
    assert_eq!(
        fmt(&us, false),
        canonical,
        "{what}: `--ascii` and then runes does not give the canonical file\n{us}"
    );
    assert_eq!(
        fmt(&canonical, true),
        us,
        "{what}: runes and then `--ascii` does not give the ASCII form\n{canonical}"
    );

    // what is written from the source is written as it was
    for (name, text) in [("canonical", &canonical), ("ASCII", &us)] {
        assert_eq!(
            comments(text),
            comments(ascii),
            "{what}: the comments of the {name} form are not those of the source\n{ascii}\n{text}"
        );
        assert_eq!(
            literals(text),
            literals(ascii),
            "{what}: the literals of the {name} form are not those of the source\n{ascii}\n{text}"
        );
        assert_eq!(
            words(text),
            words(ascii),
            "{what}: the tokens of the {name} form are not those of the source\n{ascii}\n{text}"
        );
    }

    // spelled as asked, and nothing else
    assert!(
        misspelled(&canonical, false).is_empty(),
        "{what}: the canonical file is not all runes: {:?}\n{canonical}",
        misspelled(&canonical, false)
    );
    assert!(
        misspelled(&us, true).is_empty(),
        "{what}: the ASCII form is not all ASCII: {:?}\n{us}",
        misspelled(&us, true)
    );
    check_layout(&canonical, &format!("{what}, canonical"));
    check_layout(&us, &format!("{what}, ASCII"));
}

#[test]
fn generated_programs_format_the_same_way_whatever_their_spelling_and_formatting_keeps_their_meaning()
 {
    // the seed being checked is named in the message of a failure
    par::in_parallel(seeds() as usize, |seed| {
        SEED.with(|s| s.set(seed as u64));
        let ascii = progs::program(seed as u64, false);
        let runes = progs::program(seed as u64, true);
        check(seed as u64, &ascii, &runes);
    });
}

/// The programs a search of 1,000,000 found a defect in, by seed.
///
/// The search of round 4: formatted twice in two ways (422853, 706821, 720955, 758717,
/// 907381), or with a line of 101 columns (634207).
///
/// The search of round 5, on the fix of those six: formatted twice in two ways (78632,
/// 215618, 284548, 295082). The fix measured a chain on the lines below its first one,
/// and counted there a comment that ends its line, which takes no room.
///
/// A seed names its program only as long as the generator writes the same one for it.
/// What each of them showed is therefore pinned by a fixed program too, cut down to its
/// cause, in `fmt_tests.rs` and in the unit tests of `doc.rs`.
const FOUND_BY_A_DEEPER_SEARCH: &[u64] = &[
    78_632, 215_618, 284_548, 295_082, 422_853, 634_207, 706_821, 720_955, 758_717, 907_381,
];

#[test]
fn the_programs_a_deeper_search_failed_on_keep_every_property() {
    let mut failed = Vec::new();
    for seed in FOUND_BY_A_DEEPER_SEARCH {
        SEED.with(|s| s.set(*seed));
        let ascii = progs::program(*seed, false);
        let runes = progs::program(*seed, true);
        let checked = std::panic::catch_unwind(|| check(*seed, &ascii, &runes));
        if checked.is_err() {
            failed.push(*seed);
        }
    }
    assert!(failed.is_empty(), "the seeds that fail: {failed:?}");
}

#[test]
fn an_entry_of_the_repl_formats_like_a_file() {
    // a REPL entry ends with an expression that has no `;`: its value is shown
    let cases: &[(&str, &str)] = &[
        ("1 + 2", "1 + 2\n"),
        ("laukaz \\xx = 1; \\xx * 2", "laukaz \\xx = 1;\n\\xx * 2\n"),
        ("\\xx", "\\xx\n"),
        ("(\\yy)", "\\yy\n"),
    ];
    for (src, want) in cases {
        let tokens = lex(src.as_bytes()).unwrap();
        let chunk = parse_chunk(&tokens).unwrap();
        let out = format_chunk(src.as_bytes(), &chunk, &tokens, true).unwrap();
        assert_eq!(out, *want, "for {src:?}");
    }
}

#[test]
fn a_file_that_does_not_parse_is_the_parser_s_diagnostic() {
    // the formatter writes nothing it could not follow
    for src in [
        "gebo",
        "1 +",
        "\\xx = ;",
        "fehu \\ff() -> \\int {",
        "/* never closed",
    ] {
        match format_source(src.as_bytes(), false) {
            Ok(text) => panic!("formatted {src:?} into\n{text}"),
            Err(d) => assert_ne!(d.code, Code::E6001, "an internal error for {src:?}: {d:?}"),
        }
    }
    // tokens from another file than the tree: the walk loses step, and says so
    let tokens = lex(b"1;").unwrap();
    let chunk = parse_chunk(&tokens).unwrap();
    let src_of_other = b"1 + 2;";
    let other = lex(src_of_other).unwrap();
    let out = format_chunk(src_of_other, &chunk, &other, false);
    assert!(matches!(out, Err(d) if d.code == Code::E6001));
}

#[test]
fn the_formatter_never_panics_on_random_bytes() {
    let mut rng = Rng::new(0xE71A_2F00);
    // code, runes, and bytes that are no UTF-8
    let pieces: &[&[u8]] = &[
        b"\\xx",
        b"gebo",
        b"1",
        b"+",
        b"(",
        b")",
        b"{",
        b"}",
        b"[",
        b"]",
        b";",
        b"=",
        b"|",
        b"->",
        b"=>",
        b"# c\n",
        b"/* c */",
        b"\"s\"",
        b"`r`",
        b"\xE1\x9A\xA0",
        b"\xE1\x9A\xB7",
        b"\xFF",
        b"\xC3",
        b"\x80",
        b"\x00",
        b"0y",
        b"0x",
        b"isaz",
        b"ehwaz",
        b".",
        b":",
        b",",
        b"<",
        b">",
        b"_",
        b"-",
        b"!",
        b"&&",
        b"||",
        b"\t",
        b"\n\n",
        b" ",
        b"fehu",
        b"laukaz",
    ];
    let mut formatted = 0;
    for case in 0..30_000 {
        let len = rng.below(140);
        let mut bytes = Vec::new();
        for _ in 0..len {
            let piece = match rng.pick(pieces) {
                Some(piece) => *piece,
                None => b" ",
            };
            bytes.extend_from_slice(piece);
        }
        let ascii = case % 2 == 0;
        let text = match String::from_utf8(bytes) {
            Ok(text) => text,
            // the lexer answers for invalid UTF-8, as for everything
            Err(bad) => {
                assert!(format_source(bad.as_bytes(), ascii).is_err());
                continue;
            }
        };
        match format_source(text.as_bytes(), ascii) {
            Ok(out) => {
                formatted += 1;
                // what parses and formats once parses and formats the same again
                assert_eq!(fmt(&out, ascii), out, "case {case}:\n{text}\n{out}");
                assert_eq!(tree(&out), tree(&text), "case {case}:\n{text}\n{out}");
            }
            Err(d) => assert_ne!(
                d.code,
                Code::E6001,
                "an internal error for case {case}:\n{text}\n{d:?}"
            ),
        }
    }
    // the random bytes are not so random that nothing parses
    assert!(formatted > 200, "{formatted}");
}

#[test]
fn a_file_at_the_nesting_limit_is_formatted_on_the_stack_of_the_host() {
    // 255 levels: the last the parser takes. The walk of the tree recurses as deep.
    for build in [
        // nested lists
        (0..255).map(|_| "[").collect::<String>()
            + "1"
            + &(0..255).map(|_| "]").collect::<String>()
            + ";",
        // a chain of 255 links
        (0..255).map(|_| "1 + ").collect::<String>() + "1;",
        // nested calls
        (0..254).map(|_| "\\ff(").collect::<String>()
            + "1"
            + &(0..254).map(|_| ")").collect::<String>()
            + ";",
        // nested closures with blocks
        (0..200).map(|_| "|\\xx| { gebo ").collect::<String>()
            + "1"
            + &(0..200).map(|_| "; }").collect::<String>()
            + ";",
    ] {
        let out = fmt(&build, true);
        assert_eq!(tree(&out), tree(&build));
        assert_eq!(fmt(&out, true), out);
    }
    // one level more is the parser's E1002, before the formatter starts
    let too_deep = "(".repeat(256) + "1" + &")".repeat(256) + ";";
    assert!(matches!(
        format_source(too_deep.as_bytes(), false),
        Err(d) if d.code == Code::E1002
    ));
}
