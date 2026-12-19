//! The syntax tree.
//!
//! Every node has a [`NodeId`] and no position of its own: the byte span of each node is
//! kept in `Chunk::spans`, indexed by its id. Two trees built from the same tokens in a
//! different spelling (runes against ASCII aliases and escapes) then compare equal with
//! `==`, which is what the test of the rune form and the ASCII twin of an example needs.
//! Equality compares every field of every node; the span table is not compared.
//!
//! The tree owns only `Arc`s, `Box`es and `Vec`s, so it is `Send`: a chunk built on the
//! thread with the stack of the host comes back to its caller.

use std::sync::Arc;

use erilaz_core::Span;

/// The index of a node in its chunk. Unique inside the chunk.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(pub u32);

/// A whole file, or one entry of the REPL.
#[derive(Clone, Debug)]
pub struct Chunk {
    /// The declarations and statements, in order.
    pub tops: Vec<Top>,
    /// The expression a REPL entry ends with, without a `;`. Its value is shown.
    pub tail: Option<Box<Expr>>,
    /// The byte span of each node, by id.
    pub spans: Vec<Span>,
    /// Every pair of parentheses that made no node: `(e)` is `e`. Sorted by the `(`. The
    /// formatter drops them and adds back only those an expression needs.
    pub parens: Vec<Paren>,
}

impl PartialEq for Chunk {
    /// Two chunks are equal when their trees are equal. Where the nodes were is not
    /// compared: the rune form and the ASCII form of one program do not agree on that.
    fn eq(&self, other: &Chunk) -> bool {
        self.tops == other.tops && self.tail == other.tail
    }
}

/// A pair of parentheses that made no node: `(e)` is `e`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Paren {
    /// The byte offset of its `(`.
    pub open: u32,
    /// The node inside it: everything between the parentheses is that expression.
    pub wraps: NodeId,
}

impl Chunk {
    /// Is the `(` at this byte offset one that made no node?
    pub fn is_redundant_paren(&self, offset: u32) -> bool {
        self.redundant_paren(offset).is_some()
    }

    /// The node that the pair of parentheses opening at this byte offset wraps, when its
    /// `(` made no node.
    pub fn redundant_paren(&self, offset: u32) -> Option<NodeId> {
        self.parens
            .binary_search_by(|paren| paren.open.cmp(&offset))
            .ok()
            .and_then(|at| self.parens.get(at).map(|paren| paren.wraps))
    }

    /// The span of a node. A foreign id gives an empty span.
    pub fn span(&self, id: NodeId) -> Span {
        self.spans.get(id.0 as usize).copied().unwrap_or_default()
    }
}

/// One top-level declaration or statement.
#[derive(Clone, Debug, PartialEq)]
pub enum Top {
    /// A function, struct or enum declaration.
    Item(Item),
    /// A statement.
    Stmt(Stmt),
}

/// A declaration. Allowed only at the top level.
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    /// `fehu name(params) -> type { … }`
    Fn(Arc<FnDecl>),
    /// `sowilo name { field: type, … }`
    Struct(Arc<StructDecl>),
    /// `ansuz name { variant, variant(type, …) }`
    Enum(Arc<EnumDecl>),
}

/// A name as it was written: always its rune spelling.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Ident {
    /// Its node.
    pub id: NodeId,
    /// The runes.
    pub name: Arc<str>,
}

/// A function declaration. The return type is mandatory.
#[derive(Clone, Debug, PartialEq)]
pub struct FnDecl {
    /// The node of the whole declaration.
    pub id: NodeId,
    /// Its name.
    pub name: Ident,
    /// Its parameters, each with a declared type.
    pub params: Vec<Param>,
    /// Its declared return type.
    pub ret: TypeExpr,
    /// Its body.
    pub body: Block,
}

/// A parameter: a name and a declared type.
#[derive(Clone, Debug, PartialEq)]
pub struct Param {
    /// The name.
    pub name: Ident,
    /// Its declared type.
    pub ty: TypeExpr,
}

/// A struct declaration.
#[derive(Clone, Debug, PartialEq)]
pub struct StructDecl {
    /// The node of the whole declaration.
    pub id: NodeId,
    /// Its name, which is also its constructor.
    pub name: Ident,
    /// Its fields, in declaration order.
    pub fields: Vec<FieldDecl>,
}

/// A field: a name and a type.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldDecl {
    /// The name.
    pub name: Ident,
    /// Its type.
    pub ty: TypeExpr,
}

/// An enum declaration.
#[derive(Clone, Debug, PartialEq)]
pub struct EnumDecl {
    /// The node of the whole declaration.
    pub id: NodeId,
    /// Its name.
    pub name: Ident,
    /// Its variants, in declaration order.
    pub variants: Vec<VariantDecl>,
}

/// A variant: a name and the types of its payloads.
#[derive(Clone, Debug, PartialEq)]
pub struct VariantDecl {
    /// The name.
    pub name: Ident,
    /// The payload types. Empty for a variant without payload.
    pub payload: Vec<TypeExpr>,
}

/// A statement.
#[derive(Clone, Debug, PartialEq)]
pub enum Stmt {
    /// `laukaz [uruz] name [: type] = value;`
    Let(Box<LetStmt>),
    /// `place = value;`
    Assign(Box<AssignStmt>),
    /// An expression whose value is dropped, with or without its `;`.
    Expr(Box<Expr>, Semicolon),
}

/// Whether a `;` followed. It decides whether a block-form expression is the value of
/// its block, so the formatter keeps it as written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Semicolon {
    /// The statement ended with `;`.
    Present,
    /// No `;`: a block-form expression used as a statement.
    Absent,
}

/// What a `laukaz` binds.
#[derive(Clone, Debug, PartialEq)]
pub enum BindTarget {
    /// A name.
    Name(Ident),
    /// The wildcard `_`: the value is evaluated and dropped.
    Wild(NodeId),
}

/// A binding statement.
#[derive(Clone, Debug, PartialEq)]
pub struct LetStmt {
    /// The node of the whole statement.
    pub id: NodeId,
    /// Declared with `uruz`.
    pub mutable: bool,
    /// What it binds.
    pub target: BindTarget,
    /// The declared type, if any.
    pub ty: Option<TypeExpr>,
    /// The initial value.
    pub value: Expr,
}

/// An assignment statement.
#[derive(Clone, Debug, PartialEq)]
pub struct AssignStmt {
    /// The node of the whole statement.
    pub id: NodeId,
    /// The place: a name, or a field or index path that starts at a name.
    pub target: Expr,
    /// The value stored.
    pub value: Expr,
}

/// A block: statements, then an optional value.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    /// The node of the block, including its braces.
    pub id: NodeId,
    /// The statements.
    pub stmts: Vec<Stmt>,
    /// The last expression, when it has no `;`. The value of the block.
    pub tail: Option<Box<Expr>>,
}

/// A type as it is written. The checker resolves it.
#[derive(Clone, Debug, PartialEq)]
pub struct TypeExpr {
    /// Its node.
    pub id: NodeId,
    /// Its kind.
    pub kind: TypeExprKind,
}

/// The kind of a written type.
#[derive(Clone, Debug, PartialEq)]
pub enum TypeExprKind {
    /// A name with optional arguments: `\int`, `\list<\int>`, `\point`.
    Name {
        /// The name.
        name: Ident,
        /// The type arguments inside `<…>`.
        args: Vec<TypeExpr>,
    },
    /// `()` or `\unit`.
    Unit,
    /// `(a, b) -> r`.
    Fn {
        /// The parameter types.
        params: Vec<TypeExpr>,
        /// The return type.
        ret: Box<TypeExpr>,
    },
}

/// An expression.
#[derive(Clone, Debug, PartialEq)]
pub struct Expr {
    /// Its node.
    pub id: NodeId,
    /// Its kind.
    pub kind: ExprKind,
}

impl Expr {
    /// Is this an `isaz`, `mannaz`, `raido` or block expression? Such an expression may
    /// be a statement without `;` and an arm body without a comma, and no postfix
    /// operator applies to it.
    pub fn is_block_form(&self) -> bool {
        matches!(
            self.kind,
            ExprKind::If(_) | ExprKind::Match(_) | ExprKind::Loop(_) | ExprKind::Block(_)
        )
    }
}

/// The kind of an expression.
#[derive(Clone, Debug, PartialEq)]
pub enum ExprKind {
    /// `()`.
    Unit,
    /// `tiwaz` or `naudiz`.
    Bool(bool),
    /// An integer literal.
    Int(i64),
    /// A float literal.
    Float(f64),
    /// A string literal, decoded.
    Str(Arc<str>),
    /// `[a, b]`.
    List(Vec<Expr>),
    /// `{ key: value }`. Not allowed at the start of a statement.
    Map(Vec<MapEntry>),
    /// A name.
    Ident(Ident),
    /// `-x` or `!x`.
    Unary {
        /// The operator.
        op: UnOp,
        /// The operand.
        operand: Box<Expr>,
    },
    /// `lhs op rhs`.
    Binary {
        /// The operator.
        op: BinOp,
        /// The left side.
        lhs: Box<Expr>,
        /// The right side.
        rhs: Box<Expr>,
    },
    /// `callee(args)`. Also the construction of a struct or a variant.
    Call {
        /// What is called.
        callee: Box<Expr>,
        /// The arguments.
        args: Vec<Expr>,
    },
    /// `recv.name`.
    Field {
        /// The receiver.
        recv: Box<Expr>,
        /// The field or method name.
        name: Ident,
    },
    /// `recv[index]`.
    Index {
        /// The indexed value.
        recv: Box<Expr>,
        /// The index or key.
        index: Box<Expr>,
    },
    /// A closure.
    Closure(Box<ClosureDef>),
    /// `(expr: type)`.
    Ascribe {
        /// The expression.
        expr: Box<Expr>,
        /// The type it is checked against.
        ty: TypeExpr,
    },
    /// `isaz c { a } ehwaz { b }`.
    If(Box<IfExpr>),
    /// `mannaz e { pat => body, … }`.
    Match(Box<MatchExpr>),
    /// `raido … { … }`.
    Loop(Box<LoopExpr>),
    /// A block used as an expression.
    Block(Block),
    /// `gebo` with an optional value.
    Return(Option<Box<Expr>>),
    /// `berkanan`.
    Break,
    /// `kauna`.
    Continue,
}

/// One `key: value` of a map literal.
#[derive(Clone, Debug, PartialEq)]
pub struct MapEntry {
    /// The key.
    pub key: Expr,
    /// The value.
    pub value: Expr,
}

/// A unary operator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnOp {
    /// `-`
    Neg,
    /// `!`
    Not,
}

impl UnOp {
    /// How the operator is written.
    pub fn text(self) -> &'static str {
        match self {
            UnOp::Neg => "-",
            UnOp::Not => "!",
        }
    }
}

/// A binary operator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    /// `||`
    Or,
    /// `&&`
    And,
    /// `==`
    Eq,
    /// `!=`
    Ne,
    /// `<`
    Lt,
    /// `<=`
    Le,
    /// `>`
    Gt,
    /// `>=`
    Ge,
    /// `+`
    Add,
    /// `-`
    Sub,
    /// `*`
    Mul,
    /// `/`
    Div,
    /// `%`
    Rem,
}

/// Binding powers of the binary operators, from the loosest to the tightest.
pub mod bp {
    /// `||`
    pub const OR: u8 = 1;
    /// `&&`
    pub const AND: u8 = 2;
    /// `==` `!=` `<` `<=` `>` `>=`, which do not chain
    pub const CMP: u8 = 3;
    /// `+` `-`
    pub const ADD: u8 = 4;
    /// `*` `/` `%`
    pub const MUL: u8 = 5;
    /// unary `-` and `!`, which are right-associative among themselves
    pub const UNARY: u8 = 6;
    /// call, index and field
    pub const POSTFIX: u8 = 7;
}

impl BinOp {
    /// How tightly the operator binds. Higher is tighter. Unary operators bind tighter
    /// than any of these, and postfix operators tighter still. The parser and the
    /// formatter share this table.
    pub fn binding_power(self) -> u8 {
        match self {
            BinOp::Or => bp::OR,
            BinOp::And => bp::AND,
            BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => bp::CMP,
            BinOp::Add | BinOp::Sub => bp::ADD,
            BinOp::Mul | BinOp::Div | BinOp::Rem => bp::MUL,
        }
    }

    /// Do two operators of this kind chain up in one line, as `a + b - c` does? All do,
    /// except the comparisons: `a < b == c` is not an expression.
    pub fn chains(self) -> bool {
        self.binding_power() != bp::CMP
    }

    /// How the operator is written.
    pub fn text(self) -> &'static str {
        match self {
            BinOp::Or => "||",
            BinOp::And => "&&",
            BinOp::Eq => "==",
            BinOp::Ne => "!=",
            BinOp::Lt => "<",
            BinOp::Le => "<=",
            BinOp::Gt => ">",
            BinOp::Ge => ">=",
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::Rem => "%",
        }
    }
}

/// A closure: `|x: T| -> U body`.
#[derive(Clone, Debug, PartialEq)]
pub struct ClosureDef {
    /// The parameters. A parameter without an annotation takes its type from the context.
    pub params: Vec<ClosureParam>,
    /// The declared return type, if any.
    pub ret: Option<TypeExpr>,
    /// The body.
    pub body: Body,
}

/// A parameter of a closure.
#[derive(Clone, Debug, PartialEq)]
pub struct ClosureParam {
    /// The name.
    pub name: Ident,
    /// The declared type, if any.
    pub ty: Option<TypeExpr>,
}

/// The body of a closure: a block or a single expression.
#[derive(Clone, Debug, PartialEq)]
pub enum Body {
    /// `{ … }`
    Block(Block),
    /// One expression.
    Expr(Box<Expr>),
}

/// A conditional.
#[derive(Clone, Debug, PartialEq)]
pub struct IfExpr {
    /// The condition.
    pub cond: Expr,
    /// The branch taken when the condition is true.
    pub then: Block,
    /// The other branch: a block, or another `isaz` expression.
    pub els: Option<Box<Expr>>,
}

/// A pattern match.
#[derive(Clone, Debug, PartialEq)]
pub struct MatchExpr {
    /// What is matched.
    pub scrutinee: Expr,
    /// The arms, tried in order.
    pub arms: Vec<Arm>,
}

/// One `pat => body` of a match.
#[derive(Clone, Debug, PartialEq)]
pub struct Arm {
    /// What it matches.
    pub pat: Pat,
    /// Its value.
    pub body: Expr,
}

/// A loop.
#[derive(Clone, Debug, PartialEq)]
pub struct LoopExpr {
    /// Which loop this is.
    pub kind: LoopKind,
    /// The body.
    pub body: Block,
}

/// The three forms of `raido`.
#[derive(Clone, Debug, PartialEq)]
pub enum LoopKind {
    /// `raido { … }`: runs until `berkanan`.
    Forever,
    /// `raido c { … }`: runs while `c` is true.
    While(Expr),
    /// `raido x ingwaz e { … }`: runs once for each element of `e`.
    ForEach {
        /// The loop variable, or `_`.
        var: BindTarget,
        /// What is iterated. Evaluated once.
        iter: Expr,
    },
}

/// A pattern.
#[derive(Clone, Debug, PartialEq)]
pub struct Pat {
    /// Its node.
    pub id: NodeId,
    /// Its kind.
    pub kind: PatKind,
}

/// The kind of a pattern.
#[derive(Clone, Debug, PartialEq)]
pub enum PatKind {
    /// `_`.
    Wild,
    /// A name. The checker decides whether it binds or names a variant.
    Bind(Ident),
    /// One value, compared with `==`.
    Lit(Lit),
    /// `name(pats)`: a struct, or a variant with its payloads.
    Ctor {
        /// The struct or variant.
        name: Ident,
        /// The sub-patterns.
        args: Vec<Pat>,
    },
}

/// A literal.
#[derive(Clone, Debug, PartialEq)]
pub enum Lit {
    /// `()`.
    Unit,
    /// A Boolean.
    Bool(bool),
    /// An integer.
    Int(i64),
    /// A float.
    Float(f64),
    /// A string.
    Str(Arc<str>),
}
