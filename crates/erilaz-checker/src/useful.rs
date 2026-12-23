//! Exhaustiveness and reachability of a match, by the usefulness algorithm of Maranget
//! (2007), under a work budget.
//!
//! A row of patterns is useful after others when some value matches it and none of them.
//! An arm that is not useful after the arms above it is unreachable. A wildcard that is
//! useful after every arm shows a value no arm covers.

use std::fmt::Write;
use std::rc::Rc;

use erilaz_core::limits::MAX_MATCH_WORK;
use erilaz_core::runes::{Keyword, ident_text};
use erilaz_core::{Style, escape_for_echo};

use crate::ir::Pattern;
use crate::types::{OPTION, RESULT, Shape, Type, TypeDef};

/// The budget ran out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooComplex;

/// What stands at the head of a pattern that is no wildcard.
#[derive(Clone, Debug, PartialEq)]
enum Head {
    Struct(usize),
    Variant(u32, usize),
    Unit,
    Bool(bool),
    Int(i64),
    Float(u64),
    Str(Rc<str>),
}

impl Head {
    fn arity(&self) -> usize {
        match self {
            Head::Struct(n) | Head::Variant(_, n) => *n,
            _ => 0,
        }
    }
}

const WILD: Pattern = Pattern::Wild;

fn head(p: &Pattern) -> Option<Head> {
    Some(match p {
        Pattern::Wild | Pattern::Bind(_) => return None,
        Pattern::Unit => Head::Unit,
        Pattern::Bool(b) => Head::Bool(*b),
        Pattern::Int(n) => Head::Int(*n),
        // 0.0 and -0.0 are equal by `==`, which is what a pattern compares with.
        Pattern::Float(x) => Head::Float(if *x == 0.0 { 0 } else { x.to_bits() }),
        Pattern::Str(s) => Head::Str(Rc::clone(s)),
        Pattern::Struct(ps) => Head::Struct(ps.len()),
        Pattern::Variant(v, ps) => Head::Variant(*v, ps.len()),
    })
}

fn parts(p: &Pattern) -> &[Pattern] {
    match p {
        Pattern::Struct(ps) | Pattern::Variant(_, ps) => ps,
        _ => &[],
    }
}

/// The proof for one match.
pub struct Proof<'a> {
    defs: &'a [TypeDef],
    work: u64,
}

impl<'a> Proof<'a> {
    /// A proof with its whole budget.
    pub fn new(defs: &'a [TypeDef]) -> Proof<'a> {
        Proof {
            defs,
            work: MAX_MATCH_WORK,
        }
    }

    fn spend(&mut self, n: usize) -> Result<(), TooComplex> {
        let n = u64::try_from(n).unwrap_or(u64::MAX);
        self.work = self.work.checked_sub(n).ok_or(TooComplex)?;
        Ok(())
    }

    /// A value that `row` matches and no row above does.
    pub fn witness(
        &mut self,
        above: &[&Pattern],
        row: &Pattern,
        ty: &Type,
    ) -> Result<Option<Pattern>, TooComplex> {
        let rows: Vec<Vec<&Pattern>> = above.iter().map(|p| vec![*p]).collect();
        let found = self.useful(&rows, &[row], std::slice::from_ref(ty))?;
        Ok(found.and_then(|mut w| w.pop()))
    }

    /// The types of the parts of a constructor.
    fn part_types(&self, ty: &Type, head: &Head) -> Vec<Type> {
        let (id, letters) = match ty {
            Type::User(id) => (*id, vec![]),
            Type::Option(t) => (OPTION, vec![(**t).clone()]),
            Type::Result(t, e) => (RESULT, vec![(**t).clone(), (**e).clone()]),
            _ => return vec![],
        };
        let types: Vec<Type> = match (self.defs.get(id as usize).map(|d| &d.shape), head) {
            (Some(Shape::Struct(fields)), Head::Struct(_)) => {
                fields.iter().map(|(_, t)| t.clone()).collect()
            }
            (Some(Shape::Enum(variants)), Head::Variant(v, _)) => variants
                .get(*v as usize)
                .map(|(_, p)| p.clone())
                .unwrap_or_default(),
            _ => vec![],
        };
        types
            .into_iter()
            .map(|t| match t {
                Type::Letter(n) => letters.get(n as usize).cloned().unwrap_or(Type::Unit),
                t => t,
            })
            .collect()
    }

    /// Every constructor of a type, when there is a list of them.
    fn all_heads(&self, ty: &Type) -> Option<Vec<Head>> {
        let id = match ty {
            Type::Unit => return Some(vec![Head::Unit]),
            Type::Bool => return Some(vec![Head::Bool(true), Head::Bool(false)]),
            Type::User(id) => *id,
            Type::Option(_) => OPTION,
            Type::Result(..) => RESULT,
            _ => return None,
        };
        Some(match &self.defs.get(id as usize)?.shape {
            Shape::Struct(fields) => vec![Head::Struct(fields.len())],
            Shape::Enum(variants) => variants
                .iter()
                .enumerate()
                .map(|(i, (_, p))| Head::Variant(u32::try_from(i).unwrap_or(u32::MAX), p.len()))
                .collect(),
        })
    }

    /// The rows that can match a value with this head, with its parts in front.
    fn specialize<'p>(
        &mut self,
        rows: &[Vec<&'p Pattern>],
        want: &Head,
    ) -> Result<Vec<Vec<&'p Pattern>>, TooComplex> {
        let mut out = Vec::new();
        for row in rows {
            self.spend(row.len().max(1))?;
            let Some((first, rest)) = row.split_first() else {
                continue;
            };
            let mut new: Vec<&'p Pattern> = match head(first) {
                None => {
                    self.spend(want.arity())?;
                    vec![&WILD; want.arity()]
                }
                Some(h) if h == *want => parts(first).iter().collect(),
                Some(_) => continue,
            };
            new.extend(rest);
            out.push(new);
        }
        Ok(out)
    }

    fn useful(
        &mut self,
        rows: &[Vec<&Pattern>],
        row: &[&Pattern],
        types: &[Type],
    ) -> Result<Option<Vec<Pattern>>, TooComplex> {
        self.spend(row.len().max(1))?;
        let (Some((first, rest)), Some((ty, rest_types))) =
            (row.split_first(), types.split_first())
        else {
            return Ok(rows.is_empty().then(Vec::new));
        };
        let candidates: Vec<Head> = match head(first) {
            Some(h) => vec![h],
            None => {
                let mut seen: Vec<Head> = Vec::new();
                for r in rows {
                    self.spend(1)?;
                    if let Some(h) = r.first().and_then(|p| head(p))
                        && matches!(
                            h,
                            Head::Variant(..) | Head::Bool(_) | Head::Unit | Head::Struct(_)
                        )
                        && !seen.contains(&h)
                    {
                        self.spend(seen.len())?;
                        seen.push(h);
                    }
                }
                let all = self.all_heads(ty);
                let missing = all
                    .as_ref()
                    .and_then(|all| all.iter().find(|h| !seen.contains(h)).cloned());
                match (all, missing) {
                    (Some(all), None) => all,
                    (_, missing) => {
                        // Some value has a head no row names: only the wildcards count.
                        let mut below = Vec::new();
                        for r in rows {
                            self.spend(r.len().max(1))?;
                            if let Some((f, tail)) = r.split_first()
                                && head(f).is_none()
                            {
                                below.push(tail.to_vec());
                            }
                        }
                        let Some(mut found) = self.useful(&below, rest, rest_types)? else {
                            return Ok(None);
                        };
                        found.insert(0, missing.map_or(WILD, |h| rebuild(&h, Vec::new())));
                        return Ok(Some(found));
                    }
                }
            }
        };
        for h in candidates {
            let below = self.specialize(rows, &h)?;
            let mut q: Vec<&Pattern> = match head(first) {
                Some(_) => parts(first).iter().collect(),
                None => vec![&WILD; h.arity()],
            };
            q.extend(rest);
            let mut tys = self.part_types(ty, &h);
            tys.extend(rest_types.iter().cloned());
            if let Some(mut found) = self.useful(&below, &q, &tys)? {
                let tail = found.split_off(h.arity().min(found.len()));
                let mut out = vec![rebuild(&h, found)];
                out.extend(tail);
                return Ok(Some(out));
            }
        }
        Ok(None)
    }
}

fn rebuild(h: &Head, mut args: Vec<Pattern>) -> Pattern {
    args.resize(h.arity(), WILD);
    match h {
        Head::Struct(_) => Pattern::Struct(args),
        Head::Variant(v, _) => Pattern::Variant(*v, args),
        Head::Unit => Pattern::Unit,
        Head::Bool(b) => Pattern::Bool(*b),
        Head::Int(n) => Pattern::Int(*n),
        Head::Float(bits) => Pattern::Float(f64::from_bits(*bits)),
        Head::Str(s) => Pattern::Str(Rc::clone(s)),
    }
}

/// A pattern as a program writes it, in ASCII.
pub fn pattern_text(p: &Pattern, ty: &Type, defs: &[TypeDef]) -> String {
    let proof = Proof::new(defs);
    let mut out = String::new();
    write_pattern(&mut out, p, ty, &proof);
    out
}

fn write_pattern(out: &mut String, p: &Pattern, ty: &Type, proof: &Proof<'_>) {
    let id = match ty {
        Type::User(id) => *id,
        Type::Option(_) => OPTION,
        Type::Result(..) => RESULT,
        _ => u32::MAX,
    };
    let def = proof.defs.get(id as usize);
    let (name, args) = match (p, def.map(|d| (&d.name, &d.shape))) {
        (Pattern::Struct(args), Some((name, _))) => (Rc::clone(name), args),
        (Pattern::Variant(v, args), Some((_, Shape::Enum(variants)))) => (
            variants
                .get(*v as usize)
                .map_or_else(|| Rc::from("?"), |(n, _)| Rc::clone(n)),
            args,
        ),
        (Pattern::Unit, _) => return out.push_str("()"),
        (Pattern::Bool(b), _) => {
            let kw = if *b { Keyword::True } else { Keyword::False };
            return out.push_str(&kw.text(Style::Ascii));
        }
        (Pattern::Int(n), _) => {
            let _ = write!(out, "{n}");
            return;
        }
        (Pattern::Float(x), _) => {
            let _ = write!(out, "{x:?}");
            return;
        }
        (Pattern::Str(s), _) => {
            let _ = write!(out, "\"{}\"", escape_for_echo(s));
            return;
        }
        _ => return out.push('_'),
    };
    out.push_str(&ident_text(&name, Style::Ascii));
    if args.is_empty() {
        return;
    }
    let types = head(p).map_or_else(Vec::new, |h| proof.part_types(ty, &h));
    out.push('(');
    for (i, arg) in args.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        write_pattern(out, arg, types.get(i).unwrap_or(&Type::Unit), proof);
    }
    out.push(')');
}
