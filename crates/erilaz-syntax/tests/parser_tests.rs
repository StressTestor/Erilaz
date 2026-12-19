//! The grammar of SPEC.md section 4, rule by rule, and the limits of the parser.
//!
//! Programs are written in ASCII form, as a keyboard types them: a keyword by its
//! alias, a name as `\` escapes. Raw strings keep the backslashes as written.

use erilaz_core::limits::HOST_STACK_BYTES;
use erilaz_core::runes::{Keyword, keys_to_runes};
use erilaz_core::{Code, Diagnostic, Span};
use erilaz_lexer::{TokenKind, lex};
use erilaz_syntax::ast::*;
use erilaz_syntax::{lex_and_parse, parse, parse_chunk, parse_source};

/// The rune spelling of an ASCII-typed name.
fn r(keys: &str) -> String {
    keys_to_runes(keys).unwrap()
}

fn ok(text: &str) -> Chunk {
    match parse_source(text.as_bytes()) {
        Ok(chunk) => chunk,
        Err(d) => panic!("unexpected diagnostic {d:?}\nfor:\nn{text}"),
    }
}

fn err(text: &str) -> Diagnostic {
    match parse_source(text.as_bytes()) {
        Ok(_) => panic!("expected a diagnostic for:\nn{text}"),
        Err(d) => d,
    }
}

fn expr_of(text: &str) -> Expr {
    let chunk = ok(text);
    match chunk.tops.into_iter().next() {
        Some(Top::Stmt(Stmt::Expr(e, _))) => *e,
        other => panic!("not one expression statement: {other:?}"),
    }
}

/// The rune spelling of an ASCII program: keywords as runes, escapes as runes. Tokens
/// are joined with single spaces and comments are dropped.
fn runes_of(ascii: &str) -> String {
    let tokens = lex(ascii.as_bytes()).unwrap();
    let mut out = String::new();
    for token in &tokens {
        if token.kind == TokenKind::Eof {
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        match &token.kind {
            TokenKind::Keyword(kw) => out.push(kw.rune()),
            TokenKind::Ident(name) => out.push_str(name),
            _ => out.push_str(
                ascii
                    .get(token.span.start as usize..token.span.end as usize)
                    .unwrap_or(""),
            ),
        }
    }
    out
}

const SAMPLE: &str = r#"
# a comment, which the twin maker drops
fehu \fib(\nn: \int) -> \int {
    isaz \nn < 2 { gebo \nn; }
    gebo \fib(\nn - 1) + \fib(\nn - 2);
}

sowilo \point { \x: \int, \y: \int }
ansuz \hue { \red, \green, \blue }
ansuz \shape { \dot, \box(\int, \int), \ring(\float) }

fehu \dist(\p: \point) -> \float { (\p.\x * \p.\x + \p.\y * \p.\y).\sqrt() }

laukaz uruz \total = 0;
laukaz \xs = [1, 2, 3];
raido \x ingwaz \xs {
    \total = \total + \x;
}
raido \total > 100 { \total = \total - 100; }
raido { berkanan; }

laukaz \mm = { "a": 1, "b": 2 };
laukaz \ff = |\aa: \int, \bb: \int| -> \int { \aa + \bb };
laukaz \gg = |\aa| \aa * 2;
laukaz \h = || 7;
laukaz \uu = (\none: \option<\int>);
mannaz \fib(10) {
    0 => { \println("zero"); }
    1 => 1,
    \some(\kk) => \kk,
    _ => { kauna; }
}
laukaz \big = 0xff + 0yᚢᚠ + 1_000 + 1.5e-3 + -2;
"#;

#[test]
fn a_file_parses_top_to_bottom() {
    let chunk = ok(SAMPLE);
    let items = chunk
        .tops
        .iter()
        .filter(|top| matches!(top, Top::Item(_)))
        .count();
    assert_eq!(items, 5, "two functions, one struct, two enums");
    assert!(chunk.tail.is_none());
    assert!(!chunk.spans.is_empty());
}

#[test]
fn rune_form_and_ascii_form_parse_to_the_same_tree() {
    let ascii = ok(SAMPLE);
    let runes = ok(&runes_of(SAMPLE));
    assert_eq!(ascii, runes, "the trees must be equal, spans aside");
    // equal ids mean an equal node order, which the runtime's side tables rely on
    assert_eq!(ascii.spans.len(), runes.spans.len());
    // the spans differ: that is why they are not part of the nodes
    assert_ne!(ascii.spans, runes.spans);
}

#[test]
fn every_keyword_parses_as_rune_and_as_alias() {
    // a legal place for each keyword, with `{x}` where the keyword goes
    let places = [
        (Keyword::Fn, r"{x} \ff() -> () { }"),
        (Keyword::Mut, r"laukaz {x} \x = 1;"),
        (Keyword::Enum, r"{x} \ee { \aa }"),
        (Keyword::Loop, r"{x} { }"),
        (Keyword::Continue, r"raido { {x}; }"),
        (Keyword::Return, r"{x};"),
        (Keyword::False, r"{x};"),
        (Keyword::If, r"{x} tiwaz { }"),
        (Keyword::True, r"{x};"),
        (Keyword::Break, r"raido { {x}; }"),
        (Keyword::Else, r"isaz tiwaz { } {x} { }"),
        (Keyword::Match, r"{x} 1 { _ => 2 }"),
        (Keyword::Let, r"{x} \x = 1;"),
        (Keyword::In, r"raido \x {x} \xs { }"),
        (Keyword::Struct, r"{x} \ss { }"),
    ];
    for (kw, place) in places {
        let alias_form = ok(&place.replace("{x}", kw.alias()));
        let rune_form = ok(&place.replace("{x}", &kw.rune().to_string()));
        assert_eq!(alias_form, rune_form, "{}", kw.name());
    }
    // the nine reserved aliases are refused by the lexer
    for alias in [
        "thurisaz", "wunjo", "haglaz", "jeran", "iwaz", "pertho", "algiz", "dagaz", "othalan",
    ] {
        assert_eq!(err(&format!("{alias};")).code, Code::E0007);
    }
}

#[test]
fn the_owner_examples_are_gebo_and_raido() {
    // `gebo fib` with a space is `return fib`; `gebo` glued to a name is one identifier
    let glued = ok(&format!("{}{};", Keyword::Return.rune(), r("fib")));
    let Top::Stmt(Stmt::Expr(e, _)) = &glued.tops[0] else {
        panic!()
    };
    assert!(matches!(&e.kind, ExprKind::Ident(id) if *id.name == r("gfib")));
    let spaced = ok(&format!("{} {};", Keyword::Return.rune(), r("fib")));
    let Top::Stmt(Stmt::Expr(e, _)) = &spaced.tops[0] else {
        panic!()
    };
    assert!(matches!(&e.kind, ExprKind::Return(Some(_))));
    let ascii = ok(r"gebo \fib;");
    assert_eq!(ascii, spaced);
    let ascii = ok(r"raido \x ingwaz \xs { }");
    assert!(
        matches!(&ascii.tops[0], Top::Stmt(Stmt::Expr(e, _)) if matches!(&e.kind, ExprKind::Loop(_)))
    );
}

#[test]
fn declarations() {
    let chunk = ok(r"fehu \ff(\aa: \int, \bb: \list<\str>,) -> \option<\int> { gebo \some(\aa); }");
    let Some(Top::Item(Item::Fn(f))) = chunk.tops.first() else {
        panic!()
    };
    assert_eq!(&*f.name.name, r("ff"));
    assert_eq!(f.params.len(), 2);
    assert_eq!(&*f.params[1].name.name, r("bb"));
    assert!(
        matches!(&f.params[1].ty.kind, TypeExprKind::Name { name, args } if *name.name == r("list") && args.len() == 1)
    );
    assert!(
        matches!(&f.params[0].ty.kind, TypeExprKind::Name { name, .. } if *name.name == r("int"))
    );
    assert_eq!(f.body.stmts.len(), 1);
    let Top::Item(Item::Struct(s)) = &ok(r"sowilo \p { \x: \int, \y: \float, }").tops[0] else {
        panic!()
    };
    assert_eq!(s.fields.len(), 2);
    assert_eq!(&*s.fields[1].name.name, r("y"));
    let Top::Item(Item::Struct(s)) = &ok(r"sowilo \empty {}").tops[0] else {
        panic!()
    };
    assert_eq!(s.fields.len(), 0);
    let Top::Item(Item::Enum(e)) = &ok(r"ansuz \ee { \aa, \bb(\int), \pp(\int, \str) }").tops[0]
    else {
        panic!()
    };
    assert_eq!(e.variants.len(), 3);
    assert!(e.variants[0].payload.is_empty());
    assert_eq!(e.variants[2].payload.len(), 2);
    // a keyword is not a name
    let d = err(r"fehu \g() -> () { }");
    assert_eq!(d.code, Code::E0008);
    let d = err(&format!("fehu {}() -> () {{ }}", Keyword::Return.rune()));
    assert_eq!(d.code, Code::E1001);
    assert!(d.message.contains("keyword"), "{}", d.message);
}

#[test]
fn the_return_type_is_mandatory() {
    let d = err(r"fehu \ff() { }");
    assert_eq!(d.code, Code::E1001);
    assert!(d.message.contains("return type"), "{}", d.message);
    ok(r"fehu \ff() -> () { }");
}

#[test]
fn statements() {
    let chunk = ok(r"laukaz \x = 1; laukaz uruz \y: \int = 2; laukaz _ = 3; \x = \y + 1;");
    assert_eq!(chunk.tops.len(), 4);
    let Top::Stmt(Stmt::Let(l)) = &chunk.tops[0] else {
        panic!()
    };
    assert!(!l.mutable);
    assert!(l.ty.is_none());
    assert!(matches!(l.target, BindTarget::Name(ref n) if *n.name == r("x")));
    let Top::Stmt(Stmt::Let(l)) = &chunk.tops[1] else {
        panic!()
    };
    assert!(l.mutable);
    assert!(l.ty.is_some());
    let Top::Stmt(Stmt::Let(l)) = &chunk.tops[2] else {
        panic!()
    };
    assert!(matches!(l.target, BindTarget::Wild(_)));
    let Top::Stmt(Stmt::Assign(a)) = &chunk.tops[3] else {
        panic!()
    };
    assert!(matches!(&a.target.kind, ExprKind::Ident(_)));
    let d = err(r"laukaz uruz _ = 1;");
    assert_eq!(d.code, Code::E1001);
    let d = err(r"laukaz 1 = 1;");
    assert_eq!(d.code, Code::E1001);
    let d = err(r"laukaz \x = ;");
    assert_eq!(d.code, Code::E1001);
}

#[test]
fn assignment_targets() {
    for text in [
        r"\x = 1;",
        r"\x.\y = 1;",
        r"\x[0] = 1;",
        r"\x[0].\y[\z].\w = 1;",
    ] {
        let chunk = ok(text);
        assert!(
            matches!(&chunk.tops[0], Top::Stmt(Stmt::Assign(_))),
            "{text}"
        );
    }
    for text in [
        r"1 = \x;",
        r"\ff() = 1;",
        r"(\x) = 1;",
        r"-\x = 1;",
        r"[1] = \x;",
        r"1 + \x = 2;",
    ] {
        let d = err(text);
        assert_eq!(d.code, Code::E1004, "{text}: {}", d.message);
        assert!(d.message.contains("place"), "{}", d.message);
    }
    // an assignment is a statement, not an expression
    let d = err(r"\x = \y = 1;");
    assert_eq!(d.code, Code::E1001);
    let d = err(r"\ff(\x = 1);");
    assert_eq!(d.code, Code::E1001);
    assert!(
        d.notes
            .iter()
            .any(|n| n.contains("assignment is a statement")),
        "{d:?}"
    );
    // a name in parentheses is still not a place
    let d = err(r"(\x) = 1;");
    assert_eq!(d.code, Code::E1004);
    assert!(d.notes.iter().any(|n| n.contains("parentheses")), "{d:?}");
    // but a field or an element of one is
    for text in [r"(\x).\y = 1;", r"(\x)[0] = 1;"] {
        let chunk = ok(text);
        assert!(
            matches!(&chunk.tops[0], Top::Stmt(Stmt::Assign(_))),
            "{text}"
        );
    }
}

#[test]
fn a_block_takes_the_value_of_its_last_expression() {
    let chunk = ok(r"laukaz \x = { 1; 2; 3 };");
    let Top::Stmt(Stmt::Let(l)) = &chunk.tops[0] else {
        panic!()
    };
    let ExprKind::Block(b) = &l.value.kind else {
        panic!()
    };
    assert_eq!(b.stmts.len(), 2);
    assert!(matches!(
        b.tail.as_deref().map(|t| &t.kind),
        Some(ExprKind::Int(3))
    ));
    let chunk = ok(r"laukaz \x = { 1; 2; 3; };");
    let Top::Stmt(Stmt::Let(l)) = &chunk.tops[0] else {
        panic!()
    };
    let ExprKind::Block(b) = &l.value.kind else {
        panic!()
    };
    assert_eq!(b.stmts.len(), 3);
    assert!(b.tail.is_none());
    // a block may start with a binding or an assignment
    let chunk = ok(r"laukaz \x = { laukaz \y = 1; \y + 1 };");
    let Top::Stmt(Stmt::Let(l)) = &chunk.tops[0] else {
        panic!()
    };
    let ExprKind::Block(b) = &l.value.kind else {
        panic!()
    };
    assert!(matches!(&b.stmts[..], [Stmt::Let(_)]));
    assert!(b.tail.is_some());
    let chunk = ok(r"laukaz \x = { \y = 1; \y };");
    let Top::Stmt(Stmt::Let(l)) = &chunk.tops[0] else {
        panic!()
    };
    let ExprKind::Block(b) = &l.value.kind else {
        panic!()
    };
    assert!(matches!(&b.stmts[..], [Stmt::Assign(_)]));
    // the first statement is a statement: a map literal in it needs parentheses
    let d = err(r"laukaz \x = { 1: 2, \y };");
    assert_eq!(d.code, Code::E1001);
}

#[test]
fn a_block_form_expression_needs_no_semicolon_as_a_statement() {
    for text in [
        r"isaz \pp { }",
        r"isaz \pp { } ehwaz { }",
        r"mannaz \x { }",
        r"raido { }",
    ] {
        let chunk = ok(text);
        assert!(
            matches!(&chunk.tops[0], Top::Stmt(Stmt::Expr(_, Semicolon::Absent))),
            "{text}"
        );
        let chunk = ok(&format!("{text} 1;"));
        assert_eq!(chunk.tops.len(), 2);
    }
    // with `;` it is a statement like any other
    let chunk = ok(r"isaz \pp { }; 1 + 2;");
    assert_eq!(chunk.tops.len(), 2);
    assert!(matches!(
        &chunk.tops[0],
        Top::Stmt(Stmt::Expr(_, Semicolon::Present))
    ));
    // inside a block: before the closing brace it is the value of the block
    let chunk = ok(r"isaz \pp { isaz \pp { 1 } }");
    let Top::Stmt(Stmt::Expr(e, _)) = &chunk.tops[0] else {
        panic!()
    };
    let ExprKind::If(outer) = &e.kind else {
        panic!()
    };
    assert!(outer.then.tail.is_some());
    // after a `;` it is a statement and the block has no value
    let chunk = ok(r"isaz \pp { isaz \pp { 1 }; }");
    let Top::Stmt(Stmt::Expr(e, _)) = &chunk.tops[0] else {
        panic!()
    };
    let ExprKind::If(outer) = &e.kind else {
        panic!()
    };
    assert!(outer.then.tail.is_none());
    assert_eq!(outer.then.stmts.len(), 1);
    // after another statement it is still a statement, without `;`
    let chunk = ok(r"isaz \pp { 1; isaz \pp { 1 } }");
    let Top::Stmt(Stmt::Expr(e, _)) = &chunk.tops[0] else {
        panic!()
    };
    let ExprKind::If(outer) = &e.kind else {
        panic!()
    };
    assert!(outer.then.tail.is_some());
}

#[test]
fn other_expressions_need_a_semicolon() {
    let d = err("1 + 2");
    assert_eq!(d.code, Code::E1001);
    assert!(d.message.contains(';'));
    let d = err(r"laukaz \x = 1");
    assert_eq!(d.code, Code::E1001);
    assert!(
        d.incomplete,
        "at the end of the input the REPL reads on: {d:?}"
    );
    let d = err(r"laukaz \x = 1 2");
    assert_eq!(d.code, Code::E1001);
    assert!(!d.incomplete);
    let d = err(r"\x = 1");
    assert_eq!(d.code, Code::E1001);
    assert!(d.incomplete);
}

#[test]
fn a_statement_may_not_start_with_a_brace() {
    for text in [
        r"{ };",
        r"{ 1: 2 };",
        r"isaz \pp { { }; }",
        r"isaz \pp { 1; { 1: 2 } }",
    ] {
        let d = err(text);
        assert_eq!(d.code, Code::E1001, "{text}: {}", d.message);
        assert!(d.message.contains("map literal"), "{}", d.message);
    }
    // a map literal is fine where a value is wanted
    ok(r#"laukaz \mm = { "k": 1 };"#);
    ok(r"isaz \pp { \mm = { 1: 2 }; }");
    ok(r"fehu \ff() -> \map<\int, \int> { gebo { 1: 2 }; }");
    ok(r"laukaz \x = ({ 1: 2 });");
}

#[test]
fn declarations_are_top_level_only() {
    for text in [
        r"isaz \pp { fehu \ff() -> () { } }",
        r"isaz \pp { sowilo \ss { } }",
        r"isaz \pp { ansuz \ee { } }",
        r"raido { fehu \ff() -> () { } }",
    ] {
        let d = err(text);
        assert_eq!(d.code, Code::E1005, "{text}");
    }
}

#[test]
fn precedence_and_associativity() {
    // (1 + (2 * 3))
    let e = expr_of("1 + 2 * 3;");
    let ExprKind::Binary { op, lhs, rhs } = e.kind else {
        panic!()
    };
    assert_eq!(op, BinOp::Add);
    assert!(matches!(lhs.kind, ExprKind::Int(1)));
    assert!(matches!(rhs.kind, ExprKind::Binary { op: BinOp::Mul, .. }));
    // ((a - b) - c)
    let e = expr_of(r"\aa - \bb - \pp;");
    let ExprKind::Binary { lhs, .. } = e.kind else {
        panic!()
    };
    assert!(matches!(lhs.kind, ExprKind::Binary { op: BinOp::Sub, .. }));
    // a || (b && ((c + d) < e)): every level in one line
    let e = expr_of(r"\aa || \bb && \pp + \d < \ee;");
    let ExprKind::Binary { op, rhs, .. } = e.kind else {
        panic!()
    };
    assert_eq!(op, BinOp::Or);
    let ExprKind::Binary { op, rhs, .. } = rhs.kind else {
        panic!()
    };
    assert_eq!(op, BinOp::And);
    let ExprKind::Binary { op, lhs, .. } = rhs.kind else {
        panic!()
    };
    assert_eq!(op, BinOp::Lt);
    let ExprKind::Binary { op, .. } = lhs.kind else {
        panic!()
    };
    assert_eq!(op, BinOp::Add);
    // unary binds tighter than * and looser than a postfix
    let e = expr_of(r"-\x.\y * !\z;");
    let ExprKind::Binary {
        op: BinOp::Mul,
        lhs,
        rhs,
    } = e.kind
    else {
        panic!()
    };
    assert!(
        matches!(&lhs.kind, ExprKind::Unary { op: UnOp::Neg, operand } if matches!(&operand.kind, ExprKind::Field { .. }))
    );
    assert!(matches!(rhs.kind, ExprKind::Unary { op: UnOp::Not, .. }));
    // left to right for calls, fields and indexes
    let e = expr_of(r"\ff(1)[0].\gg(2).\h;");
    assert!(matches!(&e.kind, ExprKind::Field { name, .. } if *name.name == r("h")));
}

#[test]
fn comparisons_do_not_chain() {
    let d = err("1 < 2 < 3;");
    assert_eq!(d.code, Code::E1001);
    assert!(d.message.contains("chain"), "{}", d.message);
    ok("1 < 2;");
    let d = err("1 == 2 == 3;");
    assert_eq!(d.code, Code::E1001);
    ok(r"1 < 2 && 2 < 3;");
}

#[test]
fn literals_and_collections() {
    assert!(matches!(expr_of("();").kind, ExprKind::Unit));
    assert!(matches!(expr_of("tiwaz;").kind, ExprKind::Bool(true)));
    assert!(matches!(
        expr_of(&format!("{};", Keyword::False.rune())).kind,
        ExprKind::Bool(false)
    ));
    assert!(matches!(expr_of("0yᚢᚠ;").kind, ExprKind::Int(16)));
    assert!(matches!(expr_of("1.5e3;").kind, ExprKind::Float(1500.0)));
    assert!(matches!(expr_of(r#""a\nb";"#).kind, ExprKind::Str(s) if &*s == "a\nb"));
    assert!(matches!(expr_of("`a\nb`;").kind, ExprKind::Str(s) if &*s == "a\nb"));
    assert!(matches!(expr_of("[];").kind, ExprKind::List(l) if l.is_empty()));
    assert!(matches!(expr_of("[1, 2, 3,];").kind, ExprKind::List(l) if l.len() == 3));
    let chunk = ok(r#"laukaz \mm = { 1: 2, "k": [3], };"#);
    let Top::Stmt(Stmt::Let(l)) = &chunk.tops[0] else {
        panic!()
    };
    let ExprKind::Map(entries) = &l.value.kind else {
        panic!()
    };
    assert_eq!(entries.len(), 2);
    assert!(matches!(&entries[1].value.kind, ExprKind::List(l) if l.len() == 1));
    // at the start of a statement, `{` is nothing
    for text in ["{ };", "{ 1 };", "{ 1: 2 };"] {
        let d = err(text);
        assert_eq!(d.code, Code::E1001, "{text}: {}", d.message);
        assert!(d.message.contains("map literal"), "{text}: {}", d.message);
    }
    // `{ }` where a value is expected is an empty map
    let chunk = ok(r"laukaz \mm = { };");
    let Top::Stmt(Stmt::Let(l)) = &chunk.tops[0] else {
        panic!()
    };
    assert!(matches!(&l.value.kind, ExprKind::Map(entries) if entries.is_empty()));
    // a key is any expression, and a value may be a block
    let chunk = ok(r"laukaz \mm = { (1 + 1): { 2; 3 } };");
    let Top::Stmt(Stmt::Let(l)) = &chunk.tops[0] else {
        panic!()
    };
    let ExprKind::Map(entries) = &l.value.kind else {
        panic!()
    };
    assert!(matches!(&entries[0].key.kind, ExprKind::Binary { .. }));
    assert!(matches!(&entries[0].value.kind, ExprKind::Block(_)));
    // a `laukaz` has no place after a key
    let d = err(r"laukaz \mm = { 1: laukaz \x = 2 };");
    assert_eq!(d.code, Code::E1001);
}

#[test]
fn calls_fields_and_ascription() {
    let e = expr_of(r"\ff(\x, 2,);");
    let ExprKind::Call { args, .. } = e.kind else {
        panic!()
    };
    assert_eq!(args.len(), 2);
    assert!(matches!(expr_of(r"\ff();").kind, ExprKind::Call { args, .. } if args.is_empty()));
    assert!(matches!(
        expr_of(r"(\x: \int);").kind,
        ExprKind::Ascribe { .. }
    ));
    // a parenthesized expression adds no node
    assert!(matches!(expr_of("(1);").kind, ExprKind::Int(1)));
    assert!(matches!(expr_of("((1));").kind, ExprKind::Int(1)));
    assert!(matches!(
        expr_of(r"(\xs[0]: \int);").kind,
        ExprKind::Ascribe { .. }
    ));
    // a keyword is not a field name
    let d = err(r"\x.laukaz;");
    assert_eq!(d.code, Code::E1001);
}

#[test]
fn postfix_does_not_apply_to_a_block_form() {
    let d = err(r"isaz \pp { 1 } ehwaz { 2 }.\x;");
    assert_eq!(d.code, Code::E1001);
    let d = err(r"mannaz \pp { _ => 1 }(2);");
    assert_eq!(d.code, Code::E1001);
    // parenthesized, it does
    ok(r"(isaz \pp { 1 } ehwaz { 2 }).\x;");
    ok(r"fehu \ff() -> \int { gebo (isaz \pp { 1 } ehwaz { 2 }).\abs(); }");
}

#[test]
fn conditionals() {
    let e = expr_of(r"isaz \aa { 1 } ehwaz isaz \bb { 2 } ehwaz { 3 };");
    let ExprKind::If(iff) = e.kind else { panic!() };
    assert!(iff.els.is_some());
    let ExprKind::If(inner) = iff.els.unwrap().kind else {
        panic!()
    };
    assert!(inner.els.is_some());
    assert!(matches!(inner.els.unwrap().kind, ExprKind::Block(_)));
    let d = err(r"isaz \aa 1 ehwaz { 2 };");
    assert_eq!(d.code, Code::E1001);
    let d = err(r"isaz \aa { 1 } ehwaz 2;");
    assert_eq!(d.code, Code::E1001);
    // `ehwaz` takes a block or another `isaz`: a name is neither
    let d = err(r"isaz \aa { 1 } ehwaz \bb { 2 };");
    assert_eq!(d.code, Code::E1001, "{}", d.message);
    ok("isaz tiwaz { }");
}

#[test]
fn matches() {
    let e = expr_of(r"mannaz \nn { 0 => 1, \some(\kk) => \kk, \red => 2, _ => 3, };");
    let ExprKind::Match(m) = e.kind else { panic!() };
    assert_eq!(m.arms.len(), 4);
    assert!(matches!(&m.arms[0].pat.kind, PatKind::Lit(Lit::Int(0))));
    assert!(matches!(&m.arms[1].pat.kind, PatKind::Ctor { args, .. } if args.len() == 1));
    assert!(matches!(&m.arms[2].pat.kind, PatKind::Bind(_)));
    assert!(matches!(&m.arms[3].pat.kind, PatKind::Wild));
    // a block body needs no comma; an expression body does
    ok(r"mannaz \x { 0 => { 1 } 1 => { 2 } }");
    ok(r"mannaz \x { 0 => { 1 }, 1 => 2, }");
    let d = err(r"mannaz \x { 0 => 1 1 => 2 }");
    assert_eq!(d.code, Code::E1001);
    // the patterns of the grammar
    ok(
        r#"mannaz \x { -1 => 1, -1.5 => 2, "s" => 3, tiwaz => 4, naudiz => 5, () => 6, \point(\aa, \bb) => 7 }"#,
    );
    let d = err(r"mannaz \x { \x + 1 => 1 }");
    assert_eq!(d.code, Code::E1001);
    let d = err(r"mannaz \x { (1) => 1 }");
    assert_eq!(d.code, Code::E1001);
    // a match with no arms parses; the checker rejects it
    ok(r"mannaz \x { }");
    // a block-form arm body
    ok(r"mannaz \x { 0 => isaz tiwaz { 1 } ehwaz { 2 }, 1 => raido { berkanan; } }");
}

#[test]
fn loops() {
    let ExprKind::Loop(l) = expr_of("raido { };").kind else {
        panic!()
    };
    assert!(matches!(l.kind, LoopKind::Forever));
    let ExprKind::Loop(l) = expr_of(r"raido \x { };").kind else {
        panic!()
    };
    assert!(matches!(l.kind, LoopKind::While(_)));
    let ExprKind::Loop(l) = expr_of(r"raido \x ingwaz \xs { };").kind else {
        panic!()
    };
    assert!(matches!(l.kind, LoopKind::ForEach { .. }));
    let ExprKind::Loop(l) = expr_of("raido _ ingwaz 10 { };").kind else {
        panic!()
    };
    assert!(matches!(
        l.kind,
        LoopKind::ForEach {
            var: BindTarget::Wild(_),
            ..
        }
    ));
    let d = err(r"raido \x ingwaz { };");
    assert_eq!(d.code, Code::E1001);
    ok(r"raido \x + 1 > 2 { };");
    // the loop variable is a plain name, not a pattern
    let d = err(r"raido \some(\x) ingwaz \xs { };");
    assert_eq!(d.code, Code::E1001);
}

#[test]
fn closures() {
    let ExprKind::Closure(c) = expr_of(r"|\aa: \int| -> \int { \aa };").kind else {
        panic!()
    };
    assert_eq!(c.params.len(), 1);
    assert!(c.params[0].ty.is_some());
    assert!(c.ret.is_some());
    assert!(matches!(c.body, Body::Block(_)));
    let ExprKind::Closure(c) = expr_of(r"|\aa, \bb| \aa + \bb;").kind else {
        panic!()
    };
    assert_eq!(c.params.len(), 2);
    assert!(c.params[1].ty.is_none());
    assert!(c.ret.is_none());
    assert!(matches!(c.body, Body::Expr(_)));
    for text in [r"| | 1;", r"|| 1;"] {
        let ExprKind::Closure(c) = expr_of(text).kind else {
            panic!()
        };
        assert_eq!(c.params.len(), 0);
    }
    // trailing comma in the parameters
    let ExprKind::Closure(c) = expr_of(r"|\aa, \bb,| \aa;").kind else {
        panic!()
    };
    assert_eq!(c.params.len(), 2);
    // the body is a full expression up to the next comma or bracket
    let e = expr_of(r"\ff(|\x| \x + 1, 2);");
    let ExprKind::Call { args, .. } = e.kind else {
        panic!()
    };
    assert_eq!(args.len(), 2);
    assert!(
        matches!(&args[0].kind, ExprKind::Closure(c) if matches!(&c.body, Body::Expr(b) if matches!(b.kind, ExprKind::Binary { .. })))
    );
}

#[test]
fn return_break_and_continue() {
    assert!(matches!(expr_of("gebo 1;").kind, ExprKind::Return(Some(_))));
    assert!(matches!(expr_of("gebo;").kind, ExprKind::Return(None)));
    let chunk = ok(&format!(r"laukaz \xx = {{ {}; }};", Keyword::Return.rune()));
    let Top::Stmt(Stmt::Let(l)) = &chunk.tops[0] else {
        panic!()
    };
    let ExprKind::Block(b) = &l.value.kind else {
        panic!()
    };
    assert!(
        matches!(&b.stmts[..], [Stmt::Expr(e, Semicolon::Present)] if matches!(e.kind, ExprKind::Return(None)))
    );
    assert!(matches!(expr_of("berkanan;").kind, ExprKind::Break));
    assert!(matches!(expr_of("kauna;").kind, ExprKind::Continue));
    // `gebo` before a closing brace has no operand
    let e = expr_of(r"isaz \pp { gebo }");
    let ExprKind::If(iff) = e.kind else { panic!() };
    let Some(tail) = iff.then.tail else { panic!() };
    assert!(matches!(tail.kind, ExprKind::Return(None)));
    // after a block-form operand there is no postfix
    ok(r"gebo isaz \pp { 1 } ehwaz { 2 };");
    let d = err(r"gebo isaz \pp { 1 } ehwaz { 2 }.\x;");
    assert_eq!(d.code, Code::E1001);
}

#[test]
fn types() {
    let t = |text: &str| {
        let chunk = ok(&format!(r"laukaz \x: {text} = 1;"));
        let Top::Stmt(Stmt::Let(l)) = &chunk.tops[0] else {
            panic!()
        };
        l.ty.clone().unwrap()
    };
    assert!(matches!(t("()").kind, TypeExprKind::Unit));
    assert!(matches!(t(r"\unit").kind, TypeExprKind::Name { .. }));
    assert!(matches!(t(r"\list<\int>").kind, TypeExprKind::Name { args, .. } if args.len() == 1));
    assert!(
        matches!(t(r"\map<\str, \int>").kind, TypeExprKind::Name { args, .. } if args.len() == 2)
    );
    assert!(
        matches!(t(r"(\int) -> \bool").kind, TypeExprKind::Fn { params, .. } if params.len() == 1)
    );
    assert!(matches!(t(r"() -> \int").kind, TypeExprKind::Fn { params, .. } if params.is_empty()));
    assert!(
        matches!(t(r"((\int) -> \int, \str) -> \bool").kind, TypeExprKind::Fn { params, .. } if params.len() == 2)
    );
    assert!(
        matches!(t(r"\list<\option<\int>>").kind, TypeExprKind::Name { args, .. } if args.len() == 1)
    );
    // type arguments are counted by the checker, not by the parser
    ok(r"laukaz \x: \int<\int> = 1;");
    let d = err(r"laukaz \x: (\int) = 1;");
    assert_eq!(d.code, Code::E1001);
    assert!(d.message.contains("function type"), "{}", d.message);
    let d = err(r"laukaz \x: \list<\int = 1;");
    assert_eq!(d.code, Code::E1001);
    let d = err(r"laukaz \x: 1 = 1;");
    assert_eq!(d.code, Code::E1001);
}

#[test]
fn repl_entries() {
    // a trailing expression is the value of the entry
    let chunk = parse_chunk(&lex(b"1 + 2").unwrap()).unwrap();
    assert!(chunk.tops.is_empty());
    assert!(chunk.tail.is_some());
    let chunk = parse_chunk(&lex(b"1 + 2; 3").unwrap()).unwrap();
    assert_eq!(chunk.tops.len(), 1);
    assert!(chunk.tail.is_some());
    let chunk = parse_chunk(&lex(b"1 + 2;").unwrap()).unwrap();
    assert!(chunk.tail.is_none());
    let text = r"laukaz \x = 5";
    let chunk = parse_chunk(&lex(text.as_bytes()).unwrap()).unwrap();
    assert!(chunk.tail.is_none());
    assert!(matches!(&chunk.tops[0], Top::Stmt(Stmt::Let(_))));
    let text = r"\x = 6";
    let chunk = parse_chunk(&lex(text.as_bytes()).unwrap()).unwrap();
    assert!(matches!(&chunk.tops[0], Top::Stmt(Stmt::Assign(_))));
    let text = r"isaz \pp { 1 } ehwaz { 2 }";
    let chunk = parse_chunk(&lex(text.as_bytes()).unwrap()).unwrap();
    assert!(
        chunk.tail.is_some(),
        "a block-form expression is shown too in the REPL"
    );
    let empty = parse_chunk(&lex(b"").unwrap()).unwrap();
    assert!(empty.tops.is_empty() && empty.tail.is_none());
    let text = r"laukaz \x = 1; \x + 1";
    let chunk = parse_chunk(&lex(text.as_bytes()).unwrap()).unwrap();
    assert_eq!(chunk.tops.len(), 1);
    assert!(chunk.tail.is_some());
    // a file refuses what the REPL accepts
    assert_eq!(err("1 + 2").code, Code::E1001);
    assert_eq!(err(r"laukaz \x = 5").code, Code::E1001);
}

#[test]
fn incomplete_input_is_marked_so_the_repl_reads_on() {
    for text in [
        r"isaz \pp {",
        r"fehu \ff() -> \int {",
        r"mannaz \x {",
        r"mannaz \x { 1 =>",
        r"[1, 2",
        r"(1 +",
        r"|\x|",
        r"laukaz \x =",
        "1 +",
        r"/* a comment",
        r"\ff(",
        r"sowilo \ss {",
        r"ansuz \ee { \aa,",
    ] {
        let d = err(text);
        assert!(d.incomplete, "{text:?}: {d:?}");
    }
    for text in [
        r"isaz \pp { } ehwaz 1",
        "1 + )",
        r"laukaz \x = 1 2",
        "gebo gebo",
        r"\x = = 1",
        "{ 1: 2",
    ] {
        let d = err(text);
        assert!(!d.incomplete, "{text:?}: {d:?}");
    }
    // a whole `isaz` is a file by itself: nothing is missing
    ok(r"isaz \pp { 1 }");
}

/// Run `f` on a thread with `bytes` of stack. A stack overflow in it aborts the
/// process, which is the loudest failure a test can have.
fn on_stack<T: Send + 'static>(bytes: usize, f: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new()
        .stack_size(bytes)
        .spawn(f)
        .unwrap_or_else(|e| panic!("could not start a thread: {e}"))
        .join()
        .unwrap_or_else(|_| panic!("the thread panicked"))
}

/// Every way the parser recurses: what it is called, the most levels that parse, and
/// how to build it to a given depth.
///
/// The rule of `SPEC.md` section 14: one level for each expression, pattern and type the
/// parser descends into, and for each link of a chain of operators, calls, indexes or
/// fields. Brackets and blocks count nothing by themselves. So `n` nested parentheses
/// are `n + 1` levels (the statement is one), a chain of `n` operators is `n + 1`, and
/// `n` nested constructor patterns are `n + 2` (the statement, and the `_` at the end).
/// One way the parser recurses: its name, the most levels that parse, and how to build
/// it to a given depth.
type DeepCase = (&'static str, usize, Box<dyn Fn(usize) -> String>);

fn deep_cases() -> Vec<DeepCase> {
    let list_open = format!("{}<", r("list"));
    vec![
        (
            "parentheses",
            255,
            Box::new(|n| format!("{}1{};", "(".repeat(n), ")".repeat(n))),
        ),
        (
            "lists",
            255,
            Box::new(|n| format!("{}1{};", "[".repeat(n), "]".repeat(n))),
        ),
        (
            "unary operators",
            255,
            Box::new(|n| format!("{}1;", "-".repeat(n))),
        ),
        (
            "binary operators",
            255,
            Box::new(|n| format!("1{};", " + 1".repeat(n))),
        ),
        (
            "fields",
            255,
            Box::new(|n| format!(r"\xx{};", ".\\yy".repeat(n))),
        ),
        (
            "indexes",
            255,
            Box::new(|n| format!(r"\xx{};", "[0]".repeat(n))),
        ),
        (
            "calls",
            255,
            Box::new(|n| format!(r"\yy{};", "()".repeat(n))),
        ),
        (
            "blocks of `isaz`",
            255,
            Box::new(|n| format!("{}1{}", "isaz tiwaz { ".repeat(n), " }".repeat(n))),
        ),
        (
            // each `isaz` of the chain is one level, and the block of the last holds `1`
            "`ehwaz isaz` chains",
            255,
            Box::new(|n| {
                format!(
                    "isaz tiwaz {{ 1 }}{}",
                    " ehwaz isaz tiwaz { 1 }".repeat(n - 1)
                )
            }),
        ),
        (
            "closures",
            255,
            Box::new(|n| format!("{}1;", "|| ".repeat(n))),
        ),
        (
            "arms of `mannaz`",
            255,
            Box::new(|n| {
                format!(
                    r"mannaz \xx {{ _ => {}1{}",
                    r"mannaz \xx { _ => ".repeat(n - 1),
                    " }".repeat(n)
                )
            }),
        ),
        (
            "type arguments",
            255,
            Box::new(move |n: usize| {
                format!(
                    r"laukaz \xx: {}{}{} = 1;",
                    list_open.repeat(n),
                    r("int"),
                    ">".repeat(n)
                )
            }),
        ),
        (
            "constructor patterns",
            254,
            Box::new(|n| {
                format!(
                    r"mannaz \xx {{ {}_{} => 1 }}",
                    r"\aa(".repeat(n),
                    ")".repeat(n)
                )
            }),
        ),
    ]
}

/// The stack the parser may use at the limits: a quarter of `host_stack_bytes`, as the
/// spec promises. Measured in a debug build on 2026-12-18: every case below, at the
/// limit and at eight times past it, fits in 6 MiB and overflows 5 MiB. The quarter
/// leaves room for that to grow two and a half times before this test aborts.
const PARSE_BUDGET: usize = HOST_STACK_BYTES / 4;

fn parse_on_budget(src: String) -> Result<Chunk, Diagnostic> {
    on_stack(PARSE_BUDGET, move || lex_and_parse(src.as_bytes()))
}

#[test]
fn nesting_is_limited_exactly() {
    for (what, most, build) in deep_cases() {
        let src = build(most);
        match parse_on_budget(src.clone()) {
            Ok(_) => {}
            Err(d) => panic!("{what}: {most} levels must parse, got {d:?}\n{src}"),
        }
        let deeper = build(most + 1);
        let d = parse_on_budget(deeper.clone())
            .err()
            .unwrap_or_else(|| panic!("{what}: {} levels must be E1002", most + 1));
        assert_eq!(d.code, Code::E1002, "{what}: {}", d.message);
        assert!(!d.incomplete, "{what}: {d:?}");
        assert!(
            d.span.start > 0 && (d.span.start as usize) < deeper.len(),
            "{what}: {}",
            d.span.start
        );
        assert!(d.message.contains("256"), "{what}: {}", d.message);
        // far past the limit is the same error, and just as fast
        let far = build(most * 8);
        match parse_on_budget(far) {
            Err(d) if d.code == Code::E1002 => {}
            other => panic!("{what}: {} levels must be E1002, got {other:?}", most * 8),
        }
    }
}

#[test]
fn what_is_flat_is_not_limited() {
    let items: Vec<&str> = vec!["1"; 20_000];
    let joined = items.join(", ");
    for text in [
        "1;".repeat(20_000),
        format!(r"laukaz \xx = {{ {} }};", "1;".repeat(20_000)),
        format!("[{joined}];"),
        format!(r"\ff({joined});"),
        // a `mannaz` is a statement without `;`, and a lone `;` is no statement
        format!(r"mannaz \xx {{ {} }}", "1 => 2, ".repeat(20_000)),
        format!(r"sowilo \ss {{ {} }}", r"\p: \int,".repeat(20_000)),
        format!(r"ansuz \ee {{ {} }}", r"\p, ".repeat(20_000)),
        format!(r"fehu \ff({}) -> () {{ }}", r"\p: \int,".repeat(20_000)),
    ] {
        match parse_on_budget(text.clone()) {
            Ok(chunk) => assert!(!chunk.spans.is_empty()),
            Err(d) => panic!("flat input must parse, got {d:?}"),
        }
    }
}

#[test]
fn spans_point_at_the_nodes() {
    let text = r"laukaz \abd = 1 + 2;";
    let chunk = ok(text);
    let Top::Stmt(Stmt::Let(l)) = &chunk.tops[0] else {
        panic!()
    };
    let value_span = chunk.span(l.value.id);
    assert_eq!(
        &text[value_span.start as usize..value_span.end as usize],
        "1 + 2"
    );
    assert_eq!(chunk.span(l.id), Span::new(0, text.len()));
    let ExprKind::Binary { lhs, .. } = &l.value.kind else {
        panic!()
    };
    let s = chunk.span(lhs.id);
    assert_eq!(&text[s.start as usize..s.end as usize], "1");
    // a foreign id gives an empty span
    assert!(chunk.span(NodeId(u32::MAX)).is_empty());
}

#[test]
fn random_token_streams_never_panic() {
    let mut state: u64 = 0xDEAD_BEEF_CAFE_F00D;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let words = [
        "fehu", "laukaz", "isaz", "ehwaz", "mannaz", "raido", "gebo", "berkanan", "kauna",
        "ingwaz", "tiwaz", "naudiz", "uruz", "sowilo", "ansuz", r"\x", r"\y", "(", ")", "{", "}",
        "[", "]", ",", ";", ":", "->", "=>", "=", "==", "<", ">", "+", "-", "*", "!", "&&", "||",
        "|", ".", "_", "1", "2.5", "\"s\"", "/* c */", "# c\nn",
    ];
    let mut good = 0usize;
    let mut incomplete = 0usize;
    for _ in 0..30_000 {
        let len = (next() % 12) as usize;
        let mut text = String::new();
        for _ in 0..len {
            text.push_str(
                words
                    .get((next() as usize) % words.len())
                    .copied()
                    .unwrap_or(""),
            );
            text.push(' ');
        }
        match parse_source(text.as_bytes()) {
            Ok(chunk) => {
                good += 1;
                assert_eq!(
                    !chunk.spans.is_empty(),
                    !chunk.tops.is_empty() || chunk.tail.is_some()
                );
            }
            Err(d) => {
                assert!(d.span.start <= d.span.end, "{d:?}");
                if d.incomplete {
                    incomplete += 1;
                }
            }
        }
    }
    assert!(
        good > 1000 && incomplete > 300,
        "good {good}, incomplete {incomplete}"
    );
}

#[test]
fn no_tokens_is_an_empty_chunk() {
    let chunk = parse(&[]).unwrap();
    assert!(chunk.tops.is_empty());
    assert!(chunk.tail.is_none());
    assert!(chunk.spans.is_empty());
}

#[test]
fn the_table_of_parentheses_that_made_no_node_is_sorted_and_complete() {
    // the table holds the `(` of each pair, sorted. In `(((1)) + (2)) * \ff(3);` the
    // pairs are 0 with 12, 1 with 5, 2 with 4, and 9 with 11: four of them. The `(` of the
    // call, at 19, made a node and is not in it.
    let chunk = ok(r"(((1)) + (2)) * \ff(3);");
    assert_eq!(opens(&chunk), [0, 1, 2, 9]);
    for at in [0, 1, 2, 9] {
        assert!(chunk.is_redundant_paren(at));
    }
    for at in [3, 4, 5, 6, 7, 8, 10, 11, 12, 19] {
        assert!(!chunk.is_redundant_paren(at), "{at}");
    }
    // the `(` of an ascription and of `()` made a node: only the pair around it is noted
    assert_eq!(opens(&ok(r"((1: \int));")), [0]);
    assert_eq!(opens(&ok("(());")), [0]);
    assert_eq!(opens(&ok(r"\ff((1));")), [4]);
    assert!(ok("1;").parens.is_empty());
}

/// Where the pairs of parentheses that made no node open.
fn opens(chunk: &Chunk) -> Vec<u32> {
    chunk.parens.iter().map(|paren| paren.open).collect()
}

/// The binary expression `e` stands for, in a test.
fn binary(e: &Expr) -> (&BinOp, &Expr, &Expr) {
    match &e.kind {
        ExprKind::Binary { op, lhs, rhs } => (op, lhs, rhs),
        other => panic!("not a binary expression: {other:?}"),
    }
}

#[test]
fn a_pair_of_parentheses_that_made_no_node_says_which_expression_it_wraps() {
    // The formatter writes the comments that stood before a `)` of such a pair where the
    // expression the pair wraps ends, and must know which one that is: in a chain, the
    // pairs of an operand close where the operand ends, not where the chain does.
    let source = r"(1 + (2)) * \ff((3)) + (4);";
    let chunk = ok(source);
    let e = expr_of(source);
    let (add, product, four) = binary(&e);
    assert_eq!(*add, BinOp::Add);
    let (mul, sum, call) = binary(product);
    assert_eq!(*mul, BinOp::Mul);
    let (plus, one, two) = binary(sum);
    assert_eq!(*plus, BinOp::Add);
    let ExprKind::Call { args, .. } = &call.kind else {
        panic!("not a call: {call:?}");
    };
    let three = args.first().unwrap();
    // `(1 + (2))`, and `(2)`, which closes next to it
    assert_eq!(chunk.redundant_paren(0), Some(sum.id));
    assert_eq!(chunk.redundant_paren(5), Some(two.id));
    // the argument of the call, and the last operand
    assert_eq!(chunk.redundant_paren(16), Some(three.id));
    assert_eq!(chunk.redundant_paren(23), Some(four.id));
    // the `(` of the call made a node
    assert_eq!(chunk.redundant_paren(15), None);
    assert_eq!(chunk.redundant_paren(12), None);
    // a node inside two pairs is the one both wrap
    let chunk = ok("(((1)));");
    assert_eq!(
        chunk
            .parens
            .iter()
            .map(|paren| (paren.open, paren.wraps))
            .collect::<Vec<_>>(),
        [(0, one.id), (1, one.id), (2, one.id)]
    );
}
