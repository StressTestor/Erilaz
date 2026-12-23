//! Declarations: names of structs and enums, written types, and the rules on types that
//! refer to each other.

use std::collections::HashMap;
use std::rc::Rc;

use erilaz_core::limits::MAX_TYPE_DEPTH;
use erilaz_core::runes::{ident_both, keys_to_runes};
use erilaz_core::{Code, Diagnostic};
use erilaz_syntax::ast::{TypeExpr, TypeExprKind};

use crate::check::{Checker, R};
use crate::types::{DefId, Shape, TYPE_NAMES, Type, TypeDef, is_key};

/// How many type arguments a built-in type takes, by its rune name.
pub fn builtin_types() -> HashMap<String, (&'static str, usize)> {
    TYPE_NAMES
        .iter()
        .map(|(prose, keys)| {
            let arity = match *prose {
                "List" | "Option" => 1,
                "Map" | "Result" => 2,
                _ => 0,
            };
            (keys_to_runes(keys).unwrap_or_default(), (*prose, arity))
        })
        .collect()
}

impl Checker<'_> {
    /// The type a written type names.
    pub(crate) fn written(&self, t: &TypeExpr) -> R<Type> {
        let span = self.chunk.span(t.id);
        match &t.kind {
            TypeExprKind::Unit => Ok(Type::Unit),
            TypeExprKind::Fn { params, ret } => Ok(Type::Fn(
                params.iter().map(|p| self.written(p)).collect::<R<_>>()?,
                Rc::new(self.written(ret)?),
            )),
            TypeExprKind::Name { name, args } => {
                let (prose, arity, def) = match self.type_names.get(&*name.name) {
                    Some((prose, arity)) => (*prose, *arity, None),
                    None => match self.session.types.get(&*name.name) {
                        Some(id) => ("", 0, Some(*id)),
                        None => {
                            let mut d = Diagnostic::error(
                                Code::E2004,
                                format!("unknown type {}", ident_both(&name.name)),
                                self.chunk.span(name.id),
                            );
                            if self.session.values.contains_key(&*name.name) {
                                d = d.note("this name is a value, and a type is needed here");
                            }
                            return Err(Box::new(d));
                        }
                    },
                };
                if args.len() != arity {
                    return Err(Box::new(Diagnostic::error(
                        Code::E2005,
                        format!(
                            "{} takes {arity} type argument{}, and {} given",
                            ident_both(&name.name),
                            if arity == 1 { "" } else { "s" },
                            were(args.len()),
                        ),
                        span,
                    )));
                }
                if let Some(id) = def {
                    return Ok(Type::User(id));
                }
                let arg = |i: usize| -> R<Rc<Type>> {
                    match args.get(i) {
                        Some(a) => Ok(Rc::new(self.written(a)?)),
                        None => Ok(Rc::new(Type::Unit)),
                    }
                };
                Ok(match prose {
                    "Int" => Type::Int,
                    "Float" => Type::Float,
                    "Bool" => Type::Bool,
                    "Str" => Type::Str,
                    "Json" => Type::Json,
                    "Bytes" => Type::Bytes,
                    "Path" => Type::Path,
                    "Sealed" => Type::Sealed,
                    "List" => Type::List(arg(0)?),
                    "Option" => Type::Option(arg(0)?),
                    "Result" => Type::Result(arg(0)?, arg(1)?),
                    "Map" => {
                        let key = arg(0)?;
                        if !is_key(&key) {
                            let at = args.first().map_or(span, |a| self.chunk.span(a.id));
                            return Err(self.bad_key(&key, at));
                        }
                        Type::Map(key, arg(1)?)
                    }
                    _ => Type::Unit,
                })
            }
        }
    }

    /// A written type that is not nested too deep.
    pub(crate) fn sound_type(&self, t: &TypeExpr) -> R<Type> {
        let ty = self.written(t)?;
        self.sound(&ty, self.chunk.span(t.id))?;
        Ok(ty)
    }
}

/// `1 was`, `2 were`.
pub fn were(n: usize) -> String {
    match n {
        0 => "none were".to_string(),
        1 => "1 was".to_string(),
        n => format!("{n} were"),
    }
}

/// Why a declared type is not sound.
pub enum Unsound {
    /// It holds itself through fields and payloads alone.
    Cycle(DefId),
    /// It is nested deeper than the limit.
    Deep(DefId),
}

/// Look at the declared types from `first` on: none may hold itself through struct fields
/// and enum payloads alone, and the nesting through fields is limited. The walk stops at
/// the limit, so its own recursion is bounded by it.
pub fn soundness(defs: &[TypeDef], first: usize) -> Vec<Unsound> {
    #[derive(Clone, Copy, PartialEq)]
    enum Mark {
        New,
        Open,
        Done(u32),
    }
    fn arg_depth(ty: &Type, left: u32) -> Option<u32> {
        let left = left.checked_sub(1)?;
        let deepest = match ty {
            Type::List(t) | Type::Option(t) => arg_depth(t, left)?,
            Type::Map(a, b) | Type::Result(a, b) => arg_depth(a, left)?.max(arg_depth(b, left)?),
            Type::Fn(params, ret) => {
                let mut d = arg_depth(ret, left)?;
                for p in params.iter() {
                    d = d.max(arg_depth(p, left)?);
                }
                d
            }
            _ => 0,
        };
        Some(deepest.saturating_add(1))
    }
    fn depth(
        id: DefId,
        level: u32,
        defs: &[TypeDef],
        marks: &mut [Mark],
        out: &mut Vec<Unsound>,
    ) -> u32 {
        match marks.get(id as usize) {
            Some(Mark::Done(d)) => return *d,
            Some(Mark::Open) => {
                out.push(Unsound::Cycle(id));
                return 0;
            }
            _ => {}
        }
        if level > MAX_TYPE_DEPTH {
            out.push(Unsound::Deep(id));
            return 0;
        }
        if let Some(m) = marks.get_mut(id as usize) {
            *m = Mark::Open;
        }
        let parts: Vec<&Type> = match defs.get(id as usize).map(|d| &d.shape) {
            Some(Shape::Struct(fields)) => fields.iter().map(|(_, t)| t).collect(),
            Some(Shape::Enum(variants)) => variants.iter().flat_map(|(_, p)| p).collect(),
            None => vec![],
        };
        let mut deepest = 0;
        for t in parts {
            let d = match t {
                Type::User(inner) => depth(*inner, level.saturating_add(1), defs, marks, out),
                t => arg_depth(t, MAX_TYPE_DEPTH).unwrap_or(MAX_TYPE_DEPTH),
            };
            deepest = deepest.max(d);
        }
        let total = deepest.saturating_add(1);
        if total > MAX_TYPE_DEPTH && out.is_empty() {
            out.push(Unsound::Deep(id));
        }
        if let Some(m) = marks.get_mut(id as usize) {
            *m = Mark::Done(total);
        }
        total
    }
    let mut marks = vec![Mark::New; defs.len()];
    let mut out = Vec::new();
    for id in first..defs.len() {
        depth(
            u32::try_from(id).unwrap_or(u32::MAX),
            1,
            defs,
            &mut marks,
            &mut out,
        );
        if !out.is_empty() {
            break;
        }
    }
    out
}
