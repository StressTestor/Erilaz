//! A generator of valid programs for the property tests of the formatter.
//!
//! A program is written as text from a grammar that knows where each expression stands,
//! so that what it writes always parses. A keyword and a name are spelled in runes or in
//! ASCII from the same random choices, which gives the rune form and the ASCII twin of one
//! and the same program. Between the tokens come random whitespace and comments, and
//! around expressions come random parentheses that the tree does not need.
//!
//! No line of a generated program ends with a space, inside comments and strings too, so
//! that the tests may require the same of the formatted output.

use erilaz_core::Rng;
use erilaz_core::runes::{Keyword, YOUNGER, keys_to_runes};
use erilaz_syntax::ast::BinOp;

/// Where an expression stands. It decides what may be written there without parentheses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ctx {
    /// After `=`, `:`, `,`, `(`, `[`, `gebo`, or on the right of an operator.
    Value,
    /// Where a statement could stand, or the last expression of a block.
    Statement,
    /// Right before a `{` that belongs to what follows: a condition of `isaz` or `raido`,
    /// what a `mannaz` matches, the key of a map, what a `raido` iterates.
    Tail,
    /// After the `=>` of an arm. A block there is the arm's own.
    ArmBody,
    /// The body of a closure that is no block.
    ClosureBody,
    /// On the left of an operator with this binding power.
    Left(u8),
    /// On the right of an operator with this binding power.
    Right(u8),
    /// Under a unary operator.
    Unary,
    /// What a call, an index or a field is applied to.
    Receiver,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Atom,
    List,
    Map,
    Unary,
    Binary,
    Call,
    Field,
    Index,
    Closure,
    Ascribe,
    If,
    Match,
    Loop,
    Block,
}

use Kind::*;

/// May an expression of this kind be written bare in this place?
fn bare(kind: Kind, ctx: Ctx) -> bool {
    match kind {
        Atom | List | Call | Field | Index | Ascribe => true,
        Kind::Unary => ctx != Ctx::Receiver,
        Kind::Binary => matches!(
            ctx,
            Ctx::Value | Ctx::Statement | Ctx::Tail | Ctx::ArmBody | Ctx::ClosureBody
        ),
        // a `{` at the start of a statement is not an expression, and after `=>`, after
        // the `|…|` of a closure or before another `{` it is taken for a block
        Kind::Map => matches!(ctx, Ctx::Value),
        // `|\x| { … }` is the closure's block: a block in parentheses is an expression
        Kind::Block => matches!(ctx, Ctx::Value | Ctx::ArmBody),
        Closure | If | Match | Loop => matches!(
            ctx,
            Ctx::Value | Ctx::Statement | Ctx::ArmBody | Ctx::ClosureBody
        ),
    }
}

const OPERATORS: &[(BinOp, &str)] = &[
    (BinOp::Or, "||"),
    (BinOp::And, "&&"),
    (BinOp::Eq, "=="),
    (BinOp::Ne, "!="),
    (BinOp::Lt, "<"),
    (BinOp::Le, "<="),
    (BinOp::Gt, ">"),
    (BinOp::Ge, ">="),
    (BinOp::Add, "+"),
    (BinOp::Sub, "-"),
    (BinOp::Mul, "*"),
    (BinOp::Div, "/"),
    (BinOp::Rem, "%"),
];

/// The escape keys, and those of them that are no keyword: a one-rune name may be no keyword.
const KEYS: &str = "fuxarkgwhnijypzstbemlqdo";
const FREE_KEYS: &str = "xwhjypzdo";

/// The first characters with which a statement may not follow an `isaz`, `mannaz` or
/// `raido` that has no `;`: the parser would take it for a continuation of that expression.
const OPERATOR_START: &str = "(){}[]-!|.=<>+*/%";

/// Words for comments and strings. None ends a line or a block comment.
const WORDS: &[&str] = &[
    "a",
    "comment",
    "ᚠᚢᚦ",
    "gebo",
    "1;",
    "\"quoted\"",
    "\\n",
    "{ }",
    "->",
    "x*y",
    "0yᚢᚠ",
    "TODO:",
    "naudiz",
    "[]",
    "`raw`",
    "a=b",
    "!=",
    "# not a comment here",
    "ᛖᚱᛁᛚᚨᛉ",
];

/// What looks like a block comment inside a comment: in a block comment it would end
/// the comment where it stands, so it is put into line comments only.
const COMMENT_IN_COMMENT: &str = "/* in */";

/// The built-in types, as escape keys.
const SIMPLE_TYPES: &[&str] = &["int", "float", "bool", "str", "unit", "json"];

/// The built-in types that take arguments, as escape keys, with how many they take.
const GENERIC_TYPES: &[(&str, u64)] = &[("list", 1), ("option", 1), ("result", 2), ("map", 2)];

/// The block forms: a statement that is one of them may do without its `;`.
const BLOCK_FORMS: [Keyword; 3] = [Keyword::If, Keyword::Match, Keyword::Loop];

/// Does a text begin with one of the block forms, in either spelling? A rune is one of
/// them only when no name goes on from it: the letters of a name may be keyword runes.
fn starts_block_form(text: &str) -> bool {
    BLOCK_FORMS.iter().any(|kw| {
        text.starts_with(kw.alias())
            || text
                .strip_prefix(kw.rune())
                .is_some_and(|rest| rest.chars().next().is_none_or(|c| !YOUNGER.contains(&c)))
    })
}

/// A statement that was written: its text, and whether it ends with an `isaz`, a `mannaz`
/// or a `raido` that has no `;`.
struct Written {
    text: String,
    open: bool,
}

impl Written {
    fn new(text: String) -> Written {
        let open = starts_block_form(&text) && !text.ends_with(';');
        Written { text, open }
    }

    /// May it not follow a statement that is open?
    fn continues(&self) -> bool {
        self.text
            .chars()
            .next()
            .is_some_and(|c| OPERATOR_START.contains(c))
    }
}

/// What ends a statement before the next one, when the one before is open.
fn close_if(open: bool, next_continues: bool) -> &'static str {
    if open && next_continues { ";" } else { "" }
}

struct Gen {
    rng: Rng,
    /// For the length of the long names, apart from the rest: a program is the same as
    /// it was before the long names came, except for those it draws.
    wide: Rng,
    runes: bool,
    out: String,
    /// The names declared so far, as escape keys.
    names: Vec<String>,
    /// The names of the types declared so far, as escape keys.
    types: Vec<String>,
}

/// A program for one seed, in runes or in ASCII. The same seed gives the same program,
/// whichever spelling is chosen.
pub fn program(seed: u64, runes: bool) -> String {
    let mut maker = Gen {
        rng: Rng::new(seed),
        wide: Rng::new(seed ^ 0x5DEE_CE66_D1CE_4E5B),
        runes,
        out: String::new(),
        names: vec!["xx".to_string(), "yy".to_string(), "ff".to_string()],
        types: Vec::new(),
    };
    maker.file();
    maker.out
}

impl Gen {
    fn below(&mut self, n: u64) -> u64 {
        self.rng.below(n)
    }

    fn chance(&mut self, percent: u64) -> bool {
        self.rng.chance(percent)
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        self.rng.pick(items).unwrap_or(&items[0])
    }

    fn letter(&mut self, letters: &str) -> char {
        let at = usize::try_from(self.below(letters.chars().count() as u64)).unwrap_or(0);
        letters.chars().nth(at).unwrap_or('x')
    }

    fn digit(&mut self) -> char {
        char::from_u32(u32::try_from(self.below(10)).unwrap_or(0) + u32::from(b'0')).unwrap_or('0')
    }

    /// A digit from 1 to 9.
    fn nonzero_digit(&mut self) -> char {
        char::from_u32(u32::try_from(self.below(9)).unwrap_or(0) + u32::from(b'1')).unwrap_or('1')
    }

    // ---- spelling ------------------------------------------------------------------

    fn kw(&mut self, kw: Keyword) {
        if self.runes {
            self.out.push(kw.rune());
        } else {
            self.out.push_str(kw.alias());
        }
    }

    fn spelled(&self, keys: &str) -> String {
        if self.runes {
            keys_to_runes(keys).unwrap_or_default()
        } else {
            format!("\\{keys}")
        }
    }

    fn ident(&mut self, keys: &str) {
        let text = self.spelled(keys);
        self.out.push_str(&text);
    }

    /// A name that was not used before. Its first letter is no keyword's: a name that
    /// began with the rune of `isaz`, `mannaz` or `raido` would be taken for one of them
    /// where a statement may do without its `;`.
    ///
    /// Now and then a name is made long, up to twenty-seven runes: too long for two of
    /// them to share a line, and long enough to bring the lines of the program up to the
    /// width, where the formatter decides how to break them.
    fn fresh(&mut self) -> String {
        let count = 1 + self.below(3);
        let mut keys = String::new();
        for at in 0..count {
            keys.push(self.letter(if at == 0 { FREE_KEYS } else { KEYS }));
        }
        if self.wide.chance(12) {
            let more = usize::try_from(self.wide.below(22)).unwrap_or(0);
            for _ in 0..more {
                let at = usize::try_from(self.wide.below(KEYS.chars().count() as u64)).unwrap_or(0);
                keys.push(KEYS.chars().nth(at).unwrap_or('x'));
            }
        }
        if count > 1 && self.chance(20) {
            keys.push('_');
        }
        if self.chance(25) {
            keys.push(self.digit());
        }
        self.names.push(keys.clone());
        keys
    }

    fn name(&mut self) -> String {
        let at = usize::try_from(self.below(self.names.len() as u64)).unwrap_or(0);
        self.names.get(at).cloned().unwrap_or_default()
    }

    // ---- whitespace and comments ----------------------------------------------------

    fn newline(&mut self) {
        self.out.push('\n');
        if self.chance(7) {
            self.out.push('\n');
        }
    }

    fn words(&mut self) -> String {
        let count = 1 + self.below(4);
        let mut text = String::new();
        for i in 0..count {
            if i > 0 {
                text.push(' ');
            }
            text.push_str(self.pick(WORDS));
        }
        text
    }

    /// A comment: `# …` with its line break, or `/* … */`.
    fn comment(&mut self, line: bool) {
        let mut text = self.words();
        if line {
            self.out.push('#');
            if self.chance(80) {
                self.out.push(' ');
            }
            if self.chance(15) {
                text.push(' ');
                text.push_str(COMMENT_IN_COMMENT);
            }
            self.out.push_str(&text);
            self.out.push('\n');
        } else {
            self.out.push_str("/* ");
            self.out.push_str(&text);
            if self.chance(12) {
                // a comment over two lines
                self.out.push_str("\n   ");
                let words = self.words();
                self.out.push_str(&words);
            }
            self.out.push_str(" */");
        }
    }

    /// What comes between two tokens: never nothing, so that no two merge.
    fn gap(&mut self) {
        match self.below(24) {
            0..=9 => self.out.push(' '),
            10..=11 => self.out.push_str("  "),
            12 => self.out.push('\t'),
            13..=16 => self.newline(),
            17..=19 => {
                self.comment(false);
                self.out.push(' ');
            }
            _ => self.comment(true),
        }
    }

    /// What comes between two statements, or after `{` and before `}`: mostly a line break.
    fn line(&mut self) {
        match self.below(20) {
            0..=12 => self.newline(),
            13..=15 => self.out.push(' '),
            16..=17 => {
                self.comment(false);
                self.newline();
            }
            _ => self.comment(true),
        }
    }

    // ---- literals -------------------------------------------------------------------

    fn int_literal(&mut self) -> String {
        let digits = 1 + self.below(4);
        let mut text = String::new();
        match self.below(6) {
            0 => {
                // a decimal starts with no `0`
                text.push(self.nonzero_digit());
                for _ in 1..digits {
                    text.push(self.digit());
                }
            }
            1 => {
                // groups of digits, parted by `_`
                let groups = 1 + self.below(3);
                for g in 0..groups {
                    if g > 0 {
                        text.push('_');
                    }
                    for i in 0..3 {
                        text.push(if g == 0 && i == 0 {
                            self.nonzero_digit()
                        } else {
                            self.digit()
                        });
                    }
                }
            }
            2 => {
                text.push_str("0x");
                for _ in 0..digits {
                    let hex = "0123456789abcdefABCDEF";
                    text.push(self.letter(hex));
                }
            }
            3 => {
                text.push_str("0y");
                for _ in 0..digits {
                    let at = usize::try_from(self.below(YOUNGER.len() as u64)).unwrap_or(0);
                    if let Some(rune) = YOUNGER.get(at) {
                        text.push(*rune);
                    }
                }
            }
            4 => text.push_str("9223372036854775807"),
            _ => text.push('0'),
        }
        text
    }

    fn float_literal(&mut self) -> String {
        let pick = self.pick(&[
            "1.5", "0.25", "1.5e-3", "3.0e10", "1E+3", "12.5", "0.001", "1_000.5", "7.0", "2.5e2",
        ]);
        (*pick).to_string()
    }

    fn string_literal(&mut self) -> String {
        let mut text = String::new();
        match self.below(5) {
            0 => {
                text.push('"');
                text.push_str(&self.words().replace(['"', '\\'], ""));
                text.push('"');
            }
            1 => {
                text.push('"');
                for _ in 0..1 + self.below(3) {
                    text.push_str(self.pick(&[
                        "\\n",
                        "\\t",
                        "\\\"",
                        "\\\\",
                        "\\u{41}",
                        "\\u{1F600}",
                        "\\0",
                        "\\r",
                        "ᚱᚨᛁᛞᛟ",
                        "plain",
                    ]));
                }
                text.push('"');
            }
            2 => text.push_str("\"\""),
            3 => {
                // a raw string, over one line or two
                text.push('`');
                text.push_str(&self.words().replace('`', ""));
                if self.chance(40) {
                    text.push('\n');
                    text.push_str(&self.words().replace('`', ""));
                }
                text.push('`');
            }
            _ => {
                text.push('"');
                text.push_str(self.pick(&[
                    "a",
                    "comment",
                    "ᚠᚢᚦ",
                    "gebo",
                    "naudiz",
                    "ᛖᚱᛁᛚᚨᛉ",
                    "plain",
                ]));
                text.push('"');
            }
        }
        text
    }

    // ---- types ----------------------------------------------------------------------

    fn type_expr(&mut self, depth: u32) {
        let choice = self.below(if depth < 2 { 10 } else { 8 });
        match choice {
            0..=4 => {
                let t = (*self.pick(SIMPLE_TYPES)).to_string();
                self.ident(&t);
            }
            5..=6 => {
                let (ctor, args) = *self.pick(GENERIC_TYPES);
                let ctor = ctor.to_string();
                self.ident(&ctor);
                self.out.push('<');
                for i in 0..args {
                    if i > 0 {
                        self.out.push(',');
                        self.gap();
                    }
                    self.type_expr(depth + 1);
                }
                self.out.push('>');
            }
            7 if !self.types.is_empty() => {
                let at = usize::try_from(self.below(self.types.len() as u64)).unwrap_or(0);
                let t = self.types.get(at).cloned().unwrap_or_default();
                self.ident(&t);
            }
            8 => {
                // a function type
                self.out.push('(');
                let params = self.below(3);
                for i in 0..params {
                    if i > 0 {
                        self.out.push(',');
                        self.gap();
                    }
                    self.type_expr(depth + 1);
                }
                self.out.push(')');
                self.gap();
                self.out.push_str("->");
                self.gap();
                self.type_expr(depth + 1);
            }
            _ => {
                let t = (*self.pick(SIMPLE_TYPES)).to_string();
                self.ident(&t);
            }
        }
    }

    // ---- patterns -------------------------------------------------------------------

    fn pattern(&mut self, depth: u32) {
        let choice = self.below(if depth < 2 { 12 } else { 9 });
        match choice {
            0 => self.out.push('_'),
            1..=3 => {
                let name = self.name();
                self.ident(&name);
            }
            4 => {
                let text = self.int_literal();
                self.out.push_str(&text);
            }
            5 => {
                // a negative literal, `-0` included
                self.out.push('-');
                let text = self.int_literal();
                self.out.push_str(&text);
            }
            6 => {
                if self.chance(50) {
                    self.out.push('-');
                }
                let text = self.float_literal();
                self.out.push_str(&text);
            }
            7 => {
                let text = self.string_literal();
                self.out.push_str(&text);
            }
            8 => match self.below(3) {
                0 => self.kw(Keyword::True),
                1 => self.kw(Keyword::False),
                _ => self.out.push_str("()"),
            },
            _ => {
                // a struct or variant with its sub-patterns
                let name = self.name();
                self.ident(&name);
                self.out.push('(');
                let args = self.below(3);
                for i in 0..args {
                    if i > 0 {
                        self.out.push(',');
                        self.gap();
                    }
                    self.pattern(depth + 1);
                }
                self.out.push(')');
            }
        }
    }

    // ---- expressions ----------------------------------------------------------------

    /// An expression, as text.
    fn expr(&mut self, depth: u32, ctx: Ctx) -> String {
        let saved = std::mem::take(&mut self.out);
        self.write_expr(depth, ctx);
        std::mem::replace(&mut self.out, saved)
    }

    /// What to write at this depth. The menu is cut down as the depth grows, and is down
    /// to an atom at six, so that a program is always finite. To keep offering a `Binary`
    /// or a `Call` at every depth would be a branching that does not die out.
    fn pick_kind(&mut self, depth: u32) -> Kind {
        let options: &[Kind] = match depth {
            0..=2 => &[
                Atom, Atom, List, Map, Unary, Binary, Binary, Call, Call, Field, Index, Closure,
                Ascribe, If, Match, Loop, Block,
            ],
            3..=5 => &[
                Atom, Atom, Atom, List, Map, Unary, Binary, Binary, Call, Call, Field, Index,
                Ascribe,
            ],
            _ => &[Atom],
        };
        *self.pick(options)
    }

    fn write_expr(&mut self, depth: u32, ctx: Ctx) {
        let kind = self.pick_kind(depth);
        let needed = !bare(kind, ctx);
        // parentheses the tree does not need, sometimes two pairs
        let extra = !needed && self.chance(22);
        let twice = (needed || extra) && self.chance(8);
        if needed || extra {
            self.out.push('(');
        }
        if twice {
            self.out.push('(');
        }
        let inner = if needed || extra { Ctx::Value } else { ctx };
        self.write_kind(kind, depth, inner);
        if twice {
            self.out.push(')');
        }
        if needed || extra {
            self.out.push(')');
        }
    }

    fn write_kind(&mut self, kind: Kind, depth: u32, ctx: Ctx) {
        match kind {
            Atom => match self.below(7) {
                0 | 1 => {
                    let text = self.int_literal();
                    self.out.push_str(&text);
                }
                2 => {
                    let text = self.float_literal();
                    self.out.push_str(&text);
                }
                3 => {
                    let text = self.string_literal();
                    self.out.push_str(&text);
                }
                4 => {
                    let kw = if self.chance(50) {
                        Keyword::True
                    } else {
                        Keyword::False
                    };
                    self.kw(kw)
                }
                5 => self.out.push_str("()"),
                _ => {
                    let name = self.name();
                    self.ident(&name);
                }
            },
            List => {
                self.out.push('[');
                let count = self.below(5);
                for i in 0..count {
                    if i > 0 {
                        self.out.push(',');
                        self.gap();
                    }
                    self.write_expr(depth + 1, Ctx::Value);
                }
                if count > 0 && self.chance(25) {
                    self.out.push(',');
                    self.gap();
                }
                self.out.push(']');
            }
            Map => {
                self.out.push('{');
                let count = 1 + self.below(3);
                for i in 0..count {
                    if i > 0 {
                        self.out.push(',');
                        self.gap();
                    }
                    let key = self.expr(depth + 1, Ctx::Tail);
                    // a key that ends in a block is in parentheses: nothing may follow a
                    // block form, and the `:` of the entry would
                    if Written::new(key.clone()).open {
                        self.out.push('(');
                        self.out.push_str(&key);
                        self.out.push(')');
                    } else {
                        self.out.push_str(&key);
                    }
                    self.gap();
                    self.out.push(':');
                    self.gap();
                    self.write_expr(depth + 1, Ctx::Value);
                }
                if self.chance(25) {
                    self.out.push(',');
                    self.gap();
                }
                self.out.push('}');
            }
            Unary => {
                let op = if self.chance(50) { '-' } else { '!' };
                self.out.push(op);
                // a space at least: `- -\x`, which is never read as one mark
                self.gap();
                self.write_expr(depth + 1, Ctx::Unary);
            }
            Binary => {
                let (op, text) = *self.pick(OPERATORS);
                let power = op.binding_power();
                self.write_expr(depth + 1, Ctx::Left(power));
                self.gap();
                self.out.push_str(text);
                self.gap();
                self.write_expr(depth + 1, Ctx::Right(power));
            }
            Call => {
                self.write_expr(depth + 1, Ctx::Receiver);
                self.out.push('(');
                let count = self.below(4);
                for i in 0..count {
                    if i > 0 {
                        self.out.push(',');
                        self.gap();
                    }
                    self.write_expr(depth + 1, Ctx::Value);
                }
                if count > 0 && self.chance(25) {
                    self.out.push(',');
                    self.gap();
                }
                self.out.push(')');
            }
            Field => {
                self.write_expr(depth + 1, Ctx::Receiver);
                self.out.push('.');
                let name = self.name();
                self.ident(&name);
            }
            Index => {
                self.write_expr(depth + 1, Ctx::Receiver);
                self.out.push('[');
                self.write_expr(depth + 1, Ctx::Value);
                self.out.push(']');
            }
            Closure => {
                let count = self.below(3);
                if count == 0 {
                    self.out.push_str("||");
                } else {
                    self.out.push('|');
                    for i in 0..count {
                        if i > 0 {
                            self.out.push(',');
                            self.gap();
                        }
                        let name = self.fresh();
                        self.ident(&name);
                        if self.chance(40) {
                            self.gap();
                            self.out.push(':');
                            self.gap();
                            self.type_expr(depth + 1);
                        }
                    }
                    if self.chance(10) {
                        self.out.push(',');
                    }
                    self.out.push('|');
                }
                self.gap();
                if self.chance(30) {
                    self.out.push_str("->");
                    self.gap();
                    self.type_expr(depth + 1);
                    self.gap();
                }
                if self.chance(55) {
                    self.out.push('{');
                    self.body(depth + 1, false);
                    self.out.push('}');
                } else {
                    self.write_expr(depth + 1, Ctx::ClosureBody);
                }
            }
            Ascribe => {
                self.out.push('(');
                self.write_expr(depth + 1, Ctx::Value);
                self.gap();
                self.out.push(':');
                self.gap();
                self.type_expr(depth + 1);
                self.out.push(')');
            }
            If | Loop | Match if ctx == Ctx::Statement => {
                // as a statement, written by the caller without a `;` to end open
                self.write_block_form(kind, depth);
            }
            If => {
                self.write_block_form(If, depth);
            }
            Loop => {
                self.write_block_form(Loop, depth);
            }
            Match => {
                self.write_block_form(Match, depth);
            }
            Block => {
                self.out.push('{');
                self.body(depth + 1, false);
                self.out.push('}');
            }
        }
    }

    /// `isaz`, `raido` or `mannaz`, from its keyword to its closing brace.
    fn write_block_form(&mut self, kind: Kind, depth: u32) {
        match kind {
            If => {
                self.kw(Keyword::If);
                self.gap();
                // the condition stands before the `{` of the block
                self.write_expr(depth + 1, Ctx::Tail);
                self.gap();
                self.out.push('{');
                self.body(depth + 1, false);
                self.out.push('}');
                let branch = self.below(3);
                if branch > 0 {
                    self.gap();
                    self.kw(Keyword::Else);
                    self.gap();
                    if branch == 1 {
                        self.out.push('{');
                        self.body(depth + 1, false);
                        self.out.push('}');
                    } else {
                        self.kw(Keyword::If);
                        self.gap();
                        self.write_expr(depth + 1, Ctx::Tail);
                        self.gap();
                        self.out.push('{');
                        self.body(depth + 1, false);
                        self.out.push('}');
                    }
                }
            }
            Loop => {
                self.kw(Keyword::Loop);
                self.gap();
                match self.below(3) {
                    0 => {}
                    1 => {
                        self.write_expr(depth + 1, Ctx::Tail);
                        self.gap();
                    }
                    _ => {
                        if self.chance(20) {
                            self.out.push('_');
                        } else {
                            let name = self.fresh();
                            self.ident(&name);
                        }
                        self.gap();
                        self.kw(Keyword::In);
                        self.gap();
                        self.write_expr(depth + 1, Ctx::Tail);
                        self.gap();
                    }
                }
                self.out.push('{');
                self.body(depth + 1, true);
                self.out.push('}');
            }
            Match => {
                self.kw(Keyword::Match);
                self.gap();
                self.write_expr(depth + 1, Ctx::Tail);
                self.gap();
                self.out.push('{');
                let arms = 1 + self.below(4);
                let mut open = false;
                for i in 0..arms {
                    let arm = self.arm(depth + 1);
                    // the comma after the arm before, unless that is a block form that may
                    // do without one and no operator or bracket follows it
                    let omitted = open && !arm.continues() && self.chance(50);
                    if i > 0 {
                        if !omitted {
                            self.out.push(',');
                        }
                        self.line();
                    }
                    self.out.push_str(&arm.text);
                    open = arm.open;
                }
                if !open && self.chance(30) {
                    self.out.push(',');
                }
                self.line();
                self.out.push('}');
            }
            _ => {}
        }
    }

    /// One arm of a `mannaz`: its text, and whether its body is a block form, which may
    /// do without a comma.
    fn arm(&mut self, depth: u32) -> Written {
        let saved = std::mem::take(&mut self.out);
        self.pattern(depth + 1);
        self.gap();
        self.out.push_str("=>");
        self.gap();
        if self.chance(45) {
            let form = self.pick(&[If, Loop, Block]);
            match form {
                Block => {
                    self.out.push('{');
                    self.body(depth + 1, false);
                    self.out.push('}');
                }
                If => {
                    self.kw(Keyword::If);
                    self.gap();
                    self.write_expr(depth + 1, Ctx::Tail);
                    self.gap();
                    self.out.push('{');
                    self.body(depth + 1, false);
                    self.out.push('}');
                    if self.chance(30) {
                        self.gap();
                        self.kw(Keyword::Else);
                        self.gap();
                        self.out.push('{');
                        self.body(depth + 1, false);
                        self.out.push('}');
                    }
                }
                _ => {
                    self.kw(Keyword::Loop);
                    self.gap();
                    self.out.push('{');
                    self.body(depth + 1, true);
                    self.out.push('}');
                }
            }
            let text = std::mem::replace(&mut self.out, saved);
            Written { open: true, text }
        } else {
            self.write_expr(depth + 1, Ctx::ArmBody);
            let text = std::mem::replace(&mut self.out, saved);
            Written { text, open: false }
        }
    }

    // ---- statements -----------------------------------------------------------------

    /// The body of a block, between its braces: statements, then perhaps a value.
    fn body(&mut self, depth: u32, in_loop: bool) {
        self.line();
        let count = self.below(4);
        let mut statements = Vec::new();
        for _ in 0..count {
            statements.push(self.statement(depth, in_loop));
        }
        let value = self
            .chance(35)
            .then(|| self.expr(depth + 1, Ctx::Statement));
        self.lay(&statements, value.as_deref());
        self.line();
    }

    /// Write statements one after the other, each closed with `;` when it is open and the
    /// next one would be read as its continuation.
    fn lay(&mut self, statements: &[Written], value: Option<&str>) {
        let mut open = false;
        for statement in statements.iter() {
            self.out.push_str(close_if(open, statement.continues()));
            self.line();
            self.out.push_str(&statement.text);
            open = statement.open;
        }
        if let Some(value) = value {
            self.out.push_str(close_if(open, continues(value)));
            if !statements.is_empty() {
                self.line();
            }
            self.out.push_str(value);
        } else if open && self.chance(40) {
            self.out.push(';');
        }
    }

    fn statement(&mut self, depth: u32, in_loop: bool) -> Written {
        let saved = std::mem::take(&mut self.out);
        let choice = self.below(100);
        match choice {
            0..=30 => {
                // a binding. `_` drops its value and may not be `uruz`
                self.kw(Keyword::Let);
                self.gap();
                if self.chance(8) {
                    self.out.push('_');
                } else {
                    if self.chance(25) {
                        self.kw(Keyword::Mut);
                        self.gap();
                    }
                    let name = self.fresh();
                    self.ident(&name);
                }
                if self.chance(40) {
                    self.gap();
                    self.out.push(':');
                    self.gap();
                    self.type_expr(depth + 1);
                }
                self.gap();
                self.out.push('=');
                self.gap();
                self.write_expr(depth + 1, Ctx::Value);
                self.out.push(';');
            }
            31..=45 => {
                // an assignment to a place
                let name = self.name();
                self.ident(&name);
                let steps = self.below(3);
                for _ in 0..steps {
                    if self.chance(50) {
                        self.out.push('.');
                        let field = self.name();
                        self.ident(&field);
                    } else {
                        self.out.push('[');
                        self.write_expr(depth + 1, Ctx::Value);
                        self.out.push(']');
                    }
                }
                self.gap();
                self.out.push('=');
                self.gap();
                self.write_expr(depth + 1, Ctx::Value);
                self.out.push(';');
            }
            46..=49 => {
                self.kw(Keyword::Return);
                if self.chance(80) {
                    self.gap();
                    self.write_expr(depth + 1, Ctx::Value);
                }
                self.out.push(';');
            }
            50..=53 if in_loop => {
                let kw = if self.chance(50) {
                    Keyword::Break
                } else {
                    Keyword::Continue
                };
                self.kw(kw);
                self.out.push(';');
            }
            54..=70 => {
                // an expression as a statement; a block form may do without its `;`
                self.write_expr(depth + 1, Ctx::Statement);
                let text = self.out.clone();
                if !starts_block_form(&text) || self.chance(55) {
                    self.out.push(';');
                }
            }
            _ => {
                self.write_expr(depth + 1, Ctx::Statement);
                self.out.push(';');
            }
        }
        let text = std::mem::replace(&mut self.out, saved);
        Written::new(text)
    }

    // ---- declarations and the file ---------------------------------------------------

    fn item(&mut self) {
        match self.below(3) {
            0 => {
                self.kw(Keyword::Fn);
                self.gap();
                let name = self.fresh();
                self.ident(&name);
                self.out.push('(');
                let count = self.below(4);
                for i in 0..count {
                    if i > 0 {
                        self.out.push(',');
                        self.gap();
                    }
                    let param = self.fresh();
                    self.ident(&param);
                    self.gap();
                    self.out.push(':');
                    self.gap();
                    self.type_expr(1);
                }
                if count > 0 && self.chance(10) {
                    self.out.push(',');
                }
                self.out.push(')');
                self.gap();
                self.out.push_str("->");
                self.gap();
                self.type_expr(1);
                self.gap();
                self.out.push('{');
                self.body(1, false);
                self.out.push('}');
            }
            1 => {
                self.kw(Keyword::Struct);
                self.gap();
                let name = self.fresh();
                self.ident(&name);
                self.types.push(name);
                self.gap();
                self.out.push('{');
                let count = self.below(4);
                for i in 0..count {
                    if i > 0 || self.chance(30) {
                        self.line();
                    } else {
                        self.out.push(' ');
                    }
                    let field = self.fresh();
                    self.ident(&field);
                    self.gap();
                    self.out.push(':');
                    self.gap();
                    self.type_expr(1);
                    self.out.push(',');
                }
                self.line();
                self.out.push('}');
            }
            _ => {
                self.kw(Keyword::Enum);
                self.gap();
                let name = self.fresh();
                self.ident(&name);
                self.types.push(name);
                self.gap();
                self.out.push('{');
                let count = 1 + self.below(4);
                for i in 0..count {
                    if i > 0 || self.chance(30) {
                        self.line();
                    } else {
                        self.out.push(' ');
                    }
                    let variant = self.fresh();
                    self.ident(&variant);
                    if self.chance(50) {
                        self.out.push('(');
                        let payloads = 1 + self.below(3);
                        for p in 0..payloads {
                            if p > 0 {
                                self.out.push(',');
                                self.gap();
                            }
                            self.type_expr(1);
                        }
                        self.out.push(')');
                    }
                    self.out.push(',');
                }
                self.line();
                self.out.push('}');
            }
        }
    }

    fn file(&mut self) {
        if self.chance(30) {
            self.comment(false);
            self.newline();
        }
        if self.chance(20) {
            self.comment(true);
        }
        let tops = 1 + self.below(7);
        let mut open = false;
        for _ in 0..tops {
            // a declaration begins with a keyword: it never continues an open statement
            if self.below(10) < 3 {
                self.line();
                self.item();
                open = false;
            } else {
                let statement = self.statement(0, false);
                self.out.push_str(close_if(open, statement.continues()));
                self.line();
                self.out.push_str(&statement.text);
                open = statement.open;
            }
        }
        if open && self.chance(50) {
            self.out.push(';');
        }
        if self.chance(25) {
            self.comment(false);
        }
        if self.chance(25) {
            self.line();
            let line = self.chance(50);
            self.comment(line);
        }
        if !self.out.ends_with('\n') && self.chance(85) {
            self.out.push('\n');
        }
    }
}

/// Does a text start with an operator or a bracket?
fn continues(text: &str) -> bool {
    text.chars()
        .next()
        .is_some_and(|c| OPERATOR_START.contains(c))
}
