//! Every rule of SPEC.md section 2.

use erilaz_core::runes::{Keyword, keys_to_runes};
use erilaz_core::{Code, Diagnostic};
use erilaz_lexer::{Comment, Token, TokenKind, lex};

/// The rune spelling of an ASCII-typed name.
fn r(keys: &str) -> String {
    keys_to_runes(keys).unwrap()
}

fn id(keys: &str) -> TokenKind {
    TokenKind::Ident(r(keys).into())
}

fn str_tok(s: &str) -> TokenKind {
    TokenKind::Str(s.into())
}

/// Token kinds without the final `Eof`.
fn kinds(src: &str) -> Vec<TokenKind> {
    let mut tokens: Vec<Token> = lex(src.as_bytes()).unwrap();
    tokens.pop();
    tokens.into_iter().map(|t| t.kind).collect()
}

/// All tokens, `Eof` included.
fn tokens(src: &str) -> Vec<Token> {
    lex(src.as_bytes()).unwrap()
}

fn error(src: &[u8]) -> Diagnostic {
    match lex(src) {
        Ok(_) => panic!("expected a diagnostic for {src:?}"),
        Err(d) => d,
    }
}

fn error_str(src: &str) -> Diagnostic {
    error(src.as_bytes())
}

#[test]
fn every_keyword_lexes_as_its_rune_and_as_its_alias() {
    for kw in Keyword::ALL {
        let rune = kw.rune().to_string();
        let alias = kw.alias().to_string();
        assert_eq!(
            kinds(&rune),
            vec![TokenKind::Keyword(kw)],
            "rune of {}",
            kw.name()
        );
        assert_eq!(
            kinds(&alias),
            vec![TokenKind::Keyword(kw)],
            "alias of {}",
            kw.name()
        );
        let spelled: Vec<bool> = tokens(&alias).iter().map(|t| t.ascii).collect();
        assert_eq!(spelled, vec![true, false]);
        let spelled: Vec<bool> = tokens(&rune).iter().map(|t| t.ascii).collect();
        assert_eq!(spelled, vec![false, false]);
    }
}

#[test]
fn the_owner_examples_are_gebo_and_raido() {
    assert_eq!(Keyword::Return.alias(), "gebo");
    assert_eq!(Keyword::Loop.alias(), "raido");
    assert_eq!(
        kinds("gebo raido"),
        vec![
            TokenKind::Keyword(Keyword::Return),
            TokenKind::Keyword(Keyword::Loop),
        ]
    );
}

#[test]
fn a_reserved_alias_is_e0007() {
    for alias in [
        "thurisaz", "wunjo", "haglaz", "jeran", "iwaz", "pertho", "algiz", "dagaz", "othalan",
    ] {
        let d = error_str(&format!("{alias} 1"));
        assert_eq!(d.code, Code::E0007, "{alias}");
        assert!(d.message.contains(alias), "{}: {}", alias, d.message);
    }
}

#[test]
fn identifiers_are_runes_then_digits_and_underscores() {
    assert_eq!(kinds(&r("fib")), vec![id("fib")]);
    assert_eq!(kinds(&r("a1_b2")), vec![id("a1_b2")]);
    assert_eq!(
        kinds(&format!("{} _", r("x"))),
        vec![id("x"), TokenKind::Underscore]
    );
    assert_eq!(kinds("\\fib"), vec![id("fib")]);
    assert_eq!(kinds("\\fib1_2"), vec![id("fib1_2")]);
    assert_eq!(kinds("\\fib\\bar"), vec![id("fib"), id("bar")]);
    // rune and escape spellings give the same token
    let a = kinds(&r("read_text"));
    let b = kinds("\\read_text");
    assert_eq!(a, b);
    // a rune that is a keyword is fine inside a longer name
    assert_eq!(kinds(&r("raido")), vec![id("raido")]);
    assert_eq!(kinds(&r("gfib")), vec![id("gfib")]);
    // a keyword rune followed by a digit is an identifier
    let kw_digit = format!("{}1", Keyword::Return.rune());
    assert_eq!(
        kinds(&kw_digit),
        vec![TokenKind::Ident(kw_digit.clone().into())]
    );
}

#[test]
fn keyword_boundary_is_longest_match() {
    let ret = Keyword::Return.rune().to_string();
    assert_eq!(
        kinds(&format!("{ret} {}", r("fib"))),
        vec![TokenKind::Keyword(Keyword::Return), id("fib")]
    );
    assert_eq!(kinds(&format!("{ret}{}", r("fib"))), vec![id("gfib")]);
    // a single-rune identifier that is a keyword rune is a keyword
    assert_eq!(kinds(&ret), vec![TokenKind::Keyword(Keyword::Return)]);
    // the same in ASCII: an alias followed by a rune is an error
    let d = error_str(&format!("gebo{}", r("fib")));
    assert_eq!(d.code, Code::E0004);
    let d = error_str("gebo\\fib");
    assert_eq!(d.code, Code::E0004);
    assert_eq!(
        kinds("gebo \\fib"),
        vec![TokenKind::Keyword(Keyword::Return), id("fib")]
    );
}

#[test]
fn escape_keymap_is_one_to_one_and_has_no_c_or_v() {
    assert_eq!(r("fib"), "\u{16A0}\u{16C1}\u{16D2}");
    for bad in ["\\c", "\\v", "\\fic", "\\abcv"] {
        let d = error_str(bad);
        assert_eq!(d.code, Code::E0005, "{bad}");
    }
    // no digraphs: `th` is two runes
    let th = keys_to_runes("th").unwrap();
    let thurisaz = keys_to_runes("x").unwrap();
    assert_ne!(th, thurisaz);
    assert_eq!(th.chars().count(), 2);
}

#[test]
fn invalid_escapes() {
    let d = error_str("\\");
    assert_eq!(d.code, Code::E0005);
    let d = error_str("\\(");
    assert_eq!(d.code, Code::E0005);
    let d = error_str("\\1");
    assert_eq!(d.code, Code::E0005);
    let d = error_str("\\_a");
    assert_eq!(d.code, Code::E0005);
    let d = error_str("\\Foo");
    assert_eq!(d.code, Code::E0005);
    assert!(d.message.contains('F'), "{}", d.message);
    // a keyword rune from a one-letter escape
    for (key, kw) in [
        ("f", Keyword::Fn),
        ("g", Keyword::Return),
        ("r", Keyword::Loop),
    ] {
        let d = error_str(&format!("\\{key}"));
        assert_eq!(d.code, Code::E0008, "{key}");
        assert!(d.message.contains(kw.alias()));
    }
    // a backslash cannot continue a rune identifier
    let d = error_str(&format!("{}\\fib", r("x")));
    assert_eq!(d.code, Code::E0004);
    // and a rune cannot continue an escape
    let d = error_str(&format!("\\fib{}", r("x")));
    assert_eq!(d.code, Code::E0004);
}

#[test]
fn bare_latin_text_is_never_an_identifier() {
    for src in [
        "foo", "Foo", "return", "if", "let", "fehuX", "fehu1", "fehu_", "_x", "__", "_1",
    ] {
        let d = error_str(src);
        assert_eq!(d.code, Code::E0004, "{src}: {}", d.message);
    }
    let d = error_str(&format!("{}abc", r("x")));
    assert_eq!(d.code, Code::E0004);
    assert!(d.message.contains("abc"));
}

#[test]
fn other_runic_codepoints_are_e0006_and_name_the_codepoint() {
    for c in [
        '\u{16AC}', '\u{16B4}', '\u{16BC}', '\u{16C5}', '\u{16CB}', '\u{16D8}', '\u{16E6}',
        '\u{16EA}', '\u{16EF}',
    ] {
        let src = c.to_string();
        let d = error_str(&src);
        assert_eq!(d.code, Code::E0006, "{src}");
        assert!(
            d.message.contains(&format!("U+{:04X}", u32::from(c))),
            "{}",
            d.message
        );
    }
    // inside an identifier
    let d = error_str(&format!("{}\u{16AC}", r("x")));
    assert_eq!(d.code, Code::E0006);
    assert!(d.message.contains("U+16AC"));
    // a Younger digit outside a literal
    let d = error_str("\u{16AC}");
    assert!(d.notes.iter().any(|n| n.contains("Younger digit")));
    // runic punctuation is reserved and unused
    for c in ['\u{16EB}', '\u{16EC}', '\u{16ED}'] {
        let d = error_str(&c.to_string());
        assert_eq!(d.code, Code::E0006);
        assert!(d.notes.iter().any(|n| n.contains("reserved")), "{d:?}");
    }
}

#[test]
fn decimal_integers() {
    assert_eq!(kinds("0"), vec![TokenKind::Int(0)]);
    assert_eq!(kinds("255"), vec![TokenKind::Int(255)]);
    assert_eq!(kinds("1_000_000"), vec![TokenKind::Int(1_000_000)]);
    assert_eq!(kinds("9223372036854775807"), vec![TokenKind::Int(i64::MAX)]);
    assert_eq!(
        kinds("1 -2"),
        vec![TokenKind::Int(1), TokenKind::Minus, TokenKind::Int(2)]
    );
    let d = error_str("9223372036854775808");
    assert_eq!(d.code, Code::E0010);
    let d = error_str("99999999999999999999999999");
    assert_eq!(d.code, Code::E0010);
}

#[test]
fn hex_integers() {
    assert_eq!(kinds("0xff"), vec![TokenKind::Int(255)]);
    assert_eq!(kinds("0xFF"), vec![TokenKind::Int(255)]);
    assert_eq!(
        kinds("0x7fff_ffff_ffff_ffff"),
        vec![TokenKind::Int(i64::MAX)]
    );
    let d = error_str("0x8000000000000000");
    assert_eq!(d.code, Code::E0010);
    let d = error_str("0xffffffffffffffffff");
    assert_eq!(d.code, Code::E0010);
}

#[test]
fn younger_hex_integers() {
    assert_eq!(kinds("0y\u{16A0}"), vec![TokenKind::Int(0)]);
    assert_eq!(kinds("0y\u{16E6}\u{16E6}"), vec![TokenKind::Int(255)]);
    assert_eq!(kinds("0y\u{16D2}\u{16D2}"), vec![TokenKind::Int(0xCC)]);
    assert_eq!(kinds("0y\u{16E6}"), vec![TokenKind::Int(15)]);
    assert_eq!(kinds("0y\u{16D8}\u{16DA}"), vec![TokenKind::Int(0xDE)]);
    assert_eq!(
        kinds("0y\u{16DA}\u{16E6}_\u{16AC}"),
        vec![TokenKind::Int(0xEF3)]
    );
    assert_eq!(
        kinds("0y\u{16A0}\u{16E6}\u{16AC}\u{16B1}"),
        vec![TokenKind::Int(0x0F34)]
    );
    let d = error_str("0y\u{16A8}");
    assert_eq!(d.code, Code::E0009);
    assert!(d.message.contains("Younger digit"));
    let d = error_str("0y");
    assert_eq!(d.code, Code::E0009);
    // a Younger digit is a digit only after the prefix
    let d = error_str("\u{16D8}");
    assert_eq!(d.code, Code::E0006);
}

#[test]
fn malformed_numbers_are_e0009() {
    for src in [
        "01", "007", "0x", "0y", "0b101", "0o17", "12abc", "1_", "1__0", "1.5e", "1e", "1e+", "0x",
        "1let",
    ] {
        let d = error_str(src);
        assert_eq!(d.code, Code::E0009, "{src}: {}", d.message);
    }
    let d = error_str("0x");
    assert!(d.message.contains("hex digit"));
    let d = error_str("1fehu");
    assert_eq!(d.code, Code::E0009);
}

#[test]
fn floats() {
    assert_eq!(kinds("1.5"), vec![TokenKind::Float(1.5)]);
    assert_eq!(kinds("0.25"), vec![TokenKind::Float(0.25)]);
    assert_eq!(kinds("1e10"), vec![TokenKind::Float(1e10)]);
    assert_eq!(kinds("2.5e-3"), vec![TokenKind::Float(2.5e-3)]);
    assert_eq!(kinds("1E+2"), vec![TokenKind::Float(100.0)]);
    assert_eq!(kinds("1_000.000_5"), vec![TokenKind::Float(1000.0005)]);
    // a dot is part of a number only when a digit follows it
    assert_eq!(
        kinds("5.\\x"),
        vec![TokenKind::Int(5), TokenKind::Dot, id("x")]
    );
    assert_eq!(error_str("5.x").code, Code::E0004);
    let d = error_str("1e999");
    assert_eq!(d.code, Code::E0011);
    let d = error_str("1e-999");
    assert_eq!(d.code, Code::E0011);
}

#[test]
fn strings() {
    assert_eq!(kinds("\"\""), vec![str_tok("")]);
    assert_eq!(kinds("\"hello\""), vec![str_tok("hello")]);
    assert_eq!(
        kinds(r#""a\nb\tc\rd\\\"e\0""#),
        vec![str_tok("a\nb\tc\rd\\\"e\0")]
    );
    assert_eq!(kinds("\"\\u{16A0}\\u{41}\""), vec![str_tok("\u{16A0}A")]);
    // strings are never transliterated
    assert_eq!(kinds("\"abc gebo fib\""), vec![str_tok("abc gebo fib")]);
    assert_eq!(kinds("`raw \" string`"), vec![str_tok("raw \" string")]);
    let multi = String::from(r"\x") + "\n" + r"\y" + "\r\n`line one\nline two`";
    assert_eq!(
        kinds(&multi),
        vec![id("x"), id("y"), str_tok("line one\nline two")]
    );
    assert!(tokens("`a\nb`").iter().all(|t| !t.ascii));
}

#[test]
fn malformed_strings_are_e0012() {
    for src in [
        "\"abc",
        "\"abc\ndef\"",
        "\"abc\r\"",
        "\"\\q\"",
        "\"\\'\"",
        "\"\\u\"",
        "\"\\u{}\"",
        "\"\\u{110000}\"",
        "\"\\u{D800}\"",
        "\"\\u{1234567}\"",
        "\"\\u{xy}\"",
        "\"a\u{1b}b\"",
        "`never closed",
    ] {
        let d = error_str(src);
        assert_eq!(d.code, Code::E0012, "{src:?}: {}", d.message);
    }
}

#[test]
fn comments_are_trivia_on_the_next_token() {
    let src = "# lead\n\\x # tail\n/* block */ /* nested /* in */ out */\n";
    let t = tokens(src);
    assert_eq!(t.len(), 2);
    let leads: Vec<&Vec<Comment>> = t.iter().map(|t| &t.lead).collect();
    assert_eq!(leads[0].len(), 1);
    assert_eq!(leads[0][0].text.as_ref(), "# lead");
    assert!(leads[0][0].own_line());
    assert_eq!(leads[1].len(), 3);
    assert_eq!(leads[1][0].text.as_ref(), "# tail");
    assert!(!leads[1][0].own_line());
    assert_eq!(leads[1][1].text.as_ref(), "/* block */");
    assert_eq!(leads[1][2].text.as_ref(), "/* nested /* in */ out */");
    assert_eq!(leads[1][0].nl_before, 0);
    assert_eq!(leads[1][0].nl_after, 1);
    assert_eq!(leads[1][1].nl_before, 1);
    assert_eq!(leads[1][1].nl_after, 0);
    assert_eq!(leads[1][2].nl_after, 1);
    let d = error_str("/* never closed");
    assert_eq!(d.code, Code::E0013);
    let d = error_str("/* a /* b */");
    assert_eq!(d.code, Code::E0013);
    // comments never split tokens: a comment inside a name is two tokens
    assert_eq!(error_str("\\x/* c */pz").code, Code::E0004);
}

#[test]
fn line_breaks_are_counted_for_blank_lines() {
    let src = "\\x\n\n\n\\y\n#x\n";
    let t = tokens(src);
    assert_eq!(t[1].nl_before, 2);
    let src = "\\x\r\n\r\n\\y";
    let t = tokens(src);
    assert_eq!(t[1].nl_before, 2);
    let src = "\\x\n# c\n\n# d\n\n\n\\y";
    let t = tokens(src);
    let lead = &t[1].lead;
    assert_eq!(lead.len(), 2);
    assert_eq!(lead[0].nl_before, 1);
    assert_eq!(lead[0].nl_after, 2);
    assert_eq!(lead[1].nl_before, 2);
    assert_eq!(lead[1].nl_after, 2);
    assert_eq!(t[1].nl_before, 2);
}

#[test]
fn a_crlf_line_comment_does_not_keep_its_cr() {
    let t = tokens("# c\r\n\\x");
    assert_eq!(t[0].lead[0].text.as_ref(), "# c");
    let t = tokens("/* a\r\nb */ \\x");
    assert_eq!(t[0].lead[0].text.as_ref(), "/* a\r\nb */");
}

#[test]
fn punctuation() {
    assert_eq!(
        kinds("(){}[],;:-> => = == != < <= > >= + - * / % && || ! . _ |"),
        vec![
            TokenKind::LParen,
            TokenKind::RParen,
            TokenKind::LBrace,
            TokenKind::RBrace,
            TokenKind::LBracket,
            TokenKind::RBracket,
            TokenKind::Comma,
            TokenKind::Semi,
            TokenKind::Colon,
            TokenKind::Arrow,
            TokenKind::FatArrow,
            TokenKind::Assign,
            TokenKind::EqEq,
            TokenKind::NotEq,
            TokenKind::Lt,
            TokenKind::Le,
            TokenKind::Gt,
            TokenKind::Ge,
            TokenKind::Plus,
            TokenKind::Minus,
            TokenKind::Star,
            TokenKind::Slash,
            TokenKind::Percent,
            TokenKind::AndAnd,
            TokenKind::OrOr,
            TokenKind::Bang,
            TokenKind::Dot,
            TokenKind::Underscore,
            TokenKind::Pipe,
        ]
    );
    assert_eq!(kinds("\\x->\\y"), vec![id("x"), TokenKind::Arrow, id("y")]);
    assert_eq!(kinds("||"), vec![TokenKind::OrOr]);
    assert_eq!(kinds("| |"), vec![TokenKind::Pipe, TokenKind::Pipe]);
    assert_eq!(
        kinds("<<>>"),
        vec![TokenKind::Lt, TokenKind::Lt, TokenKind::Gt, TokenKind::Gt]
    );
}

#[test]
fn unexpected_characters_are_e0003() {
    for src in [
        "&",
        "\\x & \\y",
        "?",
        "@",
        "$",
        "~",
        "^",
        "\u{00A0}",
        "\u{3000}",
        "\\x\u{FEFF}(",
        "\\x\u{FEFF}",
    ] {
        let d = error_str(src);
        assert_eq!(d.code, Code::E0003, "{src:?}: {}", d.message);
    }
    // a byte order mark is allowed once, at the start
    assert_eq!(kinds("\u{FEFF}\\x"), vec![id("x")]);
}

#[test]
fn bidirectional_controls_are_rejected_everywhere() {
    for c in [
        '\u{061C}', '\u{200E}', '\u{200F}', '\u{202A}', '\u{202B}', '\u{202C}', '\u{202D}',
        '\u{202E}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}',
    ] {
        for src in [
            format!("\\x{c}"),
            format!("\"{c}\""),
            format!("`{c}`"),
            format!("# {c}"),
            format!("/* {c} */"),
            format!("{c}"),
        ] {
            let d = error_str(&src);
            assert_eq!(d.code, Code::E0002, "{src:?}");
            assert!(d.message.contains(&format!("U+{:04X}", u32::from(c))));
        }
    }
    // a bidi control written as a string escape is not in the source
    assert_eq!(kinds("\"\\u{202E}\""), vec![str_tok("\u{202E}")]);
}

#[test]
fn invalid_utf8_is_e0001_and_names_the_byte() {
    let mut src = format!("{} 1", r("x")).into_bytes();
    src.push(0xC3);
    let d = error(&src);
    assert_eq!(d.code, Code::E0001);
    assert!(d.message.contains("0xc3"), "{}", d.message);
    assert!(d.message.contains(&format!("offset {}", src.len() - 1)));
    let d = error(b"\xff\xfe");
    assert_eq!(d.code, Code::E0001);
    let d = error(&[0xF0, 0x9F, 0x92]);
    assert_eq!(d.code, Code::E0001);
    // valid multi-byte sequences are fine
    assert_eq!(kinds("\"\u{1F600}\""), vec![str_tok("\u{1F600}")]);
}

#[test]
fn empty_input_is_one_eof_token() {
    let t = tokens("");
    assert_eq!(t.len(), 1);
    assert_eq!(t[0].kind, TokenKind::Eof);
    assert!(t[0].lead.is_empty());
    let t = tokens("  # only a comment\n\n");
    assert_eq!(t.len(), 1);
    assert_eq!(t[0].kind, TokenKind::Eof);
    assert_eq!(t[0].lead.len(), 1);
}

#[test]
fn token_spans_slice_to_their_own_text() {
    let src = "laukaz \\fib_1 = 0y\u{16A0}\u{16E6}; # 255\n\"s\\n\"";
    let t = tokens(src);
    let texts: Vec<&str> = t
        .iter()
        .map(|tok| {
            src.get(tok.span.start as usize..tok.span.end as usize)
                .unwrap_or("")
        })
        .collect();
    assert_eq!(
        texts,
        vec![
            "laukaz",
            "\\fib_1",
            "=",
            "0y\u{16A0}\u{16E6}",
            ";",
            "\"s\\n\"",
            ""
        ]
    );
}

#[test]
fn ascii_form_flags() {
    let t = tokens(&format!("{} \\x", Keyword::Let.rune()));
    assert!(!t[0].ascii);
    assert!(t[1].ascii);
}

#[test]
fn a_source_past_the_limit_is_e0014() {
    let big = vec![b' '; erilaz_core::limits::MAX_SOURCE_BYTES + 1];
    let d = error(&big);
    assert_eq!(d.code, Code::E0014);
}

#[test]
fn random_bytes_never_panic() {
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let mut ok = 0usize;
    let mut diag = 0usize;
    for _ in 0..20_000 {
        let len = (next() % 24) as usize;
        let src: Vec<u8> = (0..len).map(|_| (next() & 0xFF) as u8).collect();
        match lex(&src) {
            Ok(tokens) => {
                ok += 1;
                assert_eq!(tokens.last().map(|t| &t.kind), Some(&TokenKind::Eof));
            }
            Err(_) => diag += 1,
        }
    }
    assert!(ok > 1000, "{ok}");
    assert!(diag > 1000, "{diag}");
}

#[test]
fn input_that_ends_inside_a_construct_is_marked_incomplete() {
    // A block comment may run on: the REPL reads on while it is not closed.
    for src in ["/* a comment", "/* a /* nested", "# x\n/* y\n"] {
        let d = error_str(src);
        assert!(d.incomplete, "{src:?}: {d:?}");
        assert_eq!(d.code, Code::E0013);
    }
    // A string and an escape cannot continue on the next line, so the end of the entry
    // is a plain error for them, not half of an entry.
    for src in [
        "\"abc",
        "\"abc\\",
        "\"abc\n",
        "\"abc\n\"",
        "\"\\u{41",
        "\\",
        "\\ ",
    ] {
        let d = error_str(src);
        assert!(!d.incomplete, "{src:?}: {d:?}");
    }
}
