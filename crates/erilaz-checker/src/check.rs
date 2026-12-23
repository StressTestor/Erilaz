//! The walk over the tree: names, types, and the checked program.

use std::collections::HashMap;
use std::rc::Rc;

use erilaz_core::limits::{MAX_TYPE_DEPTH, MAX_TYPE_PARTS};
use erilaz_core::runes::{Keyword, ident_both, is_identifier, keys_to_runes};
use erilaz_core::{Code, Diagnostic, Span, Style};
use erilaz_syntax::ast::{
    AssignStmt, BinOp, BindTarget, Block, Body, Chunk, ClosureDef, Expr, ExprKind, FnDecl, Ident,
    IfExpr, Item, LetStmt, Lit, LoopExpr, LoopKind, MapEntry, MatchExpr, Pat, PatKind, Semicolon,
    Stmt, Top, UnOp,
};

use crate::defs::{Unsound, builtin_types, soundness, were};
use crate::infer::{Clash, Unifier};
use crate::ir::{
    Ek, Ex, FnCode, GrantArg, GrantUse, Lambda, Pattern, Place, Program, Slot, St, Step, TypeRef,
};
use crate::tables::{Builtin, Grant, Library, Signature};
use crate::types::{
    DefId, OPTION, RESULT, Shape, Spelling, Type, TypeDef, has_equality, has_json, has_order,
    is_key, prelude, type_text,
};
use crate::useful::{Proof, TooComplex, pattern_text};

/// The result of checking one thing.
pub(crate) type R<T> = Result<T, Box<Diagnostic>>;

/// How many missing patterns a diagnostic lists.
const MISSING_SHOWN: usize = 5;
/// After this many diagnostics the checker stops looking for more.
const MAX_DIAGNOSTICS: usize = 50;

/// What a name of the top level is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TopName {
    Global(u32),
    Fn(u32),
    Struct(DefId),
    Variant(DefId, u32),
}

#[derive(Clone, Debug)]
struct GlobalVar {
    name: Rc<str>,
    ty: Type,
    mutable: bool,
}

#[derive(Clone, Debug)]
struct FnSig {
    ty: Type,
    params: Rc<[Type]>,
    ret: Type,
}

/// What earlier entries declared. A script has a fresh one.
#[derive(Clone, Debug)]
pub struct Session {
    /// The declared types, `Option` and `Result` first.
    pub defs: Vec<TypeDef>,
    pub(crate) types: HashMap<Rc<str>, DefId>,
    pub(crate) values: HashMap<Rc<str>, TopName>,
    globals: Vec<GlobalVar>,
    fns: Vec<FnSig>,
    library: Rc<Library>,
}

impl Default for Session {
    fn default() -> Session {
        let defs = prelude();
        let mut values = HashMap::new();
        for (id, def) in defs.iter().enumerate() {
            if let Shape::Enum(variants) = &def.shape {
                for (v, (name, _)) in variants.iter().enumerate() {
                    values.insert(Rc::clone(name), TopName::Variant(small(id), small(v)));
                }
            }
        }
        Session {
            defs,
            types: HashMap::new(),
            values,
            globals: Vec::new(),
            fns: Vec::new(),
            library: Rc::new(Library::default()),
        }
    }
}

impl Session {
    /// The top-level bindings a name can still reach: name and type, in order.
    pub fn bindings(&self) -> Vec<(Rc<str>, Type)> {
        self.globals
            .iter()
            .enumerate()
            .filter(|(i, g)| self.values.get(&g.name) == Some(&TopName::Global(small(*i))))
            .map(|(_, g)| (Rc::clone(&g.name), g.ty.clone()))
            .collect()
    }
}

/// Check a file or a REPL entry. When there is a diagnostic the session is left as it was.
pub fn check(session: &mut Session, chunk: &Chunk) -> Result<Program, Vec<Diagnostic>> {
    let before = session.clone();
    let mut checker = Checker::new(session, chunk);
    let program = checker.program();
    let diags = std::mem::take(&mut checker.diags);
    if diags.is_empty() {
        Ok(program)
    } else {
        *session = before;
        Err(diags)
    }
}

fn small(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

fn error(code: Code, message: impl Into<String>, span: Span) -> Box<Diagnostic> {
    Box::new(Diagnostic::error(code, message, span))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CtxKind {
    Main,
    Fn,
    Closure,
}

#[derive(Clone, Debug)]
struct Local {
    name: Rc<str>,
    slot: u32,
    ty: Type,
    mutable: bool,
}

/// Where a variable is found from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Origin {
    Slot(Slot),
    Capture(u32),
}

impl Origin {
    fn ek(self) -> Ek {
        match self {
            Origin::Slot(slot) => Ek::Var(slot),
            Origin::Capture(i) => Ek::Capture(i),
        }
    }
}

/// The frame being checked: the statements of the file, a function, or a closure.
struct Ctx {
    kind: CtxKind,
    vars: Vec<Local>,
    next: u32,
    slots: u32,
    ret: Option<Type>,
    loops: u32,
    captures: Vec<(Origin, Type)>,
}

impl Ctx {
    fn new(kind: CtxKind, ret: Option<Type>) -> Ctx {
        Ctx {
            kind,
            vars: Vec::new(),
            next: 0,
            slots: 0,
            ret,
            loops: 0,
            captures: Vec::new(),
        }
    }
}

/// What a name means where it stands.
enum Named {
    Var {
        origin: Origin,
        ty: Type,
        mutable: bool,
    },
    Fn(u32),
    Ctor(DefId, Option<u32>),
    Builtin(Builtin),
}

/// An argument: still to be checked, or already.
enum Arg<'e> {
    Raw(&'e Expr),
    Done(Ex, Type),
}

/// What must hold of a type once it is known.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Duty {
    Equality,
    Order,
    Json,
    Key,
}

/// The state of the walk.
pub(crate) struct Checker<'a> {
    pub(crate) session: &'a mut Session,
    pub(crate) chunk: &'a Chunk,
    pub(crate) type_names: HashMap<String, (&'static str, usize)>,
    uni: Unifier,
    ctxs: Vec<Ctx>,
    diags: Vec<Diagnostic>,
    types: Vec<Type>,
    grants: Vec<GrantUse>,
    fresh: Vec<(u32, Span)>,
    duties: Vec<(Duty, Type, Span)>,
    /// Which statement of the file is being checked, and where each item of it stands.
    at: usize,
    items: HashMap<Rc<str>, usize>,
    /// The function being checked, for the rule on bindings that do not exist yet.
    current: Option<u32>,
    first_fn: usize,
    needs: Vec<Option<u32>>,
    callers: Vec<Vec<u32>>,
    top_calls: Vec<(u32, u32, Span)>,
}

impl<'a> Checker<'a> {
    fn new(session: &'a mut Session, chunk: &'a Chunk) -> Checker<'a> {
        let first_fn = session.fns.len();
        Checker {
            session,
            chunk,
            type_names: builtin_types(),
            uni: Unifier::default(),
            ctxs: vec![Ctx::new(CtxKind::Main, None)],
            diags: Vec::new(),
            types: Vec::new(),
            grants: Vec::new(),
            fresh: Vec::new(),
            duties: Vec::new(),
            at: 0,
            items: HashMap::new(),
            current: None,
            first_fn,
            needs: Vec::new(),
            callers: Vec::new(),
            top_calls: Vec::new(),
        }
    }

    #[allow(clippy::boxed_local)] // every step of the walk returns its diagnostic boxed
    fn report(&mut self, d: Box<Diagnostic>) {
        if self.diags.len() < MAX_DIAGNOSTICS {
            self.diags.push(*d);
        }
    }

    fn text(&self, ty: &Type) -> String {
        type_text(&self.uni.resolve(ty), &self.session.defs, Spelling::Prose)
    }

    // ----- the file -----

    fn program(&mut self) -> Program {
        let mut program = Program::default();
        self.declare_items();
        if !self.diags.is_empty() {
            return program;
        }
        let chunk = self.chunk;
        let mut fn_id = self.first_fn;
        for (at, top) in chunk.tops.iter().enumerate() {
            self.at = at;
            if self.diags.len() >= MAX_DIAGNOSTICS {
                break;
            }
            match top {
                Top::Item(Item::Fn(decl)) => {
                    match self.function(decl, small(fn_id)) {
                        Ok(code) => program.fns.push(Rc::new(code)),
                        Err(d) => self.report(d),
                    }
                    fn_id = fn_id.saturating_add(1);
                }
                Top::Item(_) => {}
                Top::Stmt(stmt) => {
                    if let Some((st, _)) = self.stmt(stmt, true) {
                        if let (Stmt::Let(_), St::Let(Some(Slot::Global(g)), _)) = (stmt, &st)
                            && let Some(var) = self.session.globals.get(*g as usize).cloned()
                        {
                            let ty = self.type_ref(&var.ty);
                            program.bindings.push((var.name, *g, ty));
                        }
                        program.main.push(st);
                    }
                }
            }
        }
        self.at = chunk.tops.len();
        if let Some(tail) = &chunk.tail {
            let start = self.start();
            match self.expr(tail, None) {
                Ok((ex, ty)) => {
                    self.finish(start);
                    let ty = self.type_ref(&ty);
                    program.tail = Some((ex, ty));
                }
                Err(d) => {
                    self.abandon(start);
                    self.report(d);
                }
            }
        }
        self.bindings_exist_before_calls();
        for g in &mut self.session.globals {
            g.ty = self.uni.resolve(&g.ty);
        }
        program.slots = self.ctxs.first().map_or(0, |c| c.slots);
        program.types = self.types.iter().map(|t| self.uni.resolve(t)).collect();
        program.grants = std::mem::take(&mut self.grants);
        program
    }

    /// Declare every struct, enum and function of the file, so that they can refer to
    /// each other in any order.
    fn declare_items(&mut self) {
        let chunk = self.chunk;
        let first_def = self.session.defs.len();
        let mut taken_types: HashMap<Rc<str>, Span> = HashMap::new();
        let mut taken: HashMap<Rc<str>, Span> = HashMap::new();
        let mut def_spans = Vec::new();

        for (at, top) in chunk.tops.iter().enumerate() {
            let Top::Item(item) = top else { continue };
            let id = small(self.session.defs.len());
            match item {
                Item::Fn(_) => {}
                Item::Struct(decl) => {
                    self.claim_type(&decl.name, &mut taken_types);
                    self.claim(&decl.name, at, TopName::Struct(id), &mut taken);
                    self.new_def(&decl.name, id, Shape::Struct(Vec::new()));
                    def_spans.push(chunk.span(decl.name.id));
                }
                Item::Enum(decl) => {
                    self.claim_type(&decl.name, &mut taken_types);
                    for (v, variant) in decl.variants.iter().enumerate() {
                        self.claim(
                            &variant.name,
                            at,
                            TopName::Variant(id, small(v)),
                            &mut taken,
                        );
                    }
                    self.new_def(&decl.name, id, Shape::Enum(Vec::new()));
                    def_spans.push(chunk.span(decl.name.id));
                }
            }
        }

        let mut id = first_def;
        let mut fn_id = self.first_fn;
        for (at, top) in chunk.tops.iter().enumerate() {
            let Top::Item(item) = top else { continue };
            match item {
                Item::Struct(decl) => {
                    let mut fields: Vec<(Rc<str>, Type)> = Vec::new();
                    let mut names: HashMap<Rc<str>, Span> = HashMap::new();
                    for f in &decl.fields {
                        self.claim_in(&f.name, "field", &mut names);
                        let ty = self.type_or_report(&f.ty);
                        fields.push((Rc::from(&*f.name.name), ty));
                    }
                    self.set_shape(id, Shape::Struct(fields));
                    id = id.saturating_add(1);
                }
                Item::Enum(decl) => {
                    let mut variants = Vec::new();
                    for v in &decl.variants {
                        let payload = v.payload.iter().map(|t| self.type_or_report(t)).collect();
                        variants.push((Rc::from(&*v.name.name), payload));
                    }
                    self.set_shape(id, Shape::Enum(variants));
                    id = id.saturating_add(1);
                }
                Item::Fn(decl) => {
                    self.claim(&decl.name, at, TopName::Fn(small(fn_id)), &mut taken);
                    let params: Rc<[Type]> = decl
                        .params
                        .iter()
                        .map(|p| self.type_or_report(&p.ty))
                        .collect();
                    let ret = self.type_or_report(&decl.ret);
                    self.session.fns.push(FnSig {
                        ty: Type::Fn(Rc::clone(&params), Rc::new(ret.clone())),
                        params,
                        ret,
                    });
                    self.needs.push(None);
                    self.callers.push(Vec::new());
                    fn_id = fn_id.saturating_add(1);
                }
            }
        }

        for problem in soundness(&self.session.defs, first_def) {
            let (Unsound::Cycle(id) | Unsound::Deep(id)) = problem;
            let name = self
                .session
                .defs
                .get(id as usize)
                .map_or_else(String::new, |d| ident_both(&d.name));
            let span = (id as usize)
                .checked_sub(first_def)
                .and_then(|i| def_spans.get(i))
                .copied()
                .unwrap_or_default();
            let d = match problem {
                Unsound::Cycle(_) => Diagnostic::error(
                    Code::E2012,
                    format!("the type {name} holds itself, so no value of it could be built"),
                    span,
                )
                .note("put the inner value in an `\\option`, a `\\list` or a `\\map`"),
                Unsound::Deep(_) => Diagnostic::error(
                    Code::E2012,
                    format!("the type {name} is nested deeper than {MAX_TYPE_DEPTH} levels"),
                    span,
                ),
            };
            self.report(Box::new(d));
        }
    }

    fn new_def(&mut self, name: &Ident, id: DefId, shape: Shape) {
        let name: Rc<str> = Rc::from(&*name.name);
        self.session.types.insert(Rc::clone(&name), id);
        self.session.defs.push(TypeDef { name, shape });
    }

    fn set_shape(&mut self, id: usize, shape: Shape) {
        if let Some(def) = self.session.defs.get_mut(id) {
            def.shape = shape;
        }
    }

    fn type_or_report(&mut self, t: &erilaz_syntax::ast::TypeExpr) -> Type {
        match self.sound_type(t) {
            Ok(ty) => ty,
            Err(d) => {
                self.report(d);
                Type::Never
            }
        }
    }

    fn claim_in(&mut self, name: &Ident, what: &str, taken: &mut HashMap<Rc<str>, Span>) {
        let span = self.chunk.span(name.id);
        if let Some(first) = taken.insert(Rc::from(&*name.name), span) {
            self.report(Box::new(
                Diagnostic::error(
                    Code::E2002,
                    format!("the {what} {} is declared twice", ident_both(&name.name)),
                    span,
                )
                .label(span, "declared again here")
                .label(first, "first declared here"),
            ));
        }
    }

    fn claim_type(&mut self, name: &Ident, taken: &mut HashMap<Rc<str>, Span>) {
        if self.type_names.contains_key(&*name.name) {
            self.report(error(
                Code::E2002,
                format!("{} is a built-in type", ident_both(&name.name)),
                self.chunk.span(name.id),
            ));
        }
        self.claim_in(name, "type", taken);
    }

    fn claim(
        &mut self,
        name: &Ident,
        at: usize,
        what: TopName,
        taken: &mut HashMap<Rc<str>, Span>,
    ) {
        self.claim_in(name, "name", taken);
        let name: Rc<str> = Rc::from(&*name.name);
        self.items.insert(Rc::clone(&name), at);
        self.session.values.insert(name, what);
    }

    fn function(&mut self, decl: &FnDecl, id: u32) -> R<FnCode> {
        let Some(sig) = self.session.fns.get(id as usize).cloned() else {
            return Err(Box::new(Diagnostic::internal(
                "a function has no signature",
            )));
        };
        self.current = Some(id);
        self.ctxs.push(Ctx::new(CtxKind::Fn, Some(sig.ret.clone())));
        let start = self.start();
        let mut names = HashMap::new();
        for (p, ty) in decl.params.iter().zip(sig.params.iter()) {
            self.claim_in(&p.name, "parameter", &mut names);
            self.declare(&p.name.name, ty.clone(), false);
        }
        let result = self
            .block(&decl.body, Some(&sig.ret))
            .and_then(|(body, ty)| {
                if self.uni.unify(&sig.ret, &ty).is_err() {
                    let at = match &decl.body.tail {
                        Some(tail) => self.chunk.span(tail.id),
                        None => self.chunk.span(decl.name.id),
                    };
                    let ret = self.chunk.span(decl.ret.id);
                    let mut d = self.mismatch(at, &sig.ret, &ty).label(
                        ret,
                        format!("the function returns `{}`", self.text(&sig.ret)),
                    );
                    if decl.body.tail.is_none() {
                        d = d.note(
                            "the body ends without a value: leave out the last `;`, or use `gebo`",
                        );
                    }
                    return Err(Box::new(d));
                }
                Ok(body)
            });
        match &result {
            Ok(_) => self.finish(start),
            Err(_) => self.abandon(start),
        }
        let ctx = self.ctxs.pop();
        self.current = None;
        Ok(FnCode {
            name: Rc::from(&*decl.name.name),
            params: small(decl.params.len()),
            slots: ctx.map_or(0, |c| c.slots),
            body: result?,
        })
    }

    /// A function may use a binding declared above it and be called from a statement
    /// above that binding. Then the binding has no value yet when the function runs.
    fn bindings_exist_before_calls(&mut self) {
        let mut work: Vec<(u32, u32)> = Vec::new();
        for (f, need) in self.needs.iter().enumerate() {
            if let Some(g) = need {
                work.push((*g, small(f)));
            }
        }
        work.sort_unstable();
        let mut deepest: Vec<Option<u32>> = vec![None; self.needs.len()];
        while let Some((g, f)) = work.pop() {
            // The largest need is taken first, so the first one to arrive is the answer.
            let mut stack = vec![f];
            while let Some(f) = stack.pop() {
                if let Some(slot) = deepest.get_mut(f as usize)
                    && slot.is_none()
                {
                    *slot = Some(g);
                    stack.extend(self.callers.get(f as usize).into_iter().flatten());
                }
            }
        }
        for (f, declared, span) in std::mem::take(&mut self.top_calls) {
            if let Some(Some(g)) = deepest.get(f as usize)
                && *g >= declared
            {
                let name = self
                    .session
                    .globals
                    .get(*g as usize)
                    .map_or_else(String::new, |g| ident_both(&g.name));
                self.report(Box::new(
                    Diagnostic::error(
                        Code::E2001,
                        format!("this function uses {name}, which has no value yet here"),
                        span,
                    )
                    .note("move the binding above this statement"),
                ));
            }
        }
    }

    // ----- statements, scopes and the end of a statement -----

    fn start(&self) -> (u32, usize, usize) {
        (self.uni.mark(), self.fresh.len(), self.duties.len())
    }

    fn abandon(&mut self, (_, fresh, duties): (u32, usize, usize)) {
        self.fresh.truncate(fresh);
        self.duties.truncate(duties);
    }

    /// A statement is complete: every type it introduced must be known now, and what its
    /// expressions ask of a type is checked. What still depends on a variable of the
    /// statement around it waits for the end of that one.
    fn finish(&mut self, (mark, fresh, duties): (u32, usize, usize)) {
        let mut reported = false;
        for (var, span) in self.fresh.split_off(fresh) {
            match self.uni.oldest_var(&Type::Var(var)) {
                None => {}
                Some(v) if v < mark => self.fresh.push((var, span)),
                Some(_) => {
                    if !reported {
                        self.report(cannot_infer(span));
                    }
                    reported = true;
                }
            }
        }
        for (duty, ty, span) in self.duties.split_off(duties) {
            match self.uni.oldest_var(&ty) {
                Some(v) if v < mark => {
                    self.duties.push((duty, ty, span));
                    continue;
                }
                Some(_) => continue,
                None => {}
            }
            let ty = self.uni.resolve(&ty);
            if let Err(d) = self.fulfil(duty, &ty, span) {
                self.report(d);
            }
        }
    }

    fn fulfil(&self, duty: Duty, ty: &Type, span: Span) -> R<()> {
        let defs = &self.session.defs;
        let text = self.text(ty);
        match duty {
            Duty::Equality if !has_equality(ty, defs) => {
                let mut d = Diagnostic::error(
                    Code::E2013,
                    format!("values of type `{text}` cannot be compared with `==`"),
                    span,
                );
                if *ty == Type::Sealed {
                    d = d.note("`\\same(\\a, \\b)` compares two sealed values");
                }
                Err(Box::new(d))
            }
            Duty::Order if !has_order(ty) => Err(error(
                Code::E2013,
                format!("values of type `{text}` have no order"),
                span,
            )),
            Duty::Json if !has_json(ty, defs) => Err(error(
                Code::E2014,
                format!("the type `{text}` has no JSON form"),
                span,
            )),
            Duty::Key if !is_key(ty) => Err(self.bad_key(ty, span)),
            _ => Ok(()),
        }
    }

    pub(crate) fn bad_key(&self, ty: &Type, span: Span) -> Box<Diagnostic> {
        error(
            Code::E2015,
            format!("`{}` cannot be the type of a map key", self.text(ty)),
            span,
        )
        .note_box("a key is an `Int`, a `Str` or a `Bool`")
    }

    pub(crate) fn sound(&self, ty: &Type, span: Span) -> R<()> {
        match self.uni.is_within(ty, MAX_TYPE_DEPTH, MAX_TYPE_PARTS) {
            true => Ok(()),
            false => Err(error(
                Code::E2012,
                format!(
                    "this type is nested deeper than {MAX_TYPE_DEPTH} levels, or has more than \
                     {MAX_TYPE_PARTS} parts"
                ),
                span,
            )),
        }
    }

    fn duty(&mut self, duty: Duty, ty: &Type, span: Span) {
        self.duties.push((duty, ty.clone(), span));
    }

    fn fresh(&mut self, span: Span) -> Type {
        let ty = self.uni.fresh();
        if let Type::Var(id) = ty {
            self.fresh.push((id, span));
        }
        ty
    }

    fn type_ref(&mut self, ty: &Type) -> TypeRef {
        self.types.push(ty.clone());
        self.types.len().saturating_sub(1)
    }

    fn ctx(&mut self) -> R<&mut Ctx> {
        self.ctxs
            .last_mut()
            .ok_or_else(|| Box::new(Diagnostic::internal("the checker has no frame")))
    }

    fn declare(&mut self, name: &str, ty: Type, mutable: bool) -> u32 {
        let Some(ctx) = self.ctxs.last_mut() else {
            return 0;
        };
        let slot = ctx.next;
        ctx.next = ctx.next.saturating_add(1);
        ctx.slots = ctx.slots.max(ctx.next);
        ctx.vars.push(Local {
            name: Rc::from(name),
            slot,
            ty,
            mutable,
        });
        slot
    }

    fn open(&mut self) -> (usize, u32) {
        self.ctxs.last().map_or((0, 0), |c| (c.vars.len(), c.next))
    }

    /// Close a scope. Gives the slots its bindings had.
    fn close(&mut self, (vars, next): (usize, u32)) -> (u32, u32) {
        let Some(ctx) = self.ctxs.last_mut() else {
            return (0, 0);
        };
        let used = (next, ctx.next);
        ctx.vars.truncate(vars);
        ctx.next = next;
        used
    }

    /// Check a statement. One that fails is reported, and the name it would have bound is
    /// bound all the same, so that its uses are not reported too.
    fn stmt(&mut self, stmt: &Stmt, top: bool) -> Option<(St, Type)> {
        let start = self.start();
        let result = match stmt {
            Stmt::Let(s) => self.let_stmt(s, top).map(|st| (st, Type::Unit)),
            Stmt::Assign(s) => self.assign(s).map(|st| (st, Type::Unit)),
            Stmt::Expr(e, semi) => self.expr(e, None).and_then(|(ex, ty)| {
                let ty = self.uni.head(&ty);
                if *semi == Semicolon::Absent && !matches!(ty, Type::Unit | Type::Never) {
                    // A block form without `;` that is not the last thing in its block.
                    return Err(Box::new(
                        self.mismatch(ex.span, &Type::Unit, &ty)
                            .note("write `;` after it to drop the value"),
                    ));
                }
                Ok((St::Expr(ex), ty))
            }),
        };
        match result {
            Ok(done) => {
                self.finish(start);
                Some(done)
            }
            Err(d) => {
                self.abandon(start);
                self.report(d);
                if let Stmt::Let(s) = stmt
                    && let BindTarget::Name(name) = &s.target
                {
                    self.bind(name, Type::Never, true, top);
                }
                None
            }
        }
    }

    fn bind(&mut self, name: &Ident, ty: Type, mutable: bool, top: bool) -> Slot {
        if !top {
            return Slot::Local(self.declare(&name.name, ty, mutable));
        }
        let id = small(self.session.globals.len());
        let name: Rc<str> = Rc::from(&*name.name);
        self.session.globals.push(GlobalVar {
            name: Rc::clone(&name),
            ty,
            mutable,
        });
        self.items.remove(&name);
        self.session.values.insert(name, TopName::Global(id));
        Slot::Global(id)
    }

    fn let_stmt(&mut self, s: &LetStmt, top: bool) -> R<St> {
        let (value, ty) = match &s.ty {
            Some(written) => {
                let want = self.sound_type(written)?;
                let (value, ty) = self.expr(&s.value, Some(&want))?;
                if self.uni.unify(&want, &ty).is_err() {
                    let at = self.chunk.span(written.id);
                    let mut d = self.mismatch(value.span, &want, &ty);
                    d.span = at;
                    let d = d.label(
                        at,
                        format!("expected `{}` because of this annotation", self.text(&want)),
                    );
                    return Err(Box::new(d));
                }
                (value, want)
            }
            None => self.expr(&s.value, None)?,
        };
        // Asked before the name is bound: a type that is too large must not be built on.
        self.sound(&ty, value.span)?;
        let slot = match &s.target {
            BindTarget::Wild(_) => None,
            BindTarget::Name(name) => Some(self.bind(name, ty, s.mutable, top)),
        };
        Ok(St::Let(slot, value))
    }

    fn assign(&mut self, s: &AssignStmt) -> R<St> {
        let (place, ty) = self.place(&s.target, "assign to")?;
        let (value, found) = self.expr(&s.value, Some(&ty))?;
        self.agree(value.span, &ty, &found)?;
        Ok(St::Assign(place, value))
    }

    /// The place an expression names: a mutable binding, or a field, element or key of
    /// one.
    fn place(&mut self, e: &Expr, verb: &str) -> R<(Place, Type)> {
        let span = self.chunk.span(e.id);
        match &e.kind {
            ExprKind::Ident(name) => match self.named(name)? {
                Named::Var {
                    origin: Origin::Slot(root),
                    ty,
                    mutable: true,
                } => Ok((
                    Place {
                        span,
                        root,
                        path: Vec::new(),
                    },
                    ty,
                )),
                Named::Var { origin, .. } => {
                    let d = Diagnostic::error(
                        Code::E2010,
                        format!("cannot {verb} {}", ident_both(&name.name)),
                        span,
                    );
                    Err(Box::new(match origin {
                        Origin::Capture(_) => {
                            d.note("a closure holds copies of the variables it uses, and they are read-only")
                        }
                        Origin::Slot(_) => d.note(format!(
                            "it is not mutable: declare it with `{} {}`",
                            Keyword::Let.alias(),
                            Keyword::Mut.alias()
                        )),
                    }))
                }
                _ => Err(error(
                    Code::E2010,
                    format!(
                        "cannot {verb} {}: it is not a variable",
                        ident_both(&name.name)
                    ),
                    span,
                )),
            },
            ExprKind::Field { recv, name } => {
                let (mut place, ty) = self.place(recv, verb)?;
                let (index, ty) = self.field_of(&ty, name, self.chunk.span(recv.id))?;
                place.path.push(Step::Field(index));
                place.span = span;
                Ok((place, ty))
            }
            ExprKind::Index { recv, index } => {
                let (mut place, ty) = self.place(recv, verb)?;
                let (index, ty) = match self.uni.head(&ty) {
                    Type::List(t) => (self.expect(index, &Type::Int)?, (*t).clone()),
                    Type::Map(k, v) => (self.expect(index, &k)?, (*v).clone()),
                    Type::Var(_) => return Err(cannot_infer(self.chunk.span(recv.id))),
                    other => {
                        return Err(error(
                            Code::E2010,
                            format!("an element of a `{}` cannot be changed", self.text(&other)),
                            span,
                        ));
                    }
                };
                place.path.push(Step::Index(index));
                place.span = span;
                Ok((place, ty))
            }
            _ => Err(error(
                Code::E2010,
                format!("cannot {verb} this: it is not a variable or a part of one"),
                span,
            )),
        }
    }

    // ----- names -----

    fn lookup(&mut self, level: usize, name: &str) -> Option<(Origin, Type, bool)> {
        let ctx = self.ctxs.get(level)?;
        if let Some(var) = ctx.vars.iter().rev().find(|v| &*v.name == name) {
            let slot = Origin::Slot(Slot::Local(var.slot));
            return Some((slot, var.ty.clone(), var.mutable));
        }
        if ctx.kind != CtxKind::Closure {
            let TopName::Global(id) = *self.session.values.get(name)? else {
                return None;
            };
            let var = self.session.globals.get(id as usize)?.clone();
            if let Some(need) = self
                .current
                .and_then(|f| (f as usize).checked_sub(self.first_fn))
                .and_then(|f| self.needs.get_mut(f))
            {
                *need = Some(need.map_or(id, |n| n.max(id)));
            }
            return Some((Origin::Slot(Slot::Global(id)), var.ty, var.mutable));
        }
        let (outer, ty, _) = self.lookup(level.checked_sub(1)?, name)?;
        let ctx = self.ctxs.get_mut(level)?;
        let index = match ctx.captures.iter().position(|(o, _)| *o == outer) {
            Some(i) => i,
            None => {
                ctx.captures.push((outer, ty.clone()));
                ctx.captures.len().saturating_sub(1)
            }
        };
        Some((Origin::Capture(small(index)), ty, false))
    }

    fn named(&mut self, name: &Ident) -> R<Named> {
        let span = self.chunk.span(name.id);
        let text: &str = &name.name;
        let level = self.ctxs.len().saturating_sub(1);
        if let Some((origin, ty, mutable)) = self.lookup(level, text) {
            return Ok(Named::Var {
                origin,
                ty,
                mutable,
            });
        }
        let builtin = self.session.library.find(text);
        // A declaration takes the name of a built-in only for the code below it.
        let below = self.items.get(text).is_some_and(|at| *at > self.at);
        if below && let Some(b) = builtin {
            return Ok(Named::Builtin(b));
        }
        if below && let Some((d, v)) = prelude_variant(text) {
            return Ok(Named::Ctor(d, Some(v)));
        }
        match self.session.values.get(text).copied() {
            Some(TopName::Fn(id)) => {
                self.calls(id, span);
                return Ok(Named::Fn(id));
            }
            Some(TopName::Struct(id)) => return Ok(Named::Ctor(id, None)),
            Some(TopName::Variant(id, v)) => return Ok(Named::Ctor(id, Some(v))),
            Some(TopName::Global(_)) | None => {}
        }
        if let Some(b) = builtin {
            return Ok(Named::Builtin(b));
        }
        Err(self.unknown(text, span))
    }

    /// Note that a function can run from here on.
    fn calls(&mut self, id: u32, span: Span) {
        let Some(callee) = (id as usize).checked_sub(self.first_fn) else {
            return;
        };
        match self
            .current
            .and_then(|f| (f as usize).checked_sub(self.first_fn))
        {
            Some(caller) => {
                if let Some(list) = self.callers.get_mut(callee)
                    && list.last() != Some(&small(caller))
                {
                    list.push(small(caller));
                }
            }
            None => {
                let declared = small(self.session.globals.len());
                self.top_calls.push((small(callee), declared, span));
            }
        }
    }

    fn unknown(&self, name: &str, span: Span) -> Box<Diagnostic> {
        let mut d = Diagnostic::error(
            Code::E2001,
            format!("unknown name {}", ident_both(name)),
            span,
        );
        let mut chars = name.chars();
        if let Some(kw) = chars.next().and_then(Keyword::from_rune) {
            let rest = chars.as_str();
            if is_identifier(rest) {
                d = d.note(format!(
                    "it starts with the keyword {} (`{}`): put a space after the keyword to \
                     write `{} {rest}`",
                    kw.rune(),
                    kw.alias(),
                    kw.rune()
                ));
            }
        }
        if self.type_names.contains_key(name) || self.session.types.contains_key(name) {
            d = d.note("this name is a type, and a value is needed here");
        }
        Box::new(d)
    }

    // ----- agreement -----

    fn mismatch(&self, span: Span, want: &Type, found: &Type) -> Diagnostic {
        let (w, f) = (self.text(want), self.text(found));
        let mut d = Diagnostic::error(
            Code::E2003,
            format!("mismatched types: expected `{w}`, found `{f}`"),
            span,
        )
        .label(span, format!("this has type `{f}`"));
        match (self.uni.head(want), self.uni.head(found)) {
            (Type::Path, Type::Str) => {
                d = d.note("`\\to_path` makes a path of a text, and can refuse it");
            }
            (Type::Float, Type::Int) => d = d.note("`\\to_float` converts an `Int`"),
            (Type::Int, Type::Float) => d = d.note("`\\to_int` converts a `Float`"),
            (Type::Str, other) if other != Type::Str => {
                d = d.note("`\\str` gives the text of any value");
            }
            _ => {}
        }
        d
    }

    fn agree(&mut self, span: Span, want: &Type, found: &Type) -> R<()> {
        match self.uni.unify(want, found) {
            Ok(()) => Ok(()),
            Err(Clash::Mismatch) => Err(Box::new(self.mismatch(span, want, found))),
            Err(Clash::Infinite) => Err(Box::new(
                self.mismatch(span, want, found)
                    .note("the type would contain itself"),
            )),
        }
    }

    fn expect(&mut self, e: &Expr, want: &Type) -> R<Ex> {
        let (ex, ty) = self.expr(e, Some(want))?;
        self.agree(ex.span, want, &ty)?;
        Ok(ex)
    }

    // ----- expressions -----

    fn expr(&mut self, e: &Expr, want: Option<&Type>) -> R<(Ex, Type)> {
        let span = self.chunk.span(e.id);
        let (kind, ty) = match &e.kind {
            ExprKind::Unit => (Ek::Unit, Type::Unit),
            ExprKind::Bool(b) => (Ek::Bool(*b), Type::Bool),
            ExprKind::Int(n) => (Ek::Int(*n), Type::Int),
            ExprKind::Float(x) => (Ek::Float(*x), Type::Float),
            ExprKind::Str(s) => self.string(s, want, span)?,
            ExprKind::List(items) => self.list(items, want, span)?,
            ExprKind::Map(entries) => self.map(entries, want, span)?,
            ExprKind::Ident(name) => self.ident(name, want, span)?,
            ExprKind::Unary { op, operand } => self.unary(*op, operand, want)?,
            ExprKind::Binary { op, lhs, rhs } => self.binary(*op, lhs, rhs, want, span)?,
            ExprKind::Call { callee, args } => self.call(callee, args, want, span)?,
            ExprKind::Field { recv, name } => {
                let (value, ty) = self.expr(recv, None)?;
                let (index, field) = self.field_of(&ty, name, value.span)?;
                (Ek::Field(Box::new(value), index), field)
            }
            ExprKind::Index { recv, index } => self.index(recv, index, span)?,
            ExprKind::Closure(def) => self.closure(def, want, span)?,
            ExprKind::Ascribe { expr, ty } => {
                let ty = self.sound_type(ty)?;
                let inner = self.expect(expr, &ty)?;
                return Ok((Ex { span, ..inner }, ty));
            }
            ExprKind::If(e) => self.if_expr(e, want)?,
            ExprKind::Match(e) => self.match_expr(e, want, span)?,
            ExprKind::Loop(e) => self.loop_expr(e)?,
            ExprKind::Block(b) => {
                let (ex, ty) = self.block(b, want)?;
                (ex.kind, ty)
            }
            ExprKind::Return(value) => self.return_expr(value.as_deref(), span)?,
            ExprKind::Break | ExprKind::Continue => {
                let kw = match e.kind {
                    ExprKind::Break => Keyword::Break,
                    _ => Keyword::Continue,
                };
                if self.ctx()?.loops == 0 {
                    return Err(error(
                        Code::E2011,
                        format!("`{}` ({}) outside a loop", kw.alias(), kw.rune()),
                        span,
                    ));
                }
                let kind = match kw {
                    Keyword::Break => Ek::Break,
                    _ => Ek::Continue,
                };
                (kind, Type::Never)
            }
        };
        Ok((Ex { span, kind }, ty))
    }

    fn string(&mut self, s: &str, want: Option<&Type>, span: Span) -> R<(Ek, Type)> {
        if want.map(|w| self.uni.head(w)) != Some(Type::Path) {
            return Ok((Ek::Str(Rc::from(s)), Type::Str));
        }
        if s.is_empty() || s.chars().any(char::is_control) {
            return Err(error(
                Code::E2017,
                if s.is_empty() {
                    "a path cannot be empty"
                } else {
                    "a path cannot hold a control character"
                },
                span,
            ));
        }
        Ok((Ek::Path(Rc::from(s)), Type::Path))
    }

    fn list(&mut self, items: &[Expr], want: Option<&Type>, span: Span) -> R<(Ek, Type)> {
        let elem = match want.map(|w| self.uni.head(w)) {
            Some(Type::List(t)) => (*t).clone(),
            _ => self.fresh(span),
        };
        let items = items
            .iter()
            .map(|e| self.expect(e, &elem))
            .collect::<R<Vec<Ex>>>()?;
        Ok((Ek::List(items), Type::List(Rc::new(elem))))
    }

    fn map(&mut self, entries: &[MapEntry], want: Option<&Type>, span: Span) -> R<(Ek, Type)> {
        let (key, value) = match want.map(|w| self.uni.head(w)) {
            Some(Type::Map(k, v)) => ((*k).clone(), (*v).clone()),
            _ => (self.fresh(span), self.fresh(span)),
        };
        let mut out = Vec::new();
        for entry in entries {
            let k = self.expect(&entry.key, &key)?;
            out.push((k, self.expect(&entry.value, &value)?));
        }
        self.duty(Duty::Key, &key, span);
        Ok((Ek::Map(out), Type::Map(Rc::new(key), Rc::new(value))))
    }

    fn ident(&mut self, name: &Ident, want: Option<&Type>, span: Span) -> R<(Ek, Type)> {
        match self.named(name)? {
            Named::Var { origin, ty, .. } => Ok((origin.ek(), ty)),
            Named::Fn(id) => {
                let ty = self
                    .session
                    .fns
                    .get(id as usize)
                    .map_or(Type::Never, |f| f.ty.clone());
                Ok((Ek::Func(id), ty))
            }
            Named::Ctor(id, v) => {
                let (params, ty) = self.constructor(id, v, span);
                let arity = small(params.len());
                let ty = if v.is_some() && params.is_empty() {
                    ty
                } else {
                    Type::Fn(params.into(), Rc::new(ty))
                };
                Ok((Ek::Ctor(id, v, arity), ty))
            }
            Named::Builtin(b) => self.builtin_value(b, want, span),
        }
    }

    /// The parameters and the type of a constructor, with new variables for the letters
    /// of `Option` and `Result`.
    fn constructor(&mut self, id: DefId, v: Option<u32>, span: Span) -> (Vec<Type>, Type) {
        let shape = self.session.defs.get(id as usize).map(|d| d.shape.clone());
        let params: Vec<Type> = match (shape, v) {
            (Some(Shape::Struct(fields)), None) => fields.into_iter().map(|(_, t)| t).collect(),
            (Some(Shape::Enum(variants)), Some(v)) => variants
                .into_iter()
                .nth(v as usize)
                .map(|(_, p)| p)
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        match id {
            OPTION => {
                let letters = [self.fresh(span)];
                let ty = Type::Option(Rc::new(letters[0].clone()));
                (params.iter().map(|p| with(p, &letters)).collect(), ty)
            }
            RESULT => {
                let letters = [self.fresh(span), self.fresh(span)];
                let [t, e] = letters.clone();
                let ty = Type::Result(Rc::new(t), Rc::new(e));
                (params.iter().map(|p| with(p, &letters)).collect(), ty)
            }
            _ => (params, Type::User(id)),
        }
    }

    fn unary(&mut self, op: UnOp, operand: &Expr, want: Option<&Type>) -> R<(Ek, Type)> {
        match op {
            UnOp::Not => {
                let ex = self.expect(operand, &Type::Bool)?;
                Ok((Ek::Not(Box::new(ex)), Type::Bool))
            }
            UnOp::Neg => {
                let (ex, ty) = self.expr(operand, want)?;
                match self.uni.head(&ty) {
                    ty @ (Type::Int | Type::Float | Type::Never) => Ok((Ek::Neg(Box::new(ex)), ty)),
                    Type::Var(_) => Err(cannot_infer(ex.span)),
                    other => Err(error(
                        Code::E2003,
                        format!(
                            "mismatched types: `-` needs an `Int` or a `Float`, found `{}`",
                            self.text(&other)
                        ),
                        ex.span,
                    )),
                }
            }
        }
    }

    fn binary(
        &mut self,
        op: BinOp,
        lhs: &Expr,
        rhs: &Expr,
        want: Option<&Type>,
        span: Span,
    ) -> R<(Ek, Type)> {
        if matches!(op, BinOp::And | BinOp::Or) {
            let l = self.expect(lhs, &Type::Bool)?;
            let r = self.expect(rhs, &Type::Bool)?;
            return Ok((Ek::Bin(op, Box::new((l, r))), Type::Bool));
        }
        let compares = op.binding_power() == erilaz_syntax::ast::bp::CMP;
        // The operands have the type of the result, except in a comparison. A literal
        // operand of `+` is a text even where a path is expected: paths do not add up.
        let hint = want
            .filter(|w| !compares && !matches!(self.uni.head(w), Type::Path))
            .cloned();
        let (l, left) = self.expr(lhs, hint.as_ref())?;
        let (r, right) = self.expr(rhs, Some(&left))?;
        self.agree(r.span, &left, &right)?;
        let ty = match self.uni.head(&left) {
            Type::Never => self.uni.head(&right),
            ty => ty,
        };
        let result = match op {
            BinOp::Eq | BinOp::Ne => {
                self.duty(Duty::Equality, &ty, span);
                Type::Bool
            }
            BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                self.duty(Duty::Order, &ty, span);
                Type::Bool
            }
            _ => {
                let fits = match &ty {
                    Type::Int | Type::Float | Type::Never => true,
                    Type::Str | Type::Bytes | Type::List(_) => op == BinOp::Add,
                    Type::Var(_) => return Err(cannot_infer(l.span)),
                    _ => false,
                };
                if !fits {
                    return Err(error(
                        Code::E2003,
                        format!(
                            "mismatched types: `{}` does not work on `{}`",
                            op.text(),
                            self.text(&ty)
                        ),
                        span,
                    ));
                }
                ty
            }
        };
        Ok((Ek::Bin(op, Box::new((l, r))), result))
    }

    fn field_of(&mut self, ty: &Type, name: &Ident, recv: Span) -> R<(u32, Type)> {
        let span = self.chunk.span(name.id);
        match self.uni.head(ty) {
            Type::Var(_) => return Err(cannot_infer(recv)),
            Type::Never => return Ok((0, Type::Never)),
            Type::User(id) => {
                if let Some(found) = self.find_field(id, &name.name) {
                    return Ok(found);
                }
            }
            _ => {}
        }
        let mut d = Diagnostic::error(
            Code::E2001,
            format!(
                "a value of type `{}` has no field {}",
                self.text(ty),
                ident_both(&name.name)
            ),
            span,
        );
        if self.named(name).is_ok() {
            d = d.note("there is a function of that name: call it with `(…)`");
        }
        Err(Box::new(d))
    }

    fn find_field(&self, id: DefId, name: &str) -> Option<(u32, Type)> {
        let Shape::Struct(fields) = &self.session.defs.get(id as usize)?.shape else {
            return None;
        };
        let index = fields.iter().position(|(n, _)| &**n == name)?;
        fields.get(index).map(|(_, t)| (small(index), t.clone()))
    }

    fn index(&mut self, recv: &Expr, index: &Expr, _span: Span) -> R<(Ek, Type)> {
        let (value, ty) = self.expr(recv, None)?;
        let (index, ty) = match self.uni.head(&ty) {
            Type::List(t) => (self.expect(index, &Type::Int)?, (*t).clone()),
            Type::Bytes => (self.expect(index, &Type::Int)?, Type::Int),
            Type::Map(k, v) => (self.expect(index, &k)?, (*v).clone()),
            Type::Never => (self.expr(index, None)?.0, Type::Never),
            Type::Var(_) => return Err(cannot_infer(value.span)),
            other => {
                let mut d = Diagnostic::error(
                    Code::E2003,
                    format!(
                        "mismatched types: `{}` cannot be indexed",
                        self.text(&other)
                    ),
                    value.span,
                );
                if other == Type::Str {
                    d = d.note("`\\glyphs` gives the code points of a text as a list");
                }
                return Err(Box::new(d));
            }
        };
        Ok((Ek::Index(Box::new((value, index))), ty))
    }

    // ----- calls -----

    fn call(
        &mut self,
        callee: &Expr,
        args: &[Expr],
        want: Option<&Type>,
        span: Span,
    ) -> R<(Ek, Type)> {
        let raw = args.iter().map(Arg::Raw);
        match &callee.kind {
            ExprKind::Ident(name) => {
                let named = self.named(name)?;
                self.apply(named, name, raw.collect(), want, span)
            }
            ExprKind::Field { recv, name } => {
                let literal = matches!(recv.kind, ExprKind::Str(_));
                let (value, ty) = self.expr(recv, None)?;
                if let Type::User(id) = self.uni.head(&ty)
                    && let Some((index, field)) = self.find_field(id, &name.name)
                {
                    let f = Ex {
                        span: self.chunk.span(callee.id),
                        kind: Ek::Field(Box::new(value), index),
                    };
                    return self.call_value(f, &field, raw.collect(), want, span);
                }
                let named = self.named(name)?;
                let changes =
                    matches!(named, Named::Builtin(b) if b.grant() == Grant::Mutates) || literal;
                let mut all = vec![if changes {
                    Arg::Raw(recv)
                } else {
                    Arg::Done(value, ty)
                }];
                all.extend(raw);
                self.apply(named, name, all, want, span)
            }
            _ => {
                let (f, ty) = self.expr(callee, None)?;
                self.call_value(f, &ty, raw.collect(), want, span)
            }
        }
    }

    fn call_value(
        &mut self,
        f: Ex,
        ty: &Type,
        args: Vec<Arg<'_>>,
        want: Option<&Type>,
        span: Span,
    ) -> R<(Ek, Type)> {
        match self.uni.head(ty) {
            Type::Fn(params, ret) => {
                self.hint(want, &ret);
                let args = self.arguments(&params, args, None, span)?;
                Ok((Ek::Call(Box::new(f), args), (*ret).clone()))
            }
            Type::Var(_) => Err(cannot_infer(f.span)),
            Type::Never => {
                let mut out = Vec::new();
                for a in args {
                    out.push(match a {
                        Arg::Raw(e) => self.expr(e, None)?.0,
                        Arg::Done(ex, _) => ex,
                    });
                }
                Ok((Ek::Call(Box::new(f), out), Type::Never))
            }
            other => Err(error(
                Code::E2003,
                format!(
                    "mismatched types: `{}` is not a function and cannot be called",
                    self.text(&other)
                ),
                f.span,
            )),
        }
    }

    /// Let the context decide what it can of a result before the arguments are checked.
    /// When the two do not agree, the caller reports it with the whole expression.
    fn hint(&mut self, want: Option<&Type>, ret: &Type) {
        if let Some(w) = want {
            let _ = self.uni.unify(w, ret);
        }
    }

    /// Check arguments against parameters. A closure is checked after the others, since
    /// what they decide gives its parameters their types.
    fn arguments(
        &mut self,
        params: &[Type],
        args: Vec<Arg<'_>>,
        name: Option<&str>,
        span: Span,
    ) -> R<Vec<Ex>> {
        if params.len() != args.len() {
            return Err(wrong_count(name, &[params.len()], args.len(), span));
        }
        let mut out: Vec<Option<Ex>> = Vec::new();
        let mut later = Vec::new();
        for (i, (arg, param)) in args.into_iter().zip(params).enumerate() {
            out.push(match arg {
                Arg::Done(ex, ty) => {
                    self.agree(ex.span, param, &ty)?;
                    Some(ex)
                }
                Arg::Raw(e) if matches!(e.kind, ExprKind::Closure(_)) => {
                    later.push((i, e, param));
                    None
                }
                Arg::Raw(e) => Some(self.expect(e, param)?),
            });
        }
        for (i, e, param) in later {
            let ex = self.expect(e, param)?;
            if let Some(slot) = out.get_mut(i) {
                *slot = Some(ex);
            }
        }
        Ok(out.into_iter().flatten().collect())
    }

    fn apply(
        &mut self,
        named: Named,
        name: &Ident,
        args: Vec<Arg<'_>>,
        want: Option<&Type>,
        span: Span,
    ) -> R<(Ek, Type)> {
        let at = self.chunk.span(name.id);
        match named {
            Named::Var { origin, ty, .. } => {
                let f = Ex {
                    span: at,
                    kind: origin.ek(),
                };
                self.call_value(f, &ty, args, want, span)
            }
            Named::Fn(id) => {
                let Some(sig) = self.session.fns.get(id as usize).cloned() else {
                    return Err(Box::new(Diagnostic::internal(
                        "a function has no signature",
                    )));
                };
                let args = self.arguments(&sig.params, args, Some(&name.name), span)?;
                Ok((Ek::CallFn(id, args), sig.ret))
            }
            Named::Ctor(id, v) => {
                let (params, ty) = self.constructor(id, v, at);
                if v.is_some() && params.is_empty() {
                    return Err(Box::new(
                        Diagnostic::error(
                            Code::E2007,
                            format!("the variant {} holds nothing", ident_both(&name.name)),
                            span,
                        )
                        .note("write it without parentheses"),
                    ));
                }
                self.hint(want, &ty);
                let args = self.arguments(&params, args, Some(&name.name), span)?;
                Ok((Ek::Make(id, v, args), ty))
            }
            Named::Builtin(b) => self.builtin(b, args, want, span, at),
        }
    }

    fn builtin(
        &mut self,
        b: Builtin,
        args: Vec<Arg<'_>>,
        want: Option<&Type>,
        span: Span,
        at: Span,
    ) -> R<(Ek, Type)> {
        let name = b.name();
        let all = self.session.library.signatures(b);
        let ways: Vec<&Signature> = all
            .iter()
            .filter(|s| s.params.len() == args.len())
            .collect();
        if ways.is_empty() {
            let mut counts: Vec<usize> = all.iter().map(|s| s.params.len()).collect();
            counts.dedup();
            return Err(wrong_count(Some(&name), &counts, args.len(), span));
        }
        let mut args = args.into_iter();
        let mut rest: Vec<Arg<'_>> = Vec::new();
        let mut place = None;
        // The first argument decides which signature is meant, when there are several.
        let first = match args.next() {
            None => None,
            Some(Arg::Raw(e)) if b.grant() == Grant::Mutates => {
                let (p, ty) = self.place(e, "change")?;
                let at = p.span;
                place = Some(p);
                Some((None, ty, at))
            }
            Some(Arg::Raw(e)) if ways.len() > 1 => {
                let (ex, ty) = self.expr(e, None)?;
                let at = ex.span;
                Some((Some(ex), ty, at))
            }
            Some(Arg::Done(ex, ty)) => {
                let at = ex.span;
                Some((Some(ex), ty, at))
            }
            Some(raw) => {
                rest.push(raw);
                None
            }
        };
        rest.extend(args);
        let way = match (&first, ways.as_slice()) {
            (_, [only]) => *only,
            (None, _) => return Err(cannot_infer(span)),
            (Some((_, ty, at)), _) => {
                let head = self.uni.head(ty);
                if matches!(head, Type::Var(_)) {
                    return Err(cannot_infer(*at));
                }
                let found = ways
                    .iter()
                    .find(|s| s.params.first().is_some_and(|p| same_head(p, &head)));
                match found {
                    Some(way) => *way,
                    None => {
                        let takes: Vec<String> = ways
                            .iter()
                            .filter_map(|s| s.params.first())
                            .map(|p| format!("`{}`", self.text(p)))
                            .collect();
                        return Err(Box::new(
                            Diagnostic::error(
                                Code::E2003,
                                format!(
                                    "mismatched types: {} does not take a `{}` here",
                                    ident_both(&name),
                                    self.text(&head)
                                ),
                                *at,
                            )
                            .note(format!("it takes {}", takes.join(" or "))),
                        ));
                    }
                }
            }
        };
        let (params, ret, letters) = self.instantiate(way, at);
        self.hint(want, &ret);
        let mut out = Vec::new();
        let mut params = params.as_slice();
        if let Some((ex, ty, at)) = first
            && let Some((param, others)) = params.split_first()
        {
            self.agree(at, param, &ty)?;
            out.extend(ex);
            params = others;
        }
        out.extend(self.arguments(params, rest, Some(&name), span)?);
        let ty = self.builtin_duties(b, &letters, way, at);
        let arg = match out.first().map(|a| &a.kind) {
            Some(Ek::Path(s) | Ek::Str(s)) => GrantArg::Literal(Rc::clone(s)),
            _ => GrantArg::Computed,
        };
        self.note_grant(b, at, arg);
        let kind = match place {
            Some(place) => Ek::CallMut(b, Box::new(place), out),
            None => Ek::CallBuiltin(b, out, ty),
        };
        Ok((kind, ret))
    }

    fn note_grant(&mut self, builtin: Builtin, span: Span, arg: GrantArg) {
        let grant = builtin.grant();
        if matches!(grant, Grant::Read | Grant::Write | Grant::Env) {
            self.grants.push(GrantUse {
                grant,
                builtin,
                span,
                arg,
            });
        }
    }

    /// A signature with new variables for its letters.
    fn instantiate(&mut self, way: &Signature, span: Span) -> (Vec<Type>, Type, Vec<Type>) {
        let mut most = 0u32;
        for t in way.params.iter().chain([&way.ret]) {
            count_letters(t, &mut most);
        }
        let letters: Vec<Type> = (0..most).map(|_| self.fresh(span)).collect();
        (
            way.params.iter().map(|p| with(p, &letters)).collect(),
            with(&way.ret, &letters),
            letters,
        )
    }

    /// What a built-in asks of its types, and the type it needs at run time.
    fn builtin_duties(
        &mut self,
        b: Builtin,
        letters: &[Type],
        way: &Signature,
        at: Span,
    ) -> Option<TypeRef> {
        let a = letters.first()?;
        match b {
            Builtin::Has if matches!(way.params.first(), Some(Type::List(_))) => {
                self.duty(Duty::Equality, a, at);
            }
            Builtin::Sort => self.duty(Duty::Order, a, at),
            Builtin::ToJson => self.duty(Duty::Json, a, at),
            Builtin::Dekode => {
                self.duty(Duty::Json, a, at);
                return Some(self.type_ref(a));
            }
            Builtin::TypeName => return Some(self.type_ref(a)),
            _ => {}
        }
        None
    }

    /// A built-in that is named and not called.
    fn builtin_value(&mut self, b: Builtin, want: Option<&Type>, span: Span) -> R<(Ek, Type)> {
        if b.grant() == Grant::Mutates {
            return Err(error(
                Code::E2010,
                format!(
                    "{} changes its first argument, so it can only be called, not passed on",
                    ident_both(&b.name())
                ),
                span,
            ));
        }
        let all = self.session.library.signatures(b);
        let known = match want.map(|w| self.uni.head(w)) {
            Some(Type::Fn(params, ret)) => Some((params, ret)),
            _ => None,
        };
        let way = match (all.as_slice(), &known) {
            ([only], _) => only,
            (ways, Some((params, _))) => {
                let head = params.first().map(|p| self.uni.head(p));
                if matches!(head, Some(Type::Var(_))) {
                    return Err(cannot_infer(span));
                }
                let fits = |s: &&Signature| {
                    s.params.len() == params.len()
                        && match (s.params.first(), &head) {
                            (Some(p), Some(h)) => same_head(p, h),
                            _ => true,
                        }
                };
                match ways.iter().find(fits).or_else(|| ways.first()) {
                    Some(way) => way,
                    None => return Err(cannot_infer(span)),
                }
            }
            _ => {
                return Err(cannot_infer(span).note_box(
                    "this built-in works on several types: write a closure that calls it",
                ));
            }
        };
        let (params, ret, letters) = self.instantiate(way, span);
        let ty = Type::Fn(params.into(), Rc::new(ret));
        self.hint(want, &ty);
        let needed = self.builtin_duties(b, &letters, way, span);
        self.note_grant(b, span, GrantArg::NotCalled);
        Ok((Ek::Builtin(b, needed), ty))
    }

    fn closure(&mut self, def: &ClosureDef, want: Option<&Type>, span: Span) -> R<(Ek, Type)> {
        let known = match want.map(|w| self.uni.head(w)) {
            Some(Type::Fn(params, ret)) if params.len() == def.params.len() => Some((params, ret)),
            _ => None,
        };
        let mut params = Vec::new();
        for (i, p) in def.params.iter().enumerate() {
            let given = known.as_ref().and_then(|(ps, _)| ps.get(i)).cloned();
            params.push(match (&p.ty, given) {
                (Some(written), _) => self.sound_type(written)?,
                (None, Some(ty)) => ty,
                (None, None) => {
                    return Err(cannot_infer(self.chunk.span(p.name.id)).note_box(format!(
                        "give the parameter a type: `{}: \\int`",
                        erilaz_core::runes::ident_text(&p.name.name, Style::Ascii)
                    )));
                }
            });
        }
        let ret = match (&def.ret, &known) {
            (Some(written), _) => self.sound_type(written)?,
            (None, Some((_, ret))) => (**ret).clone(),
            (None, None) => self.uni.fresh(),
        };
        let mut names = HashMap::new();
        self.ctxs
            .push(Ctx::new(CtxKind::Closure, Some(ret.clone())));
        for (p, ty) in def.params.iter().zip(&params) {
            self.claim_in(&p.name, "parameter", &mut names);
            self.declare(&p.name.name, ty.clone(), false);
        }
        let body = match &def.body {
            Body::Block(b) => self.block(b, Some(&ret)),
            Body::Expr(e) => self.expr(e, Some(&ret)),
        };
        let ctx = self.ctxs.pop();
        let (body, ty) = body?;
        self.agree(body.span, &ret, &ty)?;
        // Nothing decided the result: every way through the body ends elsewhere.
        let ret = match self.uni.head(&ret) {
            Type::Var(_) if self.uni.head(&ty) == Type::Never => Type::Never,
            _ => ret,
        };
        let (slots, captures) = ctx.map_or((0, Vec::new()), |c| (c.slots, c.captures));
        let lambda = Lambda {
            params: small(params.len()),
            slots,
            captures: captures
                .into_iter()
                .map(|(origin, _)| Ex {
                    span,
                    kind: origin.ek(),
                })
                .collect(),
            body,
        };
        Ok((
            Ek::Closure(Rc::new(lambda)),
            Type::Fn(params.into(), Rc::new(ret)),
        ))
    }

    // ----- control -----

    fn block(&mut self, b: &Block, want: Option<&Type>) -> R<(Ex, Type)> {
        let span = self.chunk.span(b.id);
        let scope = self.open();
        let mut stmts = Vec::new();
        let mut last = Type::Unit;
        for s in &b.stmts {
            if let Some((st, ty)) = self.stmt(s, false) {
                last = ty;
                stmts.push(st);
            }
        }
        let tail = match &b.tail {
            Some(e) => match self.expr(e, want) {
                Ok((ex, ty)) => Some((ex, ty)),
                Err(d) => {
                    self.close(scope);
                    return Err(d);
                }
            },
            None => None,
        };
        let slots = self.close(scope);
        let (tail, ty) = match tail {
            Some((ex, ty)) => (Some(Box::new(ex)), ty),
            None if last == Type::Never => (None, Type::Never),
            None => (None, Type::Unit),
        };
        let kind = Ek::Block(stmts, tail, slots);
        Ok((Ex { span, kind }, ty))
    }

    fn if_expr(&mut self, e: &IfExpr, want: Option<&Type>) -> R<(Ek, Type)> {
        let cond = self.expect(&e.cond, &Type::Bool)?;
        let Some(els) = &e.els else {
            let (then, ty) = self.block(&e.then, Some(&Type::Unit))?;
            if self.uni.unify(&Type::Unit, &ty).is_err() {
                let d = self
                    .mismatch(then.span, &Type::Unit, &ty)
                    .note("without `ehwaz` there is no value when the condition is false");
                return Err(Box::new(d));
            }
            return Ok((Ek::If(Box::new((cond, then, None))), Type::Unit));
        };
        let (then, a) = self.block(&e.then, want)?;
        let hint = match self.uni.head(&a) {
            Type::Never => want.cloned(),
            _ => Some(a.clone()),
        };
        let (other, b) = self.expr(els, hint.as_ref())?;
        self.agree(other.span, &a, &b)?;
        let ty = match self.uni.head(&a) {
            Type::Never => b,
            _ => a,
        };
        Ok((Ek::If(Box::new((cond, then, Some(other)))), ty))
    }

    fn match_expr(&mut self, e: &MatchExpr, want: Option<&Type>, span: Span) -> R<(Ek, Type)> {
        let (value, ty) = self.expr(&e.scrutinee, None)?;
        let low = self.open().1;
        let mut high = low;
        let mut arms = Vec::new();
        let mut result: Option<Type> = None;
        for arm in &e.arms {
            let scope = self.open();
            let mut names = HashMap::new();
            let pat = self.pattern(&arm.pat, &ty, &mut names);
            let done = pat.and_then(|pat| {
                let hint = result.clone().or_else(|| want.cloned());
                let (body, found) = self.expr(&arm.body, hint.as_ref())?;
                if let Some(result) = &result {
                    self.agree(body.span, result, &found)?;
                }
                if result.is_none() && self.uni.head(&found) != Type::Never {
                    result = Some(found);
                }
                Ok((pat, body))
            });
            high = high.max(self.close(scope).1);
            arms.push(done?);
        }
        self.covers(e, &arms, &ty, value.span, span)?;
        let kind = Ek::Match(Box::new(value), arms, (low, high));
        Ok((kind, result.unwrap_or(Type::Never)))
    }

    /// Every arm can be reached, and every value has an arm.
    fn covers(
        &mut self,
        e: &MatchExpr,
        arms: &[(Pattern, Ex)],
        ty: &Type,
        scrutinee: Span,
        span: Span,
    ) -> R<()> {
        let ty = self.uni.resolve(ty);
        let mut proof = Proof::new(&self.session.defs);
        let too_complex = |_: TooComplex| {
            error(Code::E2016, "this match is too complex to check", span)
                .note_box("add a `_` arm, or split the match")
        };
        let mut above: Vec<&Pattern> = Vec::new();
        for ((pat, _), arm) in arms.iter().zip(&e.arms) {
            if proof
                .witness(&above, pat, &ty)
                .map_err(too_complex)?
                .is_none()
            {
                return Err(error(
                    Code::E2009,
                    "this arm is never reached: the arms above it match every value it matches",
                    self.chunk.span(arm.pat.id),
                ));
            }
            above.push(pat);
        }
        let mut missing: Vec<Pattern> = Vec::new();
        let mut more = false;
        loop {
            let rows: Vec<&Pattern> = above.iter().copied().chain(&missing).collect();
            let found = proof
                .witness(&rows, &Pattern::Wild, &ty)
                .map_err(too_complex)?;
            match found {
                None => break,
                Some(_) if missing.len() >= MISSING_SHOWN => {
                    more = true;
                    break;
                }
                Some(p) => {
                    let all = matches!(p, Pattern::Wild);
                    missing.push(p);
                    if all {
                        break;
                    }
                }
            }
        }
        if missing.is_empty() {
            return Ok(());
        }
        let list: Vec<String> = missing
            .iter()
            .map(|p| format!("`{}`", pattern_text(p, &ty, &self.session.defs)))
            .collect();
        Err(Box::new(
            Diagnostic::error(
                Code::E2008,
                format!(
                    "this match does not cover {}{}",
                    list.join(", "),
                    if more { ", and more" } else { "" }
                ),
                scrutinee,
            )
            .label(scrutinee, format!("a value of type `{}`", self.text(&ty))),
        ))
    }

    fn pattern(&mut self, p: &Pat, ty: &Type, names: &mut HashMap<Rc<str>, Span>) -> R<Pattern> {
        let span = self.chunk.span(p.id);
        match &p.kind {
            PatKind::Wild => Ok(Pattern::Wild),
            PatKind::Lit(lit) => {
                let (pat, found) = match lit {
                    Lit::Unit => (Pattern::Unit, Type::Unit),
                    Lit::Bool(b) => (Pattern::Bool(*b), Type::Bool),
                    Lit::Int(n) => (Pattern::Int(*n), Type::Int),
                    Lit::Float(x) => (Pattern::Float(*x), Type::Float),
                    Lit::Str(s) => (Pattern::Str(Rc::from(&**s)), Type::Str),
                };
                self.agree(span, ty, &found)?;
                Ok(pat)
            }
            PatKind::Bind(name) => {
                if let Some(TopName::Variant(id, v)) = self.pattern_name(&name.name) {
                    let (params, found) = self.constructor(id, Some(v), span);
                    self.agree(span, ty, &found)?;
                    if !params.is_empty() {
                        return Err(wrong_count(Some(&name.name), &[params.len()], 0, span));
                    }
                    return Ok(Pattern::Variant(v, Vec::new()));
                }
                let before = self.diags.len();
                self.claim_in(name, "name", names);
                if self.diags.len() > before
                    && let Some(d) = self.diags.pop()
                {
                    return Err(Box::new(d));
                }
                Ok(Pattern::Bind(self.declare(&name.name, ty.clone(), false)))
            }
            PatKind::Ctor { name, args } => {
                let (id, v) = match self.pattern_name(&name.name) {
                    Some(TopName::Variant(id, v)) => (id, Some(v)),
                    Some(TopName::Struct(id)) => (id, None),
                    Some(_) => {
                        return Err(error(
                            Code::E2003,
                            format!(
                                "{} is not a struct or a variant, so it cannot stand in a pattern",
                                ident_both(&name.name)
                            ),
                            self.chunk.span(name.id),
                        ));
                    }
                    None => return Err(self.unknown(&name.name, self.chunk.span(name.id))),
                };
                let (params, found) = self.constructor(id, v, span);
                self.agree(span, ty, &found)?;
                if params.len() != args.len() {
                    return Err(wrong_count(
                        Some(&name.name),
                        &[params.len()],
                        args.len(),
                        span,
                    ));
                }
                let args = args
                    .iter()
                    .zip(&params)
                    .map(|(p, t)| self.pattern(p, t, names))
                    .collect::<R<Vec<Pattern>>>()?;
                Ok(match v {
                    Some(v) => Pattern::Variant(v, args),
                    None => Pattern::Struct(args),
                })
            }
        }
    }

    fn pattern_name(&self, name: &str) -> Option<TopName> {
        if self.items.get(name).is_some_and(|at| *at > self.at)
            && let Some((d, v)) = prelude_variant(name)
        {
            return Some(TopName::Variant(d, v));
        }
        self.session.values.get(name).copied()
    }

    fn loop_expr(&mut self, e: &LoopExpr) -> R<(Ek, Type)> {
        let scope = self.open();
        let kind = match &e.kind {
            LoopKind::Forever => Ek::Forever(Box::new(self.loop_body(&e.body)?)),
            LoopKind::While(cond) => {
                let cond = self.expect(cond, &Type::Bool)?;
                Ek::While(Box::new((cond, self.loop_body(&e.body)?)))
            }
            LoopKind::ForEach { var, iter } => {
                let (iter, ty) = self.expr(iter, None)?;
                let elem = match self.uni.head(&ty) {
                    Type::List(t) => (*t).clone(),
                    Type::Str => Type::Str,
                    Type::Bytes => Type::Int,
                    Type::Map(k, _) => (*k).clone(),
                    Type::Never => Type::Never,
                    Type::Var(_) => return Err(cannot_infer(iter.span)),
                    other => {
                        return Err(error(
                            Code::E2003,
                            format!(
                                "mismatched types: a loop cannot go through a `{}`",
                                self.text(&other)
                            ),
                            iter.span,
                        )
                        .note_box("it goes through a list, a map, a text or a byte string"));
                    }
                };
                let slot = match var {
                    BindTarget::Wild(_) => None,
                    BindTarget::Name(name) => Some(self.declare(&name.name, elem, false)),
                };
                let body = self.loop_body(&e.body)?;
                Ek::Each(slot, Box::new((iter, body)))
            }
        };
        self.close(scope);
        Ok((kind, Type::Unit))
    }

    fn loop_body(&mut self, b: &Block) -> R<Ex> {
        let ctx = self.ctx()?;
        ctx.loops = ctx.loops.saturating_add(1);
        let body = self.block(b, None);
        let ctx = self.ctx()?;
        ctx.loops = ctx.loops.saturating_sub(1);
        Ok(body?.0)
    }

    fn return_expr(&mut self, value: Option<&Expr>, span: Span) -> R<(Ek, Type)> {
        let Some(ret) = self.ctx()?.ret.clone() else {
            return Err(error(
                Code::E2011,
                format!(
                    "`{}` ({}) outside a function",
                    Keyword::Return.alias(),
                    Keyword::Return.rune()
                ),
                span,
            ));
        };
        let value = match value {
            Some(e) => Some(Box::new(self.expect(e, &ret)?)),
            None => {
                self.agree(span, &ret, &Type::Unit)?;
                None
            }
        };
        Ok((Ek::Return(value), Type::Never))
    }
}

/// Add a note to a boxed diagnostic.
trait NoteBox {
    fn note_box(self, text: impl Into<String>) -> Box<Diagnostic>;
}

impl NoteBox for Box<Diagnostic> {
    fn note_box(self, text: impl Into<String>) -> Box<Diagnostic> {
        Box::new((*self).note(text))
    }
}

fn cannot_infer(span: Span) -> Box<Diagnostic> {
    error(Code::E2006, "cannot infer the type of this", span)
        .note_box("annotate the binding, or ascribe the expression: `(\\none: \\option<\\int>)`")
}

fn wrong_count(name: Option<&str>, want: &[usize], found: usize, span: Span) -> Box<Diagnostic> {
    let takes: Vec<String> = want.iter().map(usize::to_string).collect();
    error(
        Code::E2007,
        format!(
            "{} takes {} argument{}, and {} given",
            name.map_or_else(|| "this function".to_string(), ident_both),
            takes.join(" or "),
            if want == [1] { "" } else { "s" },
            were(found)
        ),
        span,
    )
}

fn prelude_variant(name: &str) -> Option<(DefId, u32)> {
    [
        ("none", OPTION, 0),
        ("some", OPTION, 1),
        ("ok", RESULT, 0),
        ("err", RESULT, 1),
    ]
    .into_iter()
    .find(|(keys, _, _)| keys_to_runes(keys).as_deref() == Some(name))
    .map(|(_, d, v)| (d, v))
}

/// Put types in the place of the letters of a signature.
fn with(ty: &Type, letters: &[Type]) -> Type {
    let rc = |t: &Type| Rc::new(with(t, letters));
    match ty {
        Type::Letter(n) => letters.get(*n as usize).cloned().unwrap_or(Type::Never),
        Type::List(t) => Type::List(rc(t)),
        Type::Option(t) => Type::Option(rc(t)),
        Type::Map(a, b) => Type::Map(rc(a), rc(b)),
        Type::Result(a, b) => Type::Result(rc(a), rc(b)),
        Type::Fn(params, ret) => {
            Type::Fn(params.iter().map(|p| with(p, letters)).collect(), rc(ret))
        }
        other => other.clone(),
    }
}

fn count_letters(ty: &Type, most: &mut u32) {
    match ty {
        Type::Letter(n) => *most = (*most).max(n.saturating_add(1)),
        Type::List(t) | Type::Option(t) => count_letters(t, most),
        Type::Map(a, b) | Type::Result(a, b) => {
            count_letters(a, most);
            count_letters(b, most);
        }
        Type::Fn(params, ret) => {
            params.iter().for_each(|p| count_letters(p, most));
            count_letters(ret, most);
        }
        _ => {}
    }
}

/// Have two types the same outermost constructor?
fn same_head(a: &Type, b: &Type) -> bool {
    matches!(b, Type::Never) || std::mem::discriminant(a) == std::mem::discriminant(b)
}
