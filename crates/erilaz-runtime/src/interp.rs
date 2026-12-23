//! The evaluator.
//!
//! Each kind of expression has a function of its own that is kept out of line, so that
//! the one function that recurses for every expression has a small stack frame. That is
//! what lets `max_eval_depth` nested evaluations fit in the stack of the host.

use std::io::{self, BufRead, ErrorKind, Write};
use std::rc::Rc;

use erilaz_capability::{Denied, Grants};
use erilaz_checker::ir::{BinOp, Ek, Ex, FnCode, Pattern, Place, Program, Slot, St, Step};
use erilaz_checker::{Type, TypeDef};
use erilaz_core::limits::{
    MAX_CALL_DEPTH, MAX_EVAL_DEPTH, MAX_LIST_LEN, MAX_MAP_LEN, MAX_STRING_BYTES,
};
use erilaz_core::runes::ident_both;
use erilaz_core::{Code, Diagnostic, SourceFile, Span, Style};

use crate::display::{Names, display};
use crate::value::{Blob, Entries, Items, Key, Value, equal, live_bytes};

/// How many calls of a call path are printed.
const PATH_SHOWN: usize = 8;

/// A runtime error: what happened, and in which source.
#[derive(Clone, Debug)]
pub struct Failure {
    /// The diagnostic, with the call path in its notes.
    pub diagnostic: Diagnostic,
    /// The source its positions are in.
    pub file: Rc<SourceFile>,
}

/// Why an evaluation gives no value.
#[derive(Debug)]
pub enum Stop {
    /// `berkanan`.
    Break,
    /// `kauna`.
    Continue,
    /// `gebo`; the value waits in the interpreter.
    Return,
    /// A runtime error.
    Fail(Box<Failure>),
    /// `\exit`, or stdout closed early.
    Exit(i32),
}

/// The result of an evaluation.
pub(crate) type V<T = Value> = Result<T, Stop>;

/// What goes wrong inside an operation that does not know where it stands.
pub(crate) type Wrong = (Code, String);

/// The streams of a run.
pub struct Io {
    /// stdout.
    pub out: Box<dyn Write>,
    /// stderr.
    pub err: Box<dyn Write>,
    /// stdin.
    pub input: Box<dyn BufRead>,
}

/// The budget of a run (SPEC 13.1). The default is none.
#[derive(Clone, Copy, Debug, Default)]
pub struct Budget {
    /// How many expressions may be evaluated.
    pub steps: Option<u64>,
    /// How many bytes live values may hold.
    pub memory: Option<u64>,
}

struct Source {
    file: Rc<SourceFile>,
    types: Vec<Rc<Type>>,
}

#[derive(Default)]
struct Frame {
    slots: Vec<Value>,
    captures: Option<Rc<Items>>,
    source: u32,
}

struct Call {
    name: Option<Rc<str>>,
    span: Span,
    source: u32,
}

/// The interpreter and everything a session keeps.
pub struct Interp {
    pub(crate) defs: Rc<Vec<TypeDef>>,
    pub(crate) grants: Grants,
    pub(crate) args: Vec<String>,
    /// The streams.
    pub io: Io,
    /// How values are printed.
    pub style: Style,
    budget: Budget,
    steps_left: u64,
    fns: Vec<(Rc<FnCode>, u32)>,
    globals: Vec<Value>,
    sources: Vec<Source>,
    frame: Frame,
    calls: Vec<Call>,
    depth: u32,
    returned: Value,
}

impl Interp {
    /// An interpreter that has run nothing yet.
    pub fn new(io: Io, grants: Grants, args: Vec<String>, budget: Budget) -> Interp {
        Interp {
            defs: Rc::new(Vec::new()),
            grants,
            args,
            io,
            style: Style::Rune,
            budget,
            steps_left: u64::MAX,
            fns: Vec::new(),
            globals: Vec::new(),
            sources: Vec::new(),
            frame: Frame::default(),
            calls: Vec::new(),
            depth: 0,
            returned: Value::Unit,
        }
    }

    /// Run a checked file or REPL entry. Gives the value of the expression it ends with.
    /// When it fails, what it declared is gone again; what it changed stays changed.
    pub fn run(
        &mut self,
        program: Program,
        file: Rc<SourceFile>,
        defs: Rc<Vec<TypeDef>>,
    ) -> Result<Option<(Value, Rc<Type>)>, Stop> {
        let (fns, globals) = (self.fns.len(), self.globals.len());
        let old_defs = std::mem::replace(&mut self.defs, defs);
        let source = u32::try_from(self.sources.len()).unwrap_or(u32::MAX);
        self.sources.push(Source {
            file,
            types: program.types.into_iter().map(Rc::new).collect(),
        });
        self.fns
            .extend(program.fns.into_iter().map(|f| (f, source)));
        for (_, id, _) in &program.bindings {
            let need = (*id as usize).saturating_add(1);
            if self.globals.len() < need {
                self.globals.resize(need, Value::Unit);
            }
        }
        self.steps_left = self.budget.steps.unwrap_or(u64::MAX);
        self.frame = Frame {
            slots: vec![Value::Unit; program.slots as usize],
            captures: None,
            source,
        };
        self.calls.clear();
        self.depth = 0;
        let result = self.statements(&program.main).and_then(|()| {
            let Some((tail, ty)) = &program.tail else {
                return Ok(None);
            };
            let value = self.eval(tail)?;
            Ok(Some((value, self.type_at(*ty))))
        });
        self.frame = Frame::default();
        if result.is_err() {
            self.fns.truncate(fns);
            self.globals.truncate(globals);
            self.defs = old_defs;
        }
        result
    }

    /// The value of a top-level binding.
    pub fn global(&self, id: u32) -> Value {
        self.globals.get(id as usize).cloned().unwrap_or_default()
    }

    fn type_at(&self, index: usize) -> Rc<Type> {
        self.sources
            .get(self.frame.source as usize)
            .and_then(|s| s.types.get(index))
            .cloned()
            .unwrap_or_else(|| Rc::new(Type::Never))
    }

    // ----- failures -----

    /// A runtime error at a place of the running source, with the calls that led there.
    pub(crate) fn failure(&self, code: Code, message: impl Into<String>, span: Span) -> Stop {
        let mut d = Diagnostic::error(code, message, span);
        let place = |source: u32, span: Span| {
            self.sources
                .get(source as usize)
                .map_or_else(String::new, |s| {
                    let pos = s.file.pos(span.start);
                    format!("{}:{}:{}", s.file.name, pos.line, pos.col)
                })
        };
        for call in self.calls.iter().rev().take(PATH_SHOWN) {
            let name = call
                .name
                .as_deref()
                .map_or_else(|| "a closure".to_string(), ident_both);
            d = d.note(format!(
                "in {name}, called at {}",
                place(call.source, call.span)
            ));
        }
        let more = self.calls.len().saturating_sub(PATH_SHOWN);
        if more > 0 {
            d = d.note(format!("and {more} more calls above these"));
        }
        let file = self
            .sources
            .get(self.frame.source as usize)
            .map_or_else(|| SourceFile::new("", ""), |s| Rc::clone(&s.file));
        Stop::Fail(Box::new(Failure {
            diagnostic: d,
            file,
        }))
    }

    pub(crate) fn wrong<T>(&self, result: Result<T, Wrong>, span: Span) -> V<T> {
        result.map_err(|(code, message)| self.failure(code, message, span))
    }

    pub(crate) fn denied(&self, d: &Denied, span: Span) -> Stop {
        let what = crate::quote(&d.what);
        let (verb, value) = match d.access {
            erilaz_capability::Access::Read => ("read", "<path>"),
            erilaz_capability::Access::Write => ("write", "<path>"),
            erilaz_capability::Access::Env => ("read the variable", "<NAME>"),
        };
        match self.failure(
            Code::E4001,
            format!("the script may not {verb} {what}"),
            span,
        ) {
            Stop::Fail(mut f) => {
                f.diagnostic.notes.insert(
                    0,
                    format!(
                        "no grant covers it: start erilaz with `{}={value}`",
                        d.access.flag()
                    ),
                );
                Stop::Fail(f)
            }
            other => other,
        }
    }

    fn bug(&self, what: &str, span: Span) -> Stop {
        self.failure(
            Code::E6001,
            format!("internal error: {what}. This is a bug in erilaz, not in the program"),
            span,
        )
    }

    // ----- output -----

    /// Write to stdout. When its reader is gone the program ends quietly.
    pub(crate) fn write_out(&mut self, text: &str, span: Span) -> V<()> {
        let done = self.io.out.write_all(text.as_bytes());
        self.written(done, span)
    }

    /// Write to stderr, after what stdout still holds.
    pub(crate) fn write_err(&mut self, text: &str, span: Span) -> V<()> {
        self.flush(span)?;
        let done = self
            .io
            .err
            .write_all(text.as_bytes())
            .and_then(|()| self.io.err.flush());
        self.written(done, span)
    }

    /// Hand what was written to the system.
    pub(crate) fn flush(&mut self, span: Span) -> V<()> {
        let done = self.io.out.flush();
        self.written(done, span)
    }

    fn written(&self, done: io::Result<()>, span: Span) -> V<()> {
        match done {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == ErrorKind::BrokenPipe => Err(Stop::Exit(0)),
            Err(_) => Err(self.failure(Code::E3008, "the output could not be written", span)),
        }
    }

    /// The text of a value, as `\str` gives it.
    pub fn show(&self, v: &Value) -> Option<String> {
        let function = |id: u32| {
            self.fns
                .get(id as usize)
                .map_or_else(String::new, |(f, _)| f.name.to_string())
        };
        let names = Names {
            defs: &self.defs,
            function: &function,
            style: self.style,
        };
        display(v, &names, MAX_STRING_BYTES)
    }

    // ----- evaluation -----

    fn statements(&mut self, stmts: &[St]) -> V<()> {
        for st in stmts {
            match st {
                St::Expr(e) => {
                    self.eval(e)?;
                }
                St::Let(slot, e) => {
                    let v = self.eval(e)?;
                    if let Some(slot) = slot
                        && let Some(place) = self.slot(*slot)
                    {
                        *place = v;
                    }
                }
                St::Assign(place, e) => {
                    let v = self.eval(e)?;
                    self.assign(place, v)?;
                }
            }
        }
        Ok(())
    }

    fn slot(&mut self, slot: Slot) -> Option<&mut Value> {
        match slot {
            Slot::Local(i) => self.frame.slots.get_mut(i as usize),
            Slot::Global(i) => self.globals.get_mut(i as usize),
        }
    }

    /// Is there anything left of the budget? Asked before every expression.
    fn step(&mut self, span: Span) -> V<()> {
        match self.steps_left.checked_sub(1) {
            Some(left) => self.steps_left = left,
            None => {
                let most = self.budget.steps.unwrap_or(0);
                return Err(self.failure(
                    Code::E3009,
                    format!("the run has used its {most} steps"),
                    span,
                ));
            }
        }
        self.memory(span)
    }

    pub(crate) fn memory(&self, span: Span) -> V<()> {
        match self.budget.memory {
            Some(most) if live_bytes() > most => Err(self.failure(
                Code::E3010,
                format!("the values of the run hold more than {most} bytes"),
                span,
            )),
            _ => Ok(()),
        }
    }

    pub(crate) fn eval(&mut self, e: &Ex) -> V {
        self.step(e.span)?;
        self.depth = self.depth.saturating_add(1);
        let result = if self.depth > MAX_EVAL_DEPTH {
            self.too_deep(e.span)
        } else {
            self.kind(e)
        };
        self.depth = self.depth.saturating_sub(1);
        result
    }

    #[inline(never)]
    fn too_deep(&self, span: Span) -> V {
        Err(self.failure(
            Code::E3005,
            format!("evaluations are nested deeper than {MAX_EVAL_DEPTH} levels"),
            span,
        ))
    }

    #[inline(never)]
    fn kind(&mut self, e: &Ex) -> V {
        match &e.kind {
            Ek::Var(_)
            | Ek::Capture(_)
            | Ek::Unit
            | Ek::Bool(_)
            | Ek::Int(_)
            | Ek::Float(_)
            | Ek::Str(_)
            | Ek::Path(_)
            | Ek::Func(_)
            | Ek::Builtin(..)
            | Ek::Ctor(..) => self.simple(e),
            Ek::List(items) => self.list(items, e.span),
            Ek::Map(entries) => self.map(entries, e.span),
            Ek::Neg(x) => self.negate(x, e.span),
            Ek::Not(x) => self.not(x),
            Ek::Bin(op, sides) => self.binary(*op, sides, e.span),
            Ek::Call(f, args) => self.call(f, args, e.span),
            Ek::CallFn(id, args) => self.call_fn(*id, args, e.span),
            Ek::CallBuiltin(b, args, ty) => self.call_builtin(*b, args, *ty, e.span),
            Ek::CallMut(b, place, args) => self.call_mut(*b, place, args, e.span),
            Ek::Make(def, variant, args) => self.make(*def, *variant, args),
            Ek::Field(x, i) => self.field(x, *i, e.span),
            Ek::Index(sides) => self.index(sides, e.span),
            Ek::Closure(lambda) => self.closure(lambda),
            Ek::If(parts) => self.conditional(parts),
            Ek::Match(value, arms, slots) => self.matching(value, arms, *slots, e.span),
            Ek::Forever(body) => self.forever(body),
            Ek::While(parts) => self.repeat(parts),
            Ek::Each(slot, parts) => self.each(*slot, parts, e.span),
            Ek::Block(stmts, tail, slots) => self.block(stmts, tail.as_deref(), *slots),
            Ek::Return(value) => self.give_back(value.as_deref()),
            Ek::Break => Err(Stop::Break),
            Ek::Continue => Err(Stop::Continue),
        }
    }

    #[inline(never)]
    fn simple(&mut self, e: &Ex) -> V {
        Ok(match &e.kind {
            Ek::Bool(b) => Value::Bool(*b),
            Ek::Int(n) => Value::Int(*n),
            Ek::Float(x) => Value::Float(*x),
            Ek::Str(s) => Value::str(Rc::clone(s)),
            Ek::Path(s) => Value::Path(crate::value::Text::new(Rc::clone(s))),
            Ek::Var(slot) => match self.slot(*slot) {
                Some(v) => v.clone(),
                None => return Err(self.bug("a variable has no slot", e.span)),
            },
            Ek::Capture(i) => {
                let found = self
                    .frame
                    .captures
                    .as_ref()
                    .and_then(|c| c.get(*i as usize))
                    .cloned();
                match found {
                    Some(v) => v,
                    None => return Err(self.bug("a closure lost a variable", e.span)),
                }
            }
            Ek::Func(id) => Value::Func(*id),
            Ek::Builtin(b, ty) => Value::Builtin(*b, ty.map(|t| self.type_at(t))),
            Ek::Ctor(def, Some(v), 0) => Value::Variant(*def, *v, None),
            Ek::Ctor(def, v, _) => Value::Ctor(*def, *v),
            _ => Value::Unit,
        })
    }

    fn all(&mut self, args: &[Ex]) -> V<Vec<Value>> {
        let mut out = Vec::with_capacity(args.len());
        for a in args {
            out.push(self.eval(a)?);
        }
        Ok(out)
    }

    #[inline(never)]
    fn list(&mut self, items: &[Ex], span: Span) -> V {
        if items.len() > MAX_LIST_LEN {
            return Err(self.failure(Code::E3006, too_long("list", MAX_LIST_LEN), span));
        }
        Ok(Value::list(self.all(items)?))
    }

    #[inline(never)]
    fn map(&mut self, entries: &[(Ex, Ex)], span: Span) -> V {
        let mut out = Entries::default();
        for (k, v) in entries {
            let key = self.eval(k)?;
            let value = self.eval(v)?;
            let Some(key) = Key::of(&key) else {
                return Err(self.bug("a key is no key", k.span));
            };
            if out.get(&key).is_some() {
                return Err(self.failure(
                    Code::E3007,
                    "this key stands twice in the map literal",
                    k.span,
                ));
            }
            if out.len() >= MAX_MAP_LEN {
                return Err(self.failure(Code::E3006, too_long("map", MAX_MAP_LEN), span));
            }
            out.set(key, value);
        }
        Ok(Value::Map(Rc::new(out)))
    }

    #[inline(never)]
    fn negate(&mut self, x: &Ex, span: Span) -> V {
        match self.eval(x)? {
            Value::Int(n) => match n.checked_neg() {
                Some(n) => Ok(Value::Int(n)),
                None => Err(self.failure(
                    Code::E3001,
                    format!("`-({n})` does not fit in an `Int`"),
                    span,
                )),
            },
            Value::Float(x) => Ok(Value::Float(-x)),
            _ => Err(self.bug("`-` met a value of another type", span)),
        }
    }

    #[inline(never)]
    fn not(&mut self, x: &Ex) -> V {
        let b = self.truth(x)?;
        Ok(Value::Bool(!b))
    }

    fn truth(&mut self, e: &Ex) -> V<bool> {
        match self.eval(e)? {
            Value::Bool(b) => Ok(b),
            _ => Err(self.bug("a condition is not a Boolean", e.span)),
        }
    }

    #[inline(never)]
    fn binary(&mut self, op: BinOp, sides: &(Ex, Ex), span: Span) -> V {
        match op {
            BinOp::And => return Ok(Value::Bool(self.truth(&sides.0)? && self.truth(&sides.1)?)),
            BinOp::Or => return Ok(Value::Bool(self.truth(&sides.0)? || self.truth(&sides.1)?)),
            _ => {}
        }
        let a = self.eval(&sides.0)?;
        let b = self.eval(&sides.1)?;
        let result = operate(op, a, b);
        self.wrong(result, span)
    }

    #[inline(never)]
    fn call(&mut self, f: &Ex, args: &[Ex], span: Span) -> V {
        let f = self.eval(f)?;
        let args = self.all(args)?;
        self.apply(&f, args, span)
    }

    /// Call a value. The built-ins that take a function come back in here.
    pub(crate) fn apply(&mut self, f: &Value, args: Vec<Value>, span: Span) -> V {
        match f {
            Value::Func(id) => self.enter_fn(*id, args, span),
            Value::Closure(lambda, source, copies) => {
                let frame = self.frame_for(args, lambda.slots, Some(Rc::clone(copies)), *source);
                self.enter(frame, None, &lambda.body, span)
            }
            Value::Builtin(b, ty) => self.builtin(*b, args, ty.as_ref(), span),
            Value::Ctor(def, None) => Ok(Value::Struct(*def, Rc::new(Items::parts(args)))),
            Value::Ctor(def, Some(v)) => {
                Ok(Value::Variant(*def, *v, Some(Rc::new(Items::parts(args)))))
            }
            _ => Err(self.bug("what is called is not a function", span)),
        }
    }

    #[inline(never)]
    fn call_builtin(
        &mut self,
        b: erilaz_checker::Builtin,
        args: &[Ex],
        ty: Option<usize>,
        span: Span,
    ) -> V {
        let args = self.all(args)?;
        let ty = ty.map(|t| self.type_at(t));
        self.builtin(b, args, ty.as_ref(), span)
    }

    #[inline(never)]
    fn call_fn(&mut self, id: u32, args: &[Ex], span: Span) -> V {
        let args = self.all(args)?;
        self.enter_fn(id, args, span)
    }

    fn enter_fn(&mut self, id: u32, args: Vec<Value>, span: Span) -> V {
        let Some((code, source)) = self.fns.get(id as usize).cloned() else {
            return Err(self.bug("a function has no code", span));
        };
        let frame = self.frame_for(args, code.slots, None, source);
        self.enter(frame, Some(Rc::clone(&code.name)), &code.body, span)
    }

    fn frame_for(
        &self,
        mut slots: Vec<Value>,
        count: u32,
        captures: Option<Rc<Items>>,
        source: u32,
    ) -> Frame {
        slots.resize(slots.len().max(count as usize), Value::Unit);
        Frame {
            slots,
            captures,
            source,
        }
    }

    fn enter(&mut self, frame: Frame, name: Option<Rc<str>>, body: &Ex, span: Span) -> V {
        if self.calls.len() >= MAX_CALL_DEPTH as usize {
            return Err(self.failure(
                Code::E3005,
                format!("calls are nested deeper than {MAX_CALL_DEPTH} levels"),
                span,
            ));
        }
        self.calls.push(Call {
            name,
            span,
            source: self.frame.source,
        });
        let outer = std::mem::replace(&mut self.frame, frame);
        let result = self.eval(body);
        self.frame = outer;
        self.calls.pop();
        match result {
            Err(Stop::Return) => Ok(std::mem::take(&mut self.returned)),
            other => other,
        }
    }

    #[inline(never)]
    fn make(&mut self, def: u32, variant: Option<u32>, args: &[Ex]) -> V {
        let parts = Rc::new(Items::parts(self.all(args)?));
        Ok(match variant {
            Some(v) => Value::Variant(def, v, Some(parts)),
            None => Value::Struct(def, parts),
        })
    }

    #[inline(never)]
    fn field(&mut self, x: &Ex, index: u32, span: Span) -> V {
        match self.eval(x)? {
            Value::Struct(_, fields) => match fields.get(index as usize) {
                Some(v) => Ok(v.clone()),
                None => Err(self.bug("a struct has no such field", span)),
            },
            _ => Err(self.bug("a field of something that is no struct", span)),
        }
    }

    #[inline(never)]
    fn index(&mut self, sides: &(Ex, Ex), span: Span) -> V {
        let value = self.eval(&sides.0)?;
        let index = self.eval(&sides.1)?;
        let found = match (&value, &index) {
            (Value::List(items), Value::Int(i)) => at(items, *i)
                .cloned()
                .ok_or_else(|| out_of_range(*i, items.len())),
            (Value::Bytes(b), Value::Int(i)) => at(b, *i)
                .map(|b| Value::Int(i64::from(*b)))
                .ok_or_else(|| out_of_range(*i, b.len())),
            (Value::Map(map), key) => Key::of(key)
                .and_then(|k| map.get(&k).cloned())
                .ok_or_else(|| self.absent(key)),
            _ => return Err(self.bug("an index into something that has none", span)),
        };
        self.wrong(found, span)
    }

    fn absent(&self, key: &Value) -> Wrong {
        let key = match key {
            Value::Str(s) if s.chars().count() <= 60 => crate::quote(s),
            Value::Str(_) => "of this text".to_string(),
            other => self.show(other).unwrap_or_default(),
        };
        (Code::E3003, format!("the map has no key {key}"))
    }

    #[inline(never)]
    fn closure(&mut self, lambda: &Rc<erilaz_checker::ir::Lambda>) -> V {
        let mut copies = Vec::with_capacity(lambda.captures.len());
        for c in &lambda.captures {
            copies.push(self.simple(c)?);
        }
        Ok(Value::Closure(
            Rc::clone(lambda),
            self.frame.source,
            Rc::new(Items::parts(copies)),
        ))
    }

    // ----- control -----

    #[inline(never)]
    fn conditional(&mut self, parts: &(Ex, Ex, Option<Ex>)) -> V {
        if self.truth(&parts.0)? {
            self.eval(&parts.1)
        } else if let Some(other) = &parts.2 {
            self.eval(other)
        } else {
            Ok(Value::Unit)
        }
    }

    /// Empty the slots of a scope that ends, so that what they held can go.
    fn clear(&mut self, (low, high): (u32, u32)) {
        if let Some(slots) = self.frame.slots.get_mut(low as usize..high as usize) {
            slots.fill(Value::Unit);
        }
    }

    #[inline(never)]
    fn block(&mut self, stmts: &[St], tail: Option<&Ex>, slots: (u32, u32)) -> V {
        let result = self.statements(stmts).and_then(|()| match tail {
            Some(e) => self.eval(e),
            None => Ok(Value::Unit),
        });
        self.clear(slots);
        result
    }

    #[inline(never)]
    fn give_back(&mut self, value: Option<&Ex>) -> V {
        self.returned = match value {
            Some(e) => self.eval(e)?,
            None => Value::Unit,
        };
        Err(Stop::Return)
    }

    /// Run the body of a loop once. Says whether the loop goes on.
    fn turn(&mut self, body: &Ex) -> V<bool> {
        match self.eval(body) {
            Ok(_) | Err(Stop::Continue) => Ok(true),
            Err(Stop::Break) => Ok(false),
            Err(other) => Err(other),
        }
    }

    #[inline(never)]
    fn forever(&mut self, body: &Ex) -> V {
        while self.turn(body)? {}
        Ok(Value::Unit)
    }

    #[inline(never)]
    fn repeat(&mut self, parts: &(Ex, Ex)) -> V {
        while self.truth(&parts.0)? {
            if !self.turn(&parts.1)? {
                break;
            }
        }
        Ok(Value::Unit)
    }

    #[inline(never)]
    fn each(&mut self, slot: Option<u32>, parts: &(Ex, Ex), span: Span) -> V {
        let over = self.eval(&parts.0)?;
        let once = |me: &mut Interp, v: Value| -> V<bool> {
            if let Some(slot) = slot
                && let Some(place) = me.slot(Slot::Local(slot))
            {
                *place = v;
            }
            me.turn(&parts.1)
        };
        match &over {
            Value::List(items) => {
                for item in items.iter() {
                    if !once(self, item.clone())? {
                        break;
                    }
                }
            }
            Value::Str(s) => {
                let mut one = [0u8; 4];
                for c in s.chars() {
                    if !once(self, Value::str(&*c.encode_utf8(&mut one)))? {
                        break;
                    }
                }
            }
            Value::Bytes(bytes) => {
                for b in bytes.iter() {
                    if !once(self, Value::Int(i64::from(*b)))? {
                        break;
                    }
                }
            }
            Value::Map(map) => {
                for (key, _) in map.iter() {
                    if !once(self, key.value())? {
                        break;
                    }
                }
            }
            _ => return Err(self.bug("a loop over something that has no elements", span)),
        }
        if let Some(slot) = slot {
            self.clear((slot, slot.saturating_add(1)));
        }
        Ok(Value::Unit)
    }

    #[inline(never)]
    fn matching(&mut self, value: &Ex, arms: &[(Pattern, Ex)], slots: (u32, u32), span: Span) -> V {
        let value = self.eval(value)?;
        for (pattern, body) in arms {
            if self.matches(pattern, &value) {
                drop(value);
                let result = self.eval(body);
                self.clear(slots);
                return result;
            }
        }
        Err(self.bug("no arm matched", span))
    }

    /// Does a pattern match? Its bindings are made on the way. An arm that fails half way
    /// leaves some, which the next arm or the end of the match overwrites. Patterns are
    /// nested no deeper than the parser allows, so this can recurse.
    fn matches(&mut self, p: &Pattern, v: &Value) -> bool {
        match (p, v) {
            (Pattern::Wild, _) | (Pattern::Unit, Value::Unit) => true,
            (Pattern::Bind(slot), v) => {
                if let Some(place) = self.slot(Slot::Local(*slot)) {
                    *place = v.clone();
                }
                true
            }
            (Pattern::Bool(a), Value::Bool(b)) => a == b,
            (Pattern::Int(a), Value::Int(b)) => a == b,
            (Pattern::Float(a), Value::Float(b)) => a == b,
            (Pattern::Str(a), Value::Str(b)) => **a == **b,
            (Pattern::Struct(ps), Value::Struct(_, parts)) => {
                ps.iter().zip(parts.iter()).all(|(p, v)| self.matches(p, v))
            }
            (Pattern::Variant(a, ps), Value::Variant(_, b, parts)) => {
                a == b
                    && match parts {
                        Some(parts) => ps.iter().zip(parts.iter()).all(|(p, v)| self.matches(p, v)),
                        None => true,
                    }
            }
            _ => false,
        }
    }

    // ----- places -----

    /// Work out the way into a place, from the root outward.
    fn way(&mut self, place: &Place) -> V<Vec<Way>> {
        let mut out = Vec::with_capacity(place.path.len());
        for step in &place.path {
            out.push(match step {
                Step::Field(i) => Way::Field(*i),
                Step::Index(e) => Way::At(self.eval(e)?),
            });
        }
        Ok(out)
    }

    fn assign(&mut self, place: &Place, value: Value) -> V<()> {
        let mut way = self.way(place)?;
        let last = way.pop();
        let Some(root) = self.slot(place.root) else {
            return Err(self.bug("a variable has no slot", place.span));
        };
        let result = reach(root, &way).and_then(|target| match (target, last) {
            (target, None) => {
                *target = value;
                Ok(())
            }
            (Value::Map(map), Some(Way::At(key))) => {
                let Some(key) = Key::of(&key) else {
                    return Err((Code::E6001, "internal error: a key is no key".to_string()));
                };
                if map.get(&key).is_none() && map.len() >= MAX_MAP_LEN {
                    return Err((Code::E3006, too_long("map", MAX_MAP_LEN)));
                }
                Rc::make_mut(map).set(key, value);
                Ok(())
            }
            (target, Some(step)) => {
                *reach(target, std::slice::from_ref(&step))? = value;
                Ok(())
            }
        });
        self.wrong(result, place.span)
    }

    #[inline(never)]
    fn call_mut(
        &mut self,
        b: erilaz_checker::Builtin,
        place: &Place,
        args: &[Ex],
        span: Span,
    ) -> V {
        let way = self.way(place)?;
        let args = self.all(args)?;
        let Some(root) = self.slot(place.root) else {
            return Err(self.bug("a variable has no slot", place.span));
        };
        let result = reach(root, &way).and_then(|target| crate::builtins::change(b, target, args));
        let value = self.wrong(result, span)?;
        self.memory(span)?;
        Ok(value)
    }
}

/// One step into a value, worked out.
enum Way {
    Field(u32),
    At(Value),
}

/// The part of a value a way leads to, to change it. What is shared on the way is copied
/// first.
fn reach<'v>(root: &'v mut Value, way: &[Way]) -> Result<&'v mut Value, Wrong> {
    let mut here = root;
    for step in way {
        here = match (here, step) {
            (Value::Struct(_, fields), Way::Field(i)) => {
                let fields = Rc::make_mut(fields);
                fields
                    .part_mut(*i as usize)
                    .ok_or((Code::E6001, "internal error: no such field".to_string()))?
            }
            (Value::List(items), Way::At(Value::Int(i))) => {
                let len = items.len();
                let items = Rc::make_mut(items);
                usize::try_from(*i)
                    .ok()
                    .and_then(|at| items.part_mut(at))
                    .ok_or_else(|| out_of_range(*i, len))?
            }
            (Value::Map(map), Way::At(key)) => Key::of(key)
                .and_then(|k| Rc::make_mut(map).get_mut(&k))
                .ok_or((Code::E3003, "the map has no such key".to_string()))?,
            _ => return Err((Code::E6001, "internal error: no such place".to_string())),
        };
    }
    Ok(here)
}

/// The element at an index, when there is one.
pub(crate) fn at<T>(items: &[T], i: i64) -> Option<&T> {
    usize::try_from(i).ok().and_then(|i| items.get(i))
}

pub(crate) fn out_of_range(i: i64, len: usize) -> Wrong {
    let message = match len {
        0 => format!("the index {i} is out of range: there are no elements"),
        n => format!(
            "the index {i} is out of range: it must be from 0 to {}",
            n.saturating_sub(1)
        ),
    };
    (Code::E3003, message)
}

pub(crate) fn too_long(what: &str, limit: usize) -> String {
    match what {
        "string" => format!("the text would be longer than {limit} bytes"),
        "bytes" => format!("the byte string would be longer than {limit} bytes"),
        what => format!("the {what} would have more than {limit} elements"),
    }
}

fn operate(op: BinOp, a: Value, b: Value) -> Result<Value, Wrong> {
    let truth = match op {
        BinOp::Eq => Some(equal(&a, &b)),
        BinOp::Ne => Some(!equal(&a, &b)),
        _ => None,
    };
    if let Some(truth) = truth {
        return Ok(Value::Bool(truth));
    }
    match (a, b) {
        (Value::Int(a), Value::Int(b)) => integers(op, a, b),
        (Value::Float(a), Value::Float(b)) => Ok(floats(op, a, b)),
        (Value::Str(a), Value::Str(b)) => match op {
            BinOp::Lt => Ok(Value::Bool(*a < *b)),
            BinOp::Le => Ok(Value::Bool(*a <= *b)),
            BinOp::Gt => Ok(Value::Bool(*a > *b)),
            BinOp::Ge => Ok(Value::Bool(*a >= *b)),
            _ => {
                if a.len().saturating_add(b.len()) > MAX_STRING_BYTES {
                    return Err((Code::E3006, too_long("string", MAX_STRING_BYTES)));
                }
                Ok(Value::str([&*a, &*b].concat()))
            }
        },
        (Value::Bytes(a), Value::Bytes(b)) => {
            if a.len().saturating_add(b.len()) > MAX_STRING_BYTES {
                return Err((Code::E3006, too_long("bytes", MAX_STRING_BYTES)));
            }
            Ok(Value::Bytes(Blob::new([&*a, &*b].concat())))
        }
        (Value::List(a), Value::List(b)) => join_lists(a, &b),
        _ => Err((
            Code::E6001,
            "internal error: an operator met values of other types".to_string(),
        )),
    }
}

/// `a` with the elements of `b` after its own. When nobody else holds `a` it is not copied.
pub(crate) fn join_lists(mut a: Rc<Items>, b: &Items) -> Result<Value, Wrong> {
    if a.len().saturating_add(b.len()) > MAX_LIST_LEN {
        return Err((Code::E3006, too_long("list", MAX_LIST_LEN)));
    }
    Rc::make_mut(&mut a).change(|items| items.extend_from_slice(b));
    Ok(Value::List(a))
}

fn integers(op: BinOp, a: i64, b: i64) -> Result<Value, Wrong> {
    let zero = || (Code::E3002, format!("`{a} {} 0` has no value", op.text()));
    let result = match op {
        BinOp::Add => a.checked_add(b),
        BinOp::Sub => a.checked_sub(b),
        BinOp::Mul => a.checked_mul(b),
        BinOp::Div if b == 0 => return Err(zero()),
        BinOp::Rem if b == 0 => return Err(zero()),
        BinOp::Div => a.checked_div(b),
        // The one case that overflows is the smallest `Int` by -1, whose remainder is 0.
        BinOp::Rem => Some(a.checked_rem(b).unwrap_or(0)),
        BinOp::Lt => return Ok(Value::Bool(a < b)),
        BinOp::Le => return Ok(Value::Bool(a <= b)),
        BinOp::Gt => return Ok(Value::Bool(a > b)),
        _ => return Ok(Value::Bool(a >= b)),
    };
    result.map(Value::Int).ok_or_else(|| {
        (
            Code::E3001,
            format!("`{a} {} {b}` does not fit in an `Int`", op.text()),
        )
    })
}

#[allow(clippy::arithmetic_side_effects)] // IEEE 754: nothing here can fail
fn floats(op: BinOp, a: f64, b: f64) -> Value {
    match op {
        BinOp::Add => Value::Float(a + b),
        BinOp::Sub => Value::Float(a - b),
        BinOp::Mul => Value::Float(a * b),
        BinOp::Div => Value::Float(a / b),
        BinOp::Rem => Value::Float(a % b),
        BinOp::Lt => Value::Bool(a < b),
        BinOp::Le => Value::Bool(a <= b),
        BinOp::Gt => Value::Bool(a > b),
        _ => Value::Bool(a >= b),
    }
}
