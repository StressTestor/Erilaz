//! The formatter on real programs: what it writes, and what it never changes.
//!
//! Every program is written in ASCII, as a keyboard types it, with what the formatter
//! writes for it. The rune form is checked against the same output re-spelled with the
//! tables of the lexer, so that the formatter's own spelling is what is tested.

#[path = "support/layout.rs"]
mod layout;

use erilaz_fmt::{format_chunk, format_source};
use erilaz_lexer::{TokenKind, lex};
use erilaz_syntax::parse_chunk;

/// The formatted file: in runes, or in ASCII.
fn fmt(src: &str, ascii: bool) -> String {
    match format_source(src.as_bytes(), ascii) {
        Ok(text) => text,
        Err(d) => panic!(
            "not formatted: {} at byte {}\nfor:\n{src}",
            d.message, d.span.start
        ),
    }
}

/// A program and what the formatter writes for it, in ASCII.
#[rustfmt::skip]
const GOLDEN: &[(&str, &str)] = &[

    // parentheses: dropped when no position needs them, kept or written again when one does
    (
        "1 + 2;",
        "1 + 2;\n",
    ),
    (
        "(1);",
        "1;\n",
    ),
    (
        "(1 + 2);",
        "1 + 2;\n",
    ),
    (
        "(1) + (2);",
        "1 + 2;\n",
    ),
    (
        "((1));",
        "1;\n",
    ),
    (
        "((1 + 2)) * 3;",
        "(1 + 2) * 3;\n",
    ),
    (
        "\\fx(1);",
        "\\fx(1);\n",
    ),
    (
        "\\fx((1));",
        "\\fx(1);\n",
    ),
    (
        "\\fx((1) - (2));",
        "\\fx(1 - 2);\n",
    ),
    (
        "gebo (\\fx(1) + \\fx(2));",
        "gebo \\fx(1) + \\fx(2);\n",
    ),
    (
        "isaz 1 < 2 { gebo 1; }",
        "isaz 1 < 2 {\n    gebo 1;\n}\n",
    ),
    (
        "1 * (2 + 3);",
        "1 * (2 + 3);\n",
    ),
    (
        "(1 + 2) * 3;",
        "(1 + 2) * 3;\n",
    ),
    (
        "(\\aa) + \\bb;",
        "\\aa + \\bb;\n",
    ),
    (
        "-\\aa * \\bb;",
        "-\\aa * \\bb;\n",
    ),
    (
        "!\\aa == \\bb;",
        "!\\aa == \\bb;\n",
    ),
    (
        "\\aa - -\\bb;",
        "\\aa - -\\bb;\n",
    ),
    (
        "- -\\aa;",
        "- -\\aa;\n",
    ),
    (
        "(\\aa + \\bb) - \\kk;",
        "\\aa + \\bb - \\kk;\n",
    ),
    (
        "\\aa - (\\bb - \\kk);",
        "\\aa - (\\bb - \\kk);\n",
    ),
    (
        "(\\aa < \\bb) == \\kk;",
        "(\\aa < \\bb) == \\kk;\n",
    ),

    // what is written again as it was
    (
        "\\aa + \\bb * \\kk - \\dd;",
        "\\aa + \\bb * \\kk - \\dd;\n",
    ),
    (
        "(\\fx)(1);",
        "\\fx(1);\n",
    ),
    (
        "(\\fx: \\int)(1);",
        "(\\fx: \\int)(1);\n",
    ),
    (
        "((1: \\int));",
        "(1: \\int);\n",
    ),
    (
        "(-\\aa).\\xx;",
        "(-\\aa).\\xx;\n",
    ),
    (
        "(\\aa + \\bb).\\xx();",
        "(\\aa + \\bb).\\xx();\n",
    ),
    (
        "laukaz \\mm = (1);",
        "laukaz \\mm = 1;\n",
    ),
    (
        "(\\aa)(\\bb)(\\kk);",
        "\\aa(\\bb)(\\kk);\n",
    ),
    (
        "[(1), (2 + 3)];",
        "[1, 2 + 3];\n",
    ),
    (
        "({ \"a\": 1 });",
        "({\"a\": 1});\n",
    ),
    (
        "({ 1 });",
        "({\n    1\n});\n",
    ),
    (
        "laukaz \\mm = { (1): 2 };",
        "laukaz \\mm = {1: 2};\n",
    ),
    (
        "laukaz \\mm = { ({ \"a\": 1 }): 2 };",
        "laukaz \\mm = {({\"a\": 1}): 2};\n",
    ),
    (
        "laukaz \\mm = {};",
        "laukaz \\mm = { };\n",
    ),

    // blocks, loops, matches and closures
    (
        "laukaz \\mm = { \"a\": 1, \"b\": 2 };",
        "laukaz \\mm = {\"a\": 1, \"b\": 2};\n",
    ),
    (
        "laukaz \\kk = |\\xx| ({ \\xx + 1 });",
        "laukaz \\kk = |\\xx| ({\n    \\xx + 1\n});\n",
    ),
    (
        "laukaz \\kk = |\\xx| \\xx + 1;",
        "laukaz \\kk = |\\xx| \\xx + 1;\n",
    ),
    (
        "laukaz \\kk = |\\xx| isaz \\xx { 1 } ehwaz { 2 };",
        "laukaz \\kk = |\\xx| (isaz \\xx {\n    1\n} ehwaz {\n    2\n});\n",
    ),
    (
        "raido (\\aa) { berkanan; }",
        "raido \\aa {\n    berkanan;\n}\n",
    ),
    (
        "raido ({ \\aa }) { berkanan; }",
        "raido ({\n    \\aa\n}) {\n    berkanan;\n}\n",
    ),
    (
        "raido |\\xx| \\xx { berkanan; }",
        "raido (|\\xx| \\xx) {\n    berkanan;\n}\n",
    ),
    (
        "mannaz (\\aa) { _ => 1 }",
        "mannaz \\aa {\n    _ => 1\n}\n",
    ),
    (
        "mannaz ({ \"a\": 1 }) { _ => 1 }",
        "mannaz ({\"a\": 1}) {\n    _ => 1\n}\n",
    ),
    (
        "mannaz \\aa { \\bb => ({ 1 }) }",
        "mannaz \\aa {\n    \\bb => {\n        1\n    }\n}\n",
    ),
    (
        "mannaz \\aa { \\bb => { 1 } }",
        "mannaz \\aa {\n    \\bb => {\n        1\n    }\n}\n",
    ),
    (
        "mannaz \\aa { \\bb => ({ \"k\": 1 }) }",
        "mannaz \\aa {\n    \\bb => ({\"k\": 1})\n}\n",
    ),
    (
        "mannaz \\aa { \\bb => |\\xx| \\xx }",
        "mannaz \\aa {\n    \\bb => |\\xx| \\xx\n}\n",
    ),
    (
        "mannaz \\aa { -1 => 1, -0 => 2, -0.5 => 3, \\xx => \\xx }",
        "mannaz \\aa {\n    -1 => 1,\n    -0 => 2,\n    -0.5 => 3,\n    \\xx => \\xx\n}\n",
    ),
    (
        "mannaz \\aa { \\some(\\bb, \\kk) => \\bb, \\none() => 0, () => 2, tiwaz => 3 }",
        "mannaz \\aa {\n    \\some(\\bb, \\kk) => \\bb,\n    \\none() => 0,\n    () => 2,\n    tiwaz => 3\n}\n",
    ),
    (
        "isaz 1 < 2 { gebo 1; } ehwaz isaz 3 < 4 { gebo 2; } ehwaz { gebo 3; }",
        "isaz 1 < 2 {\n    gebo 1;\n} ehwaz isaz 3 < 4 {\n    gebo 2;\n} ehwaz {\n    gebo 3;\n}\n",
    ),
    (
        "isaz (1) < 2 { gebo 1; }",
        "isaz 1 < 2 {\n    gebo 1;\n}\n",
    ),
    (
        "({ 1; ({ 2 }) });",
        "({\n    1;\n    ({\n        2\n    })\n});\n",
    ),
    (
        "({ 1; \\aa + \\bb });",
        "({\n    1;\n    \\aa + \\bb\n});\n",
    ),
    (
        "({ 1; isaz \\aa { 2 } });",
        "({\n    1;\n    isaz \\aa {\n        2\n    }\n});\n",
    ),
    (
        "raido \\xx ingwaz \\xs { \\println(\\xx); }",
        "raido \\xx ingwaz \\xs {\n    \\println(\\xx);\n}\n",
    ),
    (
        "raido \\xx ingwaz (\\xs) { \\println(\\xx); }",
        "raido \\xx ingwaz \\xs {\n    \\println(\\xx);\n}\n",
    ),
    (
        "sowilo \\pp { \\xx: \\int, }",
        "sowilo \\pp {\n    \\xx: \\int,\n}\n",
    ),
    (
        "sowilo \\pp { \\xx: \\int, \\yy: \\list<\\map<\\str, \\int>> }",
        "sowilo \\pp {\n    \\xx: \\int,\n    \\yy: \\list<\\map<\\str, \\int>>,\n}\n",
    ),

    // declarations
    (
        "sowilo \\pp { }",
        "sowilo \\pp { }\n",
    ),
    (
        "sowilo \\pp { /* c */ }",
        "sowilo \\pp { /* c */ }\n",
    ),
    (
        "sowilo \\pp {\n    # x\n}",
        "sowilo \\pp {\n    # x\n}\n",
    ),
    (
        "ansuz \\ee { \\aa, \\bb(\\int, \\float), }",
        "ansuz \\ee {\n    \\aa,\n    \\bb(\\int, \\float),\n}\n",
    ),
    (
        "ansuz \\ee { }",
        "ansuz \\ee { }\n",
    ),
    (
        "fehu \\ff() -> () { }",
        "fehu \\ff() -> () { }\n",
    ),
    (
        "fehu \\ff(\\aa: \\int, \\bb: \\list<\\int>) -> \\option<\\int> { gebo \\none; }",
        "fehu \\ff(\\aa: \\int, \\bb: \\list<\\int>) -> \\option<\\int> {\n    gebo \\none;\n}\n",
    ),
    (
        "fehu \\ff(\\aa: (\\int, \\str) -> \\bool) -> \\unit { }",
        "fehu \\ff(\\aa: (\\int, \\str) -> \\bool) -> \\unit { }\n",
    ),
    (
        "laukaz \\ff = |\\aa: \\int, \\bb| -> \\int { \\aa + \\bb };",
        "laukaz \\ff = |\\aa: \\int, \\bb| -> \\int {\n    \\aa + \\bb\n};\n",
    ),
    (
        "laukaz \\gg = || 7;",
        "laukaz \\gg = || 7;\n",
    ),
    (
        "laukaz \\zz = -(\\aa + \\bb);",
        "laukaz \\zz = -(\\aa + \\bb);\n",
    ),
    (
        "laukaz \\zz = !(\\aa && \\bb);",
        "laukaz \\zz = !(\\aa && \\bb);\n",
    ),
    (
        "laukaz \\zz = \\aa[(\\bb)];",
        "laukaz \\zz = \\aa[\\bb];\n",
    ),
    (
        "\\aa[\\bb] = (\\kk);",
        "\\aa[\\bb] = \\kk;\n",
    ),
    (
        "laukaz \\uu = (\\none: \\option<\\int>);",
        "laukaz \\uu = (\\none: \\option<\\int>);\n",
    ),
    (
        "laukaz \\nn = -0;",
        "laukaz \\nn = -0;\n",
    ),
    (
        "laukaz uruz \\tt = 0;",
        "laukaz uruz \\tt = 0;\n",
    ),
    (
        "laukaz _ = 1;",
        "laukaz _ = 1;\n",
    ),
    (
        "gebo;",
        "gebo;\n",
    ),

    // statements
    (
        "berkanan;",
        "berkanan;\n",
    ),
    (
        "kauna;",
        "kauna;\n",
    ),
    (
        "raido { berkanan; }",
        "raido {\n    berkanan;\n}\n",
    ),
    (
        "1 # c\n+ 2;",
        "1  # c\n    + 2;\n",
    ),
    (
        "1 # c\n;",
        "1;  # c\n",
    ),
    (
        "/* a */ 1;",
        "/* a */ 1;\n",
    ),
    (
        "1; /* a */",
        "1;  /* a */\n",
    ),

    // comments: where they stay and how they end their line
    (
        "1; # a",
        "1;  # a\n",
    ),
    (
        "# a\n# b\n1;",
        "# a\n# b\n1;\n",
    ),
    (
        "1;\n\n\n2;",
        "1;\n\n2;\n",
    ),
    (
        "\\fx(1 # c\n, 2);",
        "\\fx(\n    1,  # c\n    2,\n);\n",
    ),
    (
        "[1, 2 # c\n];",
        "[\n    1,\n    2,  # c\n];\n",
    ),
    (
        "[1, 2 # c\n,];",
        "[\n    1,\n    2,  # c\n];\n",
    ),
    (
        "[1, 2, # c\n];",
        "[\n    1,\n    2,  # c\n];\n",
    ),
    (
        "[1, 2 # c\n, 3];",
        "[\n    1,\n    2,  # c\n    3,\n];\n",
    ),
    (
        "[1,\n2,\n];",
        "[1, 2];\n",
    ),
    (
        "sowilo \\pp { \\xx: \\int # c\n}",
        "sowilo \\pp {\n    \\xx: \\int,  # c\n}\n",
    ),
    (
        "mannaz \\aa { 1 => 2 # c\n, 3 => 4 }",
        "mannaz \\aa {\n    1 => 2,  # c\n    3 => 4\n}\n",
    ),
    (
        "mannaz \\aa { 1 => 2, # c\n3 => 4 }",
        "mannaz \\aa {\n    1 => 2,  # c\n    3 => 4\n}\n",
    ),
    (
        "mannaz \\aa { # c\n1 => 2 }",
        "mannaz \\aa {\n    # c\n    1 => 2\n}\n",
    ),
    (
        "raido { 1; # c\n}",
        "raido {\n    1;  # c\n}\n",
    ),
    (
        "raido { # c\n}",
        "raido { # c\n}\n",
    ),
    (
        "raido { /* c */ }",
        "raido { /* c */ }\n",
    ),
    (
        "raido {\n# c\n}",
        "raido {\n    # c\n}\n",
    ),
    (
        "raido { 1; /* c */ }",
        "raido {\n    1;  /* c */\n}\n",
    ),
    (
        "raido { 1;\n# c\n}",
        "raido {\n    1;\n    # c\n}\n",
    ),
    (
        "raido { 1; /* c */\n}",
        "raido {\n    1;  /* c */\n}\n",
    ),
    (
        "raido { # c\n1; # d\n2; # e\n}",
        "raido { # c\n    1;  # d\n    2;  # e\n}\n",
    ),
    (
        "laukaz \\xx = 1; # c\nlaukaz \\yy = 2;",
        "laukaz \\xx = 1;  # c\nlaukaz \\yy = 2;\n",
    ),
    (
        "laukaz \\xx = 1; /* c */\nlaukaz \\yy = 2;",
        "laukaz \\xx = 1;  /* c */\nlaukaz \\yy = 2;\n",
    ),
    (
        "laukaz \\xx = 1;\n\n/* c */\nlaukaz \\yy = 2;",
        "laukaz \\xx = 1;\n\n/* c */\nlaukaz \\yy = 2;\n",
    ),
    (
        "laukaz \\xx = 1; /* c */ laukaz \\yy = 2;",
        "laukaz \\xx = 1;  /* c */\nlaukaz \\yy = 2;\n",
    ),
    (
        "laukaz \\xx = 1;\n\n\n\nlaukaz \\yy = 2;",
        "laukaz \\xx = 1;\n\nlaukaz \\yy = 2;\n",
    ),
    (
        "isaz 1 < 2 { # c\n1; } ehwaz { # d\n2; }",
        "isaz 1 < 2 { # c\n    1;\n} ehwaz { # d\n    2;\n}\n",
    ),
    (
        "isaz # c\n1 < 2 { 1; }",
        "isaz  # c\n1 < 2 {\n    1;\n}\n",
    ),
    (
        "( /* a */ 1 /* b */ ) + 2;",
        "/* a */ 1  /* b */ + 2;\n",
    ),
    (
        "( /* a */ 1 + 2 /* b */ ) * 3;",
        "( /* a */ 1 + 2  /* b */) * 3;\n",
    ),
    (
        "1 + ( /* a */ 2 /* b */ ) * 3;",
        "1 +  /* a */ 2  /* b */ * 3;\n",
    ),
    (
        "\\fx( /* a */ 1 /* b */, /* c */ 2);",
        "\\fx( /* a */ 1  /* b */,  /* c */ 2);\n",
    ),
    (
        "\\fx(/* a */ 1);",
        "\\fx( /* a */ 1);\n",
    ),
    (
        "\\fx(1 /* a */);",
        "\\fx(1  /* a */);\n",
    ),
    (
        "raido \\aa /* c */ { }",
        "raido \\aa  /* c */ { }\n",
    ),
    (
        "fehu /* c */ \\ff() -> \\int { 1 }",
        "fehu  /* c */ \\ff() -> \\int {\n    1\n}\n",
    ),
    (
        "\\fx(1) /* c */;",
        "\\fx(1)  /* c */;\n",
    ),
    (
        "laukaz \\xx = /* a */ 1;",
        "laukaz \\xx =  /* a */ 1;\n",
    ),
    (
        "laukaz /* a */ \\xx = 1;",
        "laukaz  /* a */ \\xx = 1;\n",
    ),
    (
        "laukaz \\xx = \"a b\";",
        "laukaz \\xx = \"a b\";\n",
    ),
    (
        "laukaz \\xx = `raw\nstring`;",
        "laukaz \\xx = `raw\nstring`;\n",
    ),
    (
        "laukaz \\xx = `a\n\nb`;",
        "laukaz \\xx = `a\n\nb`;\n",
    ),
    (
        "laukaz \\xx = \"/* not a comment */ # nor this\";",
        "laukaz \\xx = \"/* not a comment */ # nor this\";\n",
    ),
    (
        "laukaz \\xx = /* \" */ 1;",
        "laukaz \\xx =  /* \" */ 1;\n",
    ),
    (
        "laukaz \\xx = 0xff + 0yᚢᚠ + 1_000 + 1.5e-3;",
        "laukaz \\xx = 0xff + 0yᚢᚠ + 1_000 + 1.5e-3;\n",
    ),
    (
        "laukaz \\xx = -2;",
        "laukaz \\xx = -2;\n",
    ),
    (
        "1  ;",
        "1;\n",
    ),
    (
        "# only a comment",
        "# only a comment\n",
    ),
    (
        "/* only a block comment */",
        "/* only a block comment */\n",
    ),
    (
        "/* two */ /* comments */",
        "/* two */  /* comments */\n",
    ),
    (
        "# a\n# b\n",
        "# a\n# b\n",
    ),
    (
        "# a\n\n# b",
        "# a\n\n# b\n",
    ),
    (
        "1;\n# end without newline",
        "1;\n# end without newline\n",
    ),
    (
        "/* a /* b */ c */ 1;",
        "/* a /* b */ c */ 1;\n",
    ),
    (
        "1; /* a /* b */ c */",
        "1;  /* a /* b */ c */\n",
    ),
    (
        "laukaz \\xx = 1;\n\n\n",
        "laukaz \\xx = 1;\n",
    ),
    (
        "sowilo \\pp { /* a */ \\xx: \\int /* b */, /* c */ \\yy: \\str /* d */ }",
        "sowilo \\pp {\n    /* a */ \\xx: \\int  /* b */,\n    /* c */ \\yy: \\str,\n    /* d */\n}\n",
    ),
    (
        "ansuz \\ee { /* a */ \\aa /* b */, \\bb(\\int) /* c */ }",
        "ansuz \\ee {\n    /* a */ \\aa  /* b */,\n    \\bb(\\int),\n    /* c */\n}\n",
    ),
    (
        "fehu \\ff( /* a */ \\aa: \\int, /* b */ \\bb: \\str /* c */) -> \\int { \\aa }",
        "fehu \\ff( /* a */ \\aa: \\int,  /* b */ \\bb: \\str  /* c */) -> \\int {\n    \\aa\n}\n",
    ),
    (
        "laukaz \\ll = [ /* a */ 1, /* b */ 2 /* c */ ];",
        "laukaz \\ll = [ /* a */ 1,  /* b */ 2  /* c */];\n",
    ),
    (
        "laukaz \\mm = { /* a */ \"a\": /* b */ 1 /* c */, \"b\": 2 };",
        "laukaz \\mm = { /* a */ \"a\":  /* b */ 1  /* c */, \"b\": 2};\n",
    ),
    (
        "\\aa.\\bb.\\kk(1).\\dd[2];",
        "\\aa.\\bb.\\kk(1).\\dd[2];\n",
    ),
    (
        "\\aa(1)(2)[3].\\bb;",
        "\\aa(1)(2)[3].\\bb;\n",
    ),
    (
        "raido \\aa < 10 { \\aa = \\aa + 1; }",
        "raido \\aa < 10 {\n    \\aa = \\aa + 1;\n}\n",
    ),
    (
        "raido _ ingwaz \\aa { }",
        "raido _ ingwaz \\aa { }\n",
    ),
    (
        "laukaz \\mm = { \\xxxxxxxxxxxxxxxxxxxxxxxxx: \\yyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyy };",
        "laukaz \\mm = {\n    \\xxxxxxxxxxxxxxxxxxxxxxxxx:\n        \\yyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyy,\n};\n",
    ),
    (
        "laukaz \\mm = { \\xx: /* c */ 1 };",
        "laukaz \\mm = {\\xx:  /* c */ 1};\n",
    ),

    // a map entry: the value goes below a long key, and follows the comments before it
    (
        "laukaz \\mm = { \\xx:  # c\n        1 };",
        "laukaz \\mm = {\n    \\xx:  # c\n        1,\n};\n",
    ),
    (
        "laukaz \\mm = { \\xx:\n        # c\n        1 };",
        "laukaz \\mm = {\n    \\xx:\n        # c\n        1,\n};\n",
    ),
    (
        "laukaz \\mm = { \\xx:\n        /* c */ 1 };",
        "laukaz \\mm = {\n    \\xx:\n        /* c */ 1,\n};\n",
    ),
    (
        "laukaz \\mm = { [9223372036854775807, ()]  /* naudiz */ :/* naudiz # not a comment here # not a comment here ᛖᚱᛁᛚᚨᛉ */ 0x5 - `qqqqqqqqqqqqqqqqqqqqqqqqqqqq` };",
        "laukaz \\mm = {\n    [9223372036854775807, ()]  /* naudiz */ :\n        /* naudiz # not a comment here # not a comment here ᛖᚱᛁᛚᚨᛉ */ 0x5 -\n            `qqqqqqqqqqqqqqqqqqqqqqqqqqqq`,\n};\n",
    ),
    (
        "\\fx(1  /* a comment before the comma */, 2);",
        "\\fx(1  /* a comment before the comma */, 2);\n",
    ),
    (
        "\\fx(\\wwwwwwwwwwwwwwwwwwwwwwwwwwww  /* a comment that is long enough to take the rest of the line and then some more words */, 2);",
        "\\fx(\n    \\wwwwwwwwwwwwwwwwwwwwwwwwwwww  /* a comment that is long enough to take the rest of the line and then some more words */,\n    2,\n);\n",
    ),

    // a closing bracket, a comma or a `;` after a comment
    (
        "\\wwwwwwwwwwwwwwwwwwwwwwwwwwww(\\ppppppppppppppppppppppppppppppppppppppp)  /* a comment before the semicolon, long enough */;",
        "\\wwwwwwwwwwwwwwwwwwwwwwwwwwww(\n    \\ppppppppppppppppppppppppppppppppppppppp,\n)  /* a comment before the semicolon, long enough */;\n",
    ),
    (
        "\\wwwwwwwwwwwwwwwwwwwwwwwwwwww(\\ppppppppppppppppppppppppppppppppppppppp)  /* a comment before the semicolon, far too long to go on the line with what precedes it, by far */;",
        "\\wwwwwwwwwwwwwwwwwwwwwwwwwwww(\n    \\ppppppppppppppppppppppppppppppppppppppp,\n)  /* a comment before the semicolon, far too long to go on the line with what precedes it, by far */;\n",
    ),
    (
        "1; /* c */ 2;",
        "1;  /* c */\n2;\n",
    ),
    (
        "raido { 1; /* c */ 2; }",
        "raido {\n    1;  /* c */\n    2;\n}\n",
    ),

    // a statement after a comment that trails the line before
    (
        "raido { 1; /* c */\n2; }",
        "raido {\n    1;  /* c */\n    2;\n}\n",
    ),
    (
        "1;  /* a */\n/* b */ 2;",
        "1;  /* a */\n/* b */ 2;\n",
    ),
    (
        "laukaz \\xx = 1;  # c\nlaukaz \\yy = 2;",
        "laukaz \\xx = 1;  # c\nlaukaz \\yy = 2;\n",
    ),
    (
        "laukaz \\xx = \\aaaaaaaaaaaaaaaaaaaaaaaaaa  /* c */ + \\bbbb;",
        "laukaz \\xx = \\aaaaaaaaaaaaaaaaaaaaaaaaaa  /* c */ + \\bbbb;\n",
    ),
    (
        "laukaz \\xx = \\aaaaaaaaaaaaaaaaaaaaaaaaaa\n/* c */ + \\bbbb;",
        "laukaz \\xx = \\aaaaaaaaaaaaaaaaaaaaaaaaaa\n    /* c */ + \\bbbb;\n",
    ),
    (
        "laukaz \\xx = \\aaaaaaaaaaaaaaaaaaaaaaaaaa  /* c */\n+ \\bbbb;",
        "laukaz \\xx = \\aaaaaaaaaaaaaaaaaaaaaaaaaa  /* c */\n    + \\bbbb;\n",
    ),

    // a chain with a comment, in each of the forms the formatter writes
    (
        "laukaz \\xx = \\aa +\n/* c */ \\bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb;",
        "laukaz \\xx = \\aa +\n    /* c */ \\bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb;\n",
    ),
    (
        "laukaz \\xx = \\aa +  /* c */ \\bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb;",
        "laukaz \\xx = \\aa +  /* c */\n    \\bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb;\n",
    ),
    (
        "laukaz \\xx = \\aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa  /* c */ + \\bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb;",
        "laukaz \\xx =\n    \\aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n        /* c */ +\n        \\bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb;\n",
    ),
    (
        "laukaz \\xx = \\aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa  /* c */ + \\bbbb;",
        "laukaz \\xx =\n    \\aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n        /* c */ + \\bbbb;\n",
    ),
    (
        "laukaz \\xx =  /* c */ 1;",
        "laukaz \\xx =  /* c */ 1;\n",
    ),
    (
        "laukaz \\xx = /* a long comment that does not fit on the line with what comes before it and the value */ 1;",
        "laukaz \\xx =  /* a long comment that does not fit on the line with what comes before it and the value */\n    1;\n",
    ),
    (
        "laukaz \\xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx = /* c */ 1;",
        "laukaz \\xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx =  /* c */ 1;\n",
    ),
    (
        "laukaz \\xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx =\n/* c */ 1;",
        "laukaz \\xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx =\n    /* c */ 1;\n",
    ),
    (
        "( /* a */ 1 /* b */) + 2;",
        "/* a */ 1  /* b */ + 2;\n",
    ),

    // a value after `=`, with a comment before it
    (
        "( /* a */ 1 + 2 /* b */) * 3;",
        "( /* a */ 1 + 2  /* b */) * 3;\n",
    ),
    (
        "1 + ( /* a */ 2 /* b */) * 3;",
        "1 +  /* a */ 2  /* b */ * 3;\n",
    ),
    (
        "\\aa * (\\bb + \\kk /* c */) + \\dd;",
        "\\aa * (\\bb + \\kk  /* c */) + \\dd;\n",
    ),
    (
        "\\aa * ((\\bb + \\kk) /* c */) + \\dd;",
        "\\aa * (\\bb + \\kk  /* c */) + \\dd;\n",
    ),
    (
        "(\\aa * (\\bb)) + \\kk;",
        "\\aa * \\bb + \\kk;\n",
    ),

    // the comments of a pair of parentheses, dropped or written again
    (
        "\\aa[\\bb](\\kk /* c */);",
        "\\aa[\\bb](\\kk  /* c */);\n",
    ),
    (
        "\\aa + (\\bb)(\\kk);",
        "\\aa + \\bb(\\kk);\n",
    ),
    (
        "laukaz \\ff = |\\aa| (\\aa /* c */ + 1);",
        "laukaz \\ff = |\\aa| \\aa  /* c */ + 1;\n",
    ),
    // the pair closes where the left operand of a chain ends
    ("(\\aa + \\bb /* c */) - \\kk;", "\\aa + \\bb  /* c */ - \\kk;\n"),
    ("\\aa - (\\bb /* c */) + \\kk;", "\\aa - \\bb  /* c */ + \\kk;\n"),

    // What a search of 1,000,000 generated programs found, each cut down to its cause.
    //
    // A line of exactly the width, then a comment in the middle of the line with a token
    // after it. The token takes the line below the comment, so the comment ends the line
    // and takes no room, and neither does the space before it: the parameters fit. They
    // were broken for that space once, and not the next time, when the comment was found
    // ending its line. In runes the first line is 100 columns up to the return type.
    (
        "laukaz _ = |\\dddddddddddddddddddd, \\oooooooooooooooooooo, \\zzzzzzzzzzzzzzzzzzzz, \\wwwwwwwwwwwwwwwwwww| -> \\int/* a comment that is long enough to leave no room for the brace after it */ { };",
        "laukaz _ = |\\dddddddddddddddddddd, \\oooooooooooooooooooo, \\zzzzzzzzzzzzzzzzzzzz, \\wwwwwwwwwwwwwwwwwww| -> \\int  /* a comment that is long enough to leave no room for the brace after it */\n{ };\n",
    ),
    // one column more and they do not fit
    (
        "laukaz _ = |\\dddddddddddddddddddd, \\oooooooooooooooooooo, \\zzzzzzzzzzzzzzzzzzzz, \\wwwwwwwwwwwwwwwwwwww| -> \\int/* a comment that is long enough to leave no room for the brace after it */ { };",
        "laukaz _ = |\n    \\dddddddddddddddddddd,\n    \\oooooooooooooooooooo,\n    \\zzzzzzzzzzzzzzzzzzzz,\n    \\wwwwwwwwwwwwwwwwwwww,| -> \\int  /* a comment that is long enough to leave no room for the brace after it */\n{ };\n",
    ),
    // A chain whose first operand brings a line break of its own: the operators stand on
    // the line that operand ends on, and that line is measured too. It was not: a chain
    // was measured up to its first line break only, and what came after it stayed on one
    // line whatever its length. Here the break is a comment between `!` and its operand.
    (
        "laukaz _ = ! # c\n\"x*y # not a comment here # not a comment here gebo\" > !\"{ } [] fff # not a comment here zzzzzzzzzzzzzz\";",
        "laukaz _ = !  # c\n\"x*y # not a comment here # not a comment here gebo\" >\n    !\"{ } [] fff # not a comment here zzzzzzzzzzzzzz\";\n",
    ),
    // the break is the one of a list that a comment keeps from one line
    (
        "laukaz _ = [ # c\n1] + \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\" + \"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\";",
        "laukaz _ = [\n    # c\n    1,\n] +\n    \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\" +\n    \"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\";\n",
    ),
    // the break is the one of a block, in the first operand and in a later one
    (
        "laukaz _ = \\ff(|\\xa| { 1 }) + \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\" + \"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\";",
        "laukaz _ = \\ff(\n    |\\xa| {\n        1\n    },\n) +\n    \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\" +\n    \"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\";\n",
    ),
    (
        "laukaz _ = \\aa + \\ff(|\\xa| { 1 }) + \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\" + \"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\";",
        "laukaz _ = \\aa +\n    \\ff(\n        |\\xa| {\n            1\n        },\n    ) +\n    \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\" +\n    \"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\";\n",
    ),
    // a line after the break that fits is left as it is
    (
        "laukaz _ = [ # c\n1] + 2 + 3;",
        "laukaz _ = [\n    # c\n    1,\n] + 2 + 3;\n",
    ),
    (
        "laukaz _ = \\ff(|\\xa| { 1 }) + \\aa + \\bb;",
        "laukaz _ = \\ff(\n    |\\xa| {\n        1\n    },\n) + \\aa + \\bb;\n",
    ),

    // What the second search of 1,000,000 found (seeds 78632, 215618, 284548, 295082). A
    // comment in the middle of a line whose `{` takes the line below ends that line, and
    // takes no room on it: the operators after the block stand on a line of 15 columns,
    // and the chain is not broken for a comment no break of it would move.
    (
        "laukaz _ = (raido \\xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx /* a long comment here */ {\n1;\n}) + \\aa + \\bb;",
        "laukaz _ = (raido \\xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx  /* a long comment here */\n{\n    1;\n}) + \\aa + \\bb;\n",
    ),
    // the neighbour: a comment after an operator goes below it when the two do not fit,
    // and the chain stays on the line that is left
    (
        "\\aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa + \\bb +# a comment that is long enough to pass the width\n\\kk + \\dd;",
        "\\aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa + \\bb +\n    # a comment that is long enough to pass the width\n    \\kk + \\dd;\n",
    ),

    // What the validation by mutation found untested (`scripts/mutate_fmt.py`).
    //
    // A string is measured by its characters, not by its bytes: twenty runes in a string
    // are twenty columns and sixty bytes. This line is exactly 100 columns.
    (
        "\\ff(\"\u{16a0}\u{16a2}\u{16a0}\u{16a2}\u{16a0}\u{16a2}\u{16a0}\u{16a2}\u{16a0}\u{16a2}\u{16a0}\u{16a2}\u{16a0}\u{16a2}\u{16a0}\u{16a2}\u{16a0}\u{16a2}\u{16a0}\u{16a2}\", \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\");",
        "\\ff(\"\u{16a0}\u{16a2}\u{16a0}\u{16a2}\u{16a0}\u{16a2}\u{16a0}\u{16a2}\u{16a0}\u{16a2}\u{16a0}\u{16a2}\u{16a0}\u{16a2}\u{16a0}\u{16a2}\u{16a0}\u{16a2}\u{16a0}\u{16a2}\", \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\");\n",
    ),

    // the examples of SPEC.md, each one as it stands there (sections 4, 6.2, 7.2, 7.5,
    // 7.4, 7.6 and 8): what the spec shows must be a program
    (
        "sowilo \\point { \\xx: \\int, \\yy: \\int }   /* construct with \\point(3, 4) */\n\
         ansuz \\hue { \\red, \\green, \\blue }   /* unit variants */\n\
         ansuz \\shape { \\dot, \\box(\\int, \\int), \\ring(\\float) }   /* variants with payloads */",
        "sowilo \\point {\n    \\xx: \\int,\n    \\yy: \\int,\n}  /* construct with \\point(3, 4) */\n\
         ansuz \\hue {\n    \\red,\n    \\green,\n    \\blue,\n}  /* unit variants */\n\
         ansuz \\shape {\n    \\dot,\n    \\box(\\int, \\int),\n    \\ring(\\float),\n}  /* variants with payloads */\n",
    ),
    (
        "mannaz \\nn {\n    0 => \\zero(),\n    \\some(\\kk) => \\kk,\n    \\red => 1,\n    _ => 2,\n}\n",
        "mannaz \\nn {\n    0 => \\zero(),\n    \\some(\\kk) => \\kk,\n    \\red => 1,\n    _ => 2,\n}\n",
    ),
    (
        "laukaz \\ff = |\\xx: \\int| \\xx * 2;",
        "laukaz \\ff = |\\xx: \\int| \\xx * 2;\n",
    ),
    (
        "laukaz \\gg = |\\aa, \\bb| { \\aa + \\bb };",
        "laukaz \\gg = |\\aa, \\bb| {\n    \\aa + \\bb\n};\n",
    ),
    ("\\xs.\\length();", "\\xs.\\length();\n"),
    (
        "laukaz \\yy = { laukaz \\x = 1; \\x + 1 };",
        "laukaz \\yy = {\n    laukaz \\x = 1;\n    \\x + 1\n};\n",
    ),
    (
        "laukaz uruz \\x = \\x;",
        "laukaz uruz \\x = \\x;\n",
    ),
    (
        "laukaz \\oo = (\\none: \\option<\\int>);",
        "laukaz \\oo = (\\none: \\option<\\int>);\n",
    ),
];

/// The same text with every keyword and every name spelled in runes, as the lexer spells
/// them. Everything else, comments and strings included, is copied byte for byte.
fn in_runes(text: &str) -> String {
    let tokens = match lex(text.as_bytes()) {
        Ok(tokens) => tokens,
        Err(d) => panic!("does not lex: {d:?}\n{text}"),
    };
    let mut out = String::new();
    let mut at = 0usize;
    for token in &tokens {
        if token.kind == TokenKind::Eof {
            break;
        }
        let start = usize::try_from(token.span.start).unwrap();
        let end = usize::try_from(token.span.end).unwrap();
        out.push_str(text.get(at..start).unwrap());
        match &token.kind {
            TokenKind::Keyword(kw) => out.push(kw.rune()),
            TokenKind::Ident(name) => out.push_str(name),
            _ => out.push_str(text.get(start..end).unwrap()),
        }
        at = end;
    }
    out.push_str(text.get(at..).unwrap());
    out
}

/// Every comment of a text, verbatim, in order.
fn comments(src: &str) -> Vec<String> {
    lex(src.as_bytes())
        .unwrap()
        .iter()
        .flat_map(|t| t.lead.iter().map(|c| c.text.to_string()))
        .collect()
}

/// The text of every literal, verbatim, in order.
fn literals(src: &str) -> Vec<String> {
    lex(src.as_bytes())
        .unwrap()
        .iter()
        .filter(|t| {
            matches!(
                t.kind,
                TokenKind::Int(_) | TokenKind::Float(_) | TokenKind::Str(_)
            )
        })
        .map(|t| {
            let bytes = src.as_bytes();
            String::from_utf8_lossy(
                bytes
                    .get(t.span.start as usize..t.span.end as usize)
                    .unwrap(),
            )
            .into_owned()
        })
        .collect()
}

#[test]
fn a_program_is_formatted_as_written() {
    for (src, want) in GOLDEN {
        assert_eq!(fmt(src, true), *want, "for {src:?}");
    }
}

#[test]
fn the_rune_form_is_the_same_file_spelled_in_runes() {
    for (src, want) in GOLDEN {
        let runes = fmt(src, false);
        assert_eq!(runes, in_runes(want), "the rune form of {src:?}");
        // the rune form, formatted as ASCII, is the ASCII form again; and either form,
        // formatted again, is the same file
        assert_eq!(
            fmt(&runes, true),
            *want,
            "the rune form of {src:?}, as ASCII"
        );
        assert_eq!(fmt(&runes, false), runes, "the rune form of {src:?}, again");
        assert_eq!(fmt(want, true), *want, "the ASCII form of {src:?}, again");
    }
}

#[test]
fn formatting_keeps_every_comment_every_string_and_the_digits_of_every_literal() {
    for (src, want) in GOLDEN {
        let runes = fmt(src, false);
        for (what, text) in [("ASCII", want.to_string()), ("runes", runes)] {
            assert_eq!(
                comments(&text),
                comments(src),
                "the comments of the {what} form of {src:?}"
            );
            assert_eq!(
                literals(&text),
                literals(src),
                "the literals of the {what} form of {src:?}"
            );
        }
    }
}

#[test]
fn no_line_is_longer_than_the_width_and_none_ends_with_a_space() {
    for (src, want) in GOLDEN {
        let runes = fmt(src, false);
        for (what, text) in [("ASCII", want.to_string()), ("rune", runes)] {
            if let Some(flaw) = layout::first_flaw(&text) {
                panic!("the {what} form of {src:?}: {flaw}\n{text}");
            }
        }
    }
}

/// The rune form of a few programs, written by hand, rune by rune: the glyphs are those
/// of the table of SPEC.md section 3, `fehu` U+16A0, `uruz` U+16A2, `thurisaz` U+16A6,
/// `ansuz` U+16A8, `raido` U+16B1, `kauna` U+16B2, `gebo` U+16B7, `wunjo` U+16B9,
/// `haglaz` U+16BA, `naudiz` U+16BE, `isaz` U+16C1, `jeran` U+16C3, `iwaz` U+16C7,
/// `pertho` U+16C8, `algiz` U+16C9, `sowilo` U+16CA, `tiwaz` U+16CF, `berkanan` U+16D2,
/// `ehwaz` U+16D6, `mannaz` U+16D7, `laukaz` U+16DA, `ingwaz` U+16DC, `dagaz` U+16DE,
/// `othalan` U+16DF.
#[rustfmt::skip]
const RUNES: &[(&str, &str)] = &[
    ("1 + 2;", "1 + 2;\n"),
    ("gebo 1;", "\u{16B7} 1;\n"),
    ("tiwaz && naudiz;", "\u{16CF} && \u{16BE};\n"),
    ("kauna; berkanan;", "\u{16B2};\n\u{16D2};\n"),
    // `\xx` is two runes, `thurisaz` twice
    ("laukaz \\xx = 1;", "\u{16DA} \u{16A6}\u{16A6} = 1;\n"),
    // a file typed in runes, with the spaces and the line breaks it had
    ("\u{16DA}\n    \u{16A6}\u{16A6}    =  1 ;", "\u{16DA} \u{16A6}\u{16A6} = 1;\n"),
    ("laukaz uruz \\tt = 0;", "\u{16DA} \u{16A2} \u{16CF}\u{16CF} = 0;\n"),
    ("laukaz \\nn = -0;", "\u{16DA} \u{16BE}\u{16BE} = -0;\n"),
    ("(\\aa + \\bb) * \\kk;", "(\u{16A8}\u{16A8} + \u{16D2}\u{16D2}) * \u{16B2}\u{16B2};\n"),
    (
        "laukaz \\kk = |\\xx| \\xx + 1;",
        "\u{16DA} \u{16B2}\u{16B2} = |\u{16A6}\u{16A6}| \u{16A6}\u{16A6} + 1;\n",
    ),
    ("isaz 1 < 2 { gebo 1; }", "\u{16C1} 1 < 2 {\n    \u{16B7} 1;\n}\n"),
    (
        "isaz 1 < 2 { gebo 1; } ehwaz { gebo 2; }",
        "\u{16C1} 1 < 2 {\n    \u{16B7} 1;\n} \u{16D6} {\n    \u{16B7} 2;\n}\n",
    ),
    (
        "raido \\xx ingwaz \\xs { \\println(\\xx); }",
        "\u{16B1} \u{16A6}\u{16A6} \u{16DC} \u{16A6}\u{16CA} {\n    \
         \u{16C8}\u{16B1}\u{16C1}\u{16BE}\u{16CF}\u{16DA}\u{16BE}(\u{16A6}\u{16A6});\n}\n",
    ),
    (
        "mannaz \\aa { -1 => 1, \\xx => \\xx }",
        "\u{16D7} \u{16A8}\u{16A8} {\n    -1 => 1,\n    \u{16A6}\u{16A6} => \u{16A6}\u{16A6}\n}\n",
    ),
    ("sowilo \\pp { \\xx: \\int, }", "\u{16CA} \u{16C8}\u{16C8} {\n    \u{16A6}\u{16A6}: \u{16C1}\u{16BE}\u{16CF},\n}\n"),
    (
        "ansuz \\ee { \\aa, \\bb(\\int) }",
        "\u{16A8} \u{16D6}\u{16D6} {\n    \u{16A8}\u{16A8},\n    \u{16D2}\u{16D2}(\u{16C1}\u{16BE}\u{16CF}),\n}\n",
    ),
    ("fehu \\ff() -> \\unit { }", "\u{16A0} \u{16A0}\u{16A0}() -> \u{16A2}\u{16BE}\u{16C1}\u{16CF} { }\n"),
    // a comment is not touched
    ("1; # c\n2;", "1;  # c\n2;\n"),
    // nor are the digits of a literal
    (
        "laukaz \\xx = 0xff + 1_000 + 1.5e-3;",
        "\u{16DA} \u{16A6}\u{16A6} = 0xff + 1_000 + 1.5e-3;\n",
    ),
];

#[test]
fn the_rune_form_of_a_few_programs_is_written_by_hand() {
    for (src, want) in RUNES {
        assert_eq!(fmt(src, false), *want, "for {src:?}");
        assert_eq!(fmt(want, false), *want, "for {want:?}, again");
    }
}

#[test]
fn an_entry_of_the_repl_is_formatted_like_a_file() {
    // a REPL entry ends with an expression that has no `;`: its value is shown
    let cases: &[(&str, &str)] = &[
        ("1 + 2", "1 + 2\n"),
        ("(1 + 2) * 3", "(1 + 2) * 3\n"),
        ("laukaz \\xx = 1; \\xx * 2", "laukaz \\xx = 1;\n\\xx * 2\n"),
        (
            "laukaz \\xx = 1;  # c\n\\xx * 2",
            "laukaz \\xx = 1;  # c\n\\xx * 2\n",
        ),
        ("\\xx", "\\xx\n"),
        ("(\\yy)", "\\yy\n"),
        (
            "isaz 1 < 2 { 1 } ehwaz { 2 }",
            "isaz 1 < 2 {\n    1\n} ehwaz {\n    2\n}\n",
        ),
    ];
    for (src, want) in cases {
        let tokens = lex(src.as_bytes()).unwrap();
        let chunk = parse_chunk(&tokens).unwrap();
        for (ascii, what) in [(true, "ASCII"), (false, "runes")] {
            let out = format_chunk(src.as_bytes(), &chunk, &tokens, ascii).unwrap();
            let want = if ascii {
                want.to_string()
            } else {
                in_runes(want)
            };
            assert_eq!(out, want, "the {what} form of {src:?}");
        }
    }
}
