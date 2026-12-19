//! Comments around the line breaks of a chain.
//!
//! A comment after an operator of a chain ends the line it is on, or opens the line of
//! the operand, or opens a line of its own with the operand after it, or stands in the
//! middle of the line. Formatting moves it from one of those places to another when it
//! breaks the line. In every place where a chain can stand, each of them must format the
//! same way again, in either spelling, and the code after the comment must be broken by
//! width like any other.

use erilaz_fmt::format_source;

#[path = "support/layout.rs"]
mod layout;
#[path = "support/par.rs"]
mod par;

fn fmt(src: &str, ascii: bool, what: &str) -> String {
    match format_source(src.as_bytes(), ascii) {
        Ok(text) => text,
        Err(d) => panic!(
            "{what}: not formatted: {} at byte {}\n{src}",
            d.message, d.span.start
        ),
    }
}

/// The places of the chain, with `{a}`, `{b}` and `{c}` for three names, `{cm}` for a
/// block comment and `{ct}` for one that ends a line. The forms with a block comment on a
/// line of its own and the code after it are those the formatter writes when it moves a
/// comment down: formatting them again must leave them as they are.
const PLACEMENTS: &[(&str, &str)] = &[
    (
        "after an operator, trailing the line",
        "{a} ||  {ct}\n{b} || {c}",
    ),
    (
        "after an operator, on a line of its own",
        "{a} ||\n{ct}\n{b} || {c}",
    ),
    (
        "after an operator, a block comment ending the line",
        "{a} || {cm}\n{b} || {c}",
    ),
    (
        "after an operator, a block comment opening the line",
        "{a} ||\n{cm} {b} || {c}",
    ),
    (
        "after an operator, in the middle of the line",
        "{a} || {cm} {b} || {c}",
    ),
    (
        "before the last operand, trailing",
        "{a} || {b} ||  {ct}\n{c}",
    ),
    (
        "before the last operand, on a line of its own",
        "{a} || {b} ||\n{ct}\n{c}",
    ),
    (
        "before the last operand, a block comment ending the line",
        "{a} || {b} || {cm}\n{c}",
    ),
    (
        "before the last operand, a block comment opening the line",
        "{a} || {b} ||\n{cm} {c}",
    ),
    ("before an operator, trailing", "{a}  {ct}\n|| {b} || {c}"),
    (
        "before an operator, on a line of its own",
        "{a}\n{ct}\n|| {b} || {c}",
    ),
    (
        "before an operator, in the middle of the line",
        "{a} {cm} || {b} || {c}",
    ),
    (
        "in a chain to the left, before its operator and its operand",
        "(({a}){cm} || {b}) ||{cm} ({c} - 0)",
    ),
    ("trailing, then a blank line", "{a} ||  {ct}\n\n{b} || {c}"),
    (
        "after an operand and before an operator, trailing",
        "{a} || {b}  {ct}\n|| {c}",
    ),
    (
        "before the first operand, in the middle of the line",
        "{cm} {a} || {b} || {c}",
    ),
    (
        "before the first operand, on a line of its own",
        "{ct}\n{a} || {b} || {c}",
    ),
    (
        "after an operator, and again after the next",
        "{a} ||  {ct}\n{b} || {cm} {c}",
    ),
    (
        "in a chain in parentheses that are dropped",
        "({a} ||  {ct}\n{b} || {c})",
    ),
    (
        "in an operand in parentheses that are kept",
        "{a} - ({ct}\n{b} - {c})",
    ),
    (
        "after an operator, a block comment on a line of its own and the operand after it",
        "{a} ||\n{cm} {b} || {c}",
    ),
    (
        "before the last operand, a block comment on a line of its own and the operand after it",
        "{a} || {b} ||\n{cm} {c}",
    ),
    (
        "before an operator, a block comment on a line of its own and the operator after it",
        "{a}\n{cm} || {b} || {c}",
    ),
    (
        "before the first operand, a block comment on a line of its own and the operand after it",
        "\n{cm} {a} || {b} || {c}",
    ),
];

/// Where the chain stands: the source is `before`, the chain, `after`.
const CONTEXTS: &[(&str, &str, &str)] = &[
    ("a statement", "\\x = ", ";"),
    ("an item of a list", "\\x = [", "];"),
    ("in parentheses that are kept", "\\x = \\yyyyyyyy + (", ");"),
    ("an argument", "\\x = \\p(", ", 1);"),
    ("the value of a map entry", "\\x = { \\yyyyyyyy: ", " };"),
    (
        "the value of a map entry with a long key",
        "\\x = { \\xxxxxxxxxxxxxxxxxxxxxxxxxxx: ",
        " };",
    ),
    ("an index", "\\x = \\yyyyyyyy[", "];"),
    (
        "a statement of the body of a function",
        "fehu \\p() -> \\unit {\n    ",
        ";\n}\n",
    ),
    (
        "the value of a return",
        "fehu \\p() -> \\unit {\n    gebo ",
        ";\n}\n",
    ),
    ("the condition of a conditional", "isaz ", " {\n    1;\n}\n"),
    (
        "the scrutinee of a match",
        "\\x = mannaz ",
        " {\n    153 => 1,\n};\n",
    ),
    (
        "the body of an arm",
        "\\x = mannaz \\yyyyyyyy {\n    153 => ",
        ",\n};\n",
    ),
    ("the body of a closure", "\\x = |\\p| ", ";"),
    ("the value of a binding", "laukaz \\xx = ", ";\n"),
    ("under a unary operator", "\\x = !(", ");"),
    (
        "an operand of a tighter operator",
        "\\x = \\yyyyyyyy * (",
        ");",
    ),
];

/// Two comments, a block comment and one that ends a line.
const COMMENTS: &[(&str, &str)] = &[
    ("/* c */", "# c"),
    ("/* -> # not a comment here a=b */", "# not a comment here"),
];

/// The lengths of the three names: chosen to put the lines of the chain across the width.
fn lengths() -> Vec<(usize, usize, usize)> {
    let mut lengths = Vec::new();
    for a in [1, 4] {
        for b in (62..=76).step_by(2) {
            for c in [2, 6, 24] {
                lengths.push((a, b, c));
            }
        }
    }
    lengths
}

/// One source.
struct Case {
    what: String,
    src: String,
}

fn cases() -> Vec<Case> {
    let lengths = lengths();
    let mut cases = Vec::new();
    for (placement, body) in PLACEMENTS {
        for (context, before, after) in CONTEXTS {
            for (cm, ct) in COMMENTS {
                for &(la, lb, lc) in &lengths {
                    let src = before.to_string() + body + after;
                    let src = src
                        .replace("{cm}", cm)
                        .replace("{ct}", ct)
                        .replace("{a}", &format!("\\{}", "x".repeat(la)))
                        .replace("{b}", &format!("\\{}", "w".repeat(lb)))
                        .replace("{c}", &format!("\\{}", "h".repeat(lc)));
                    cases.push(Case {
                        what: format!("{placement}, as {context}, with {cm:?} and {ct:?}, names of {la}, {lb} and {lc}"),
                        src,
                    });
                }
            }
        }
    }
    cases
}

#[test]
fn comments_around_the_breaks_of_a_chain_format_the_same_way_again() {
    let cases = cases();
    let count = cases.len();
    assert_eq!(
        count,
        PLACEMENTS.len() * CONTEXTS.len() * COMMENTS.len() * lengths().len()
    );
    par::in_parallel(count, |case| check(&cases[case - 1]));
}

fn check(case: &Case) {
    let Case { what, src } = case;
    let ascii = fmt(src, true, what);
    let rune = fmt(src, false, what);

    // formatting once more changes nothing, in either spelling
    let again = fmt(&ascii, true, what);
    assert_eq!(
        again, ascii,
        "{what}: formatting the ASCII form once more changed it\n--- source\n{src}\n--- first\n{ascii}\n--- again\n{again}"
    );
    let again = fmt(&rune, false, what);
    assert_eq!(
        again, rune,
        "{what}: formatting the rune form once more changed it\n--- source\n{src}\n--- first\n{rune}\n--- again\n{again}"
    );

    // the rune form is the canonical one: the two spellings lead to the same files
    assert_eq!(
        fmt(&rune, true, what),
        ascii,
        "{what}: the ASCII form of the rune form differs\n--- source\n{src}\n--- ASCII\n{ascii}\n--- rune form as ASCII\n{}",
        fmt(&rune, true, what)
    );
    assert_eq!(
        fmt(&ascii, false, what),
        rune,
        "{what}: the rune form of the ASCII form differs\n--- source\n{src}\n--- rune form\n{rune}\n--- ASCII form as runes\n{}",
        fmt(&ascii, false, what)
    );

    // every line is broken where it can be, and no line is longer than the width
    for (form, text) in [("ASCII", &ascii), ("rune", &rune)] {
        if let Some(flaw) = layout::first_flaw(text) {
            panic!("{what}: {flaw}, in the {form} form\n--- source\n{src}\n--- formatted\n{text}");
        }
    }
}
