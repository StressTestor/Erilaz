//! The checked program: what the interpreter runs.
//!
//! Every name is resolved. A local variable is a slot of its frame, a variable a closure
//! copied is a capture, a top-level binding is a global. Types are gone, except where a
//! built-in needs one at run time (`\dekode`, `\type_name`): those are in
//! [`Program::types`].

use std::rc::Rc;

use erilaz_core::Span;
pub use erilaz_syntax::ast::BinOp;

use crate::tables::{Builtin, Grant};
use crate::types::{DefId, Type};

/// The index of a type in [`Program::types`].
pub type TypeRef = usize;

/// An expression and where it stands.
#[derive(Debug)]
pub struct Ex {
    /// Its bytes in the source.
    pub span: Span,
    /// What it does.
    pub kind: Ek,
}

/// Where a variable lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    /// A slot of the running frame.
    Local(u32),
    /// A top-level binding.
    Global(u32),
}

/// The kinds of expression.
#[derive(Debug)]
pub enum Ek {
    /// `()`.
    Unit,
    /// A Boolean.
    Bool(bool),
    /// An integer.
    Int(i64),
    /// A float.
    Float(f64),
    /// A text.
    Str(Rc<str>),
    /// A string literal that is a path.
    Path(Rc<str>),
    /// A list.
    List(Vec<Ex>),
    /// A map.
    Map(Vec<(Ex, Ex)>),
    /// A variable.
    Var(Slot),
    /// A variable the running closure copied when it was made.
    Capture(u32),
    /// A declared function.
    Func(u32),
    /// A built-in as a value, with the type it needs.
    Builtin(Builtin, Option<TypeRef>),
    /// A constructor as a value, or a variant without payload when it takes nothing.
    Ctor(DefId, Option<u32>, u32),
    /// `-x`.
    Neg(Box<Ex>),
    /// `!x`.
    Not(Box<Ex>),
    /// `a op b`.
    Bin(BinOp, Box<(Ex, Ex)>),
    /// A call of a value.
    Call(Box<Ex>, Vec<Ex>),
    /// A call of a declared function.
    CallFn(u32, Vec<Ex>),
    /// A call of a built-in.
    CallBuiltin(Builtin, Vec<Ex>, Option<TypeRef>),
    /// A call of a built-in that changes its first argument.
    CallMut(Builtin, Box<Place>, Vec<Ex>),
    /// The making of a struct or a variant.
    Make(DefId, Option<u32>, Vec<Ex>),
    /// `a.f`, by the index of the field.
    Field(Box<Ex>, u32),
    /// `a[i]`.
    Index(Box<(Ex, Ex)>),
    /// The making of a closure.
    Closure(Rc<Lambda>),
    /// A conditional.
    If(Box<(Ex, Ex, Option<Ex>)>),
    /// A match.
    Match(Box<Ex>, Vec<(Pattern, Ex)>, (u32, u32)),
    /// `raido { … }`.
    Forever(Box<Ex>),
    /// `raido c { … }`.
    While(Box<(Ex, Ex)>),
    /// `raido x ingwaz e { … }`: the slot, what is iterated, the body.
    Each(Option<u32>, Box<(Ex, Ex)>),
    /// A block, and the slots its bindings use, which are emptied when it ends.
    Block(Vec<St>, Option<Box<Ex>>, (u32, u32)),
    /// `gebo`.
    Return(Option<Box<Ex>>),
    /// `berkanan`.
    Break,
    /// `kauna`.
    Continue,
}

/// A statement.
#[derive(Debug)]
pub enum St {
    /// A binding. No slot for `_`.
    Let(Option<Slot>, Ex),
    /// An assignment.
    Assign(Place, Ex),
    /// An expression whose value is dropped.
    Expr(Ex),
}

/// A place that can be changed.
#[derive(Debug)]
pub struct Place {
    /// Where it stands.
    pub span: Span,
    /// The variable it starts at.
    pub root: Slot,
    /// The way from there.
    pub path: Vec<Step>,
}

/// One step into a value.
#[derive(Debug)]
pub enum Step {
    /// A field, by its index.
    Field(u32),
    /// An element of a list or the value of a key.
    Index(Ex),
}

/// The code of a closure.
#[derive(Debug)]
pub struct Lambda {
    /// How many parameters it takes: they are its first slots.
    pub params: u32,
    /// How many slots its frame has.
    pub slots: u32,
    /// What it copies when it is made, in the frame that makes it.
    pub captures: Vec<Ex>,
    /// Its body.
    pub body: Ex,
}

/// The code of a declared function.
#[derive(Debug)]
pub struct FnCode {
    /// Its name.
    pub name: Rc<str>,
    /// How many parameters it takes: they are its first slots.
    pub params: u32,
    /// How many slots its frame has.
    pub slots: u32,
    /// Its body.
    pub body: Ex,
}

/// A pattern.
#[derive(Clone, Debug)]
pub enum Pattern {
    /// Matches anything.
    Wild,
    /// Matches anything and binds it.
    Bind(u32),
    /// `()`.
    Unit,
    /// A Boolean.
    Bool(bool),
    /// An integer.
    Int(i64),
    /// A float.
    Float(f64),
    /// A text.
    Str(Rc<str>),
    /// A struct, with a pattern for each field.
    Struct(Vec<Pattern>),
    /// A variant, with a pattern for each payload.
    Variant(u32, Vec<Pattern>),
}

/// A place where a program names a built-in that needs a grant.
#[derive(Clone, Debug)]
pub struct GrantUse {
    /// The grant.
    pub grant: Grant,
    /// The built-in.
    pub builtin: Builtin,
    /// Where it is named.
    pub span: Span,
    /// Its first argument.
    pub arg: GrantArg,
}

/// What is known of the path or the variable before the program runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GrantArg {
    /// A literal: this is it.
    Literal(Rc<str>),
    /// Worked out while the program runs.
    Computed,
    /// The function is named and not called there.
    NotCalled,
}

/// A checked file or REPL entry.
#[derive(Debug, Default)]
pub struct Program {
    /// The functions it declares, after those of the session.
    pub fns: Vec<Rc<FnCode>>,
    /// Its statements, in order.
    pub main: Vec<St>,
    /// The expression a REPL entry ends with, and its type.
    pub tail: Option<(Ex, TypeRef)>,
    /// How many slots the frame of the statements has.
    pub slots: u32,
    /// The top-level bindings it adds: name, global, type.
    pub bindings: Vec<(Rc<str>, u32, TypeRef)>,
    /// Types the interpreter needs.
    pub types: Vec<Type>,
    /// Every use of a built-in that needs a grant.
    pub grants: Vec<GrantUse>,
}
