//! Unification of types.

use std::rc::Rc;

use crate::types::Type;

/// How deep a type may become while one statement is inferred. Far above what a
/// statement can nest, far below what the stack of the host carries.
const MAX_DEPTH: u32 = 2_000;

/// Why two types do not unify.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clash {
    /// Two different types met.
    Mismatch,
    /// A type would contain itself.
    Infinite,
}

/// The type variables of an inference and what each stands for.
#[derive(Clone, Debug, Default)]
pub struct Unifier {
    subst: Vec<Option<Type>>,
    trail: Vec<u32>,
}

impl Unifier {
    /// A new variable.
    pub fn fresh(&mut self) -> Type {
        let id = u32::try_from(self.subst.len()).unwrap_or(u32::MAX);
        self.subst.push(None);
        Type::Var(id)
    }

    /// How many variables exist. A variable with a smaller number is older.
    pub fn mark(&self) -> u32 {
        u32::try_from(self.subst.len()).unwrap_or(u32::MAX)
    }

    /// The type as far as its outermost constructor is known.
    pub fn head(&self, ty: &Type) -> Type {
        let mut ty = ty.clone();
        while let Type::Var(id) = ty {
            match self.subst.get(id as usize) {
                Some(Some(next)) => ty = next.clone(),
                _ => return Type::Var(id),
            }
        }
        ty
    }

    /// The type with every known variable replaced.
    pub fn resolve(&self, ty: &Type) -> Type {
        self.resolve_at(ty, 0)
    }

    fn resolve_at(&self, ty: &Type, depth: u32) -> Type {
        if depth > MAX_DEPTH {
            return Type::Never;
        }
        let d = depth.saturating_add(1);
        let rc = |t: &Type| Rc::new(self.resolve_at(t, d));
        match self.head(ty) {
            Type::List(t) => Type::List(rc(&t)),
            Type::Option(t) => Type::Option(rc(&t)),
            Type::Map(a, b) => Type::Map(rc(&a), rc(&b)),
            Type::Result(a, b) => Type::Result(rc(&a), rc(&b)),
            Type::Fn(params, ret) => Type::Fn(
                params.iter().map(|p| self.resolve_at(p, d)).collect(),
                rc(&ret),
            ),
            other => other,
        }
    }

    /// Is the type nested no deeper than `depth`, with no more than `nodes` parts? The
    /// count stops at the limit, so a type that shares its parts costs no more.
    pub fn is_within(&self, ty: &Type, depth: u32, nodes: u32) -> bool {
        self.count(ty, depth, &mut { nodes })
    }

    fn count(&self, ty: &Type, depth: u32, nodes: &mut u32) -> bool {
        let (Some(depth), Some(left)) = (depth.checked_sub(1), nodes.checked_sub(1)) else {
            return false;
        };
        *nodes = left;
        match self.head(ty) {
            Type::List(t) | Type::Option(t) => self.count(&t, depth, nodes),
            Type::Map(a, b) | Type::Result(a, b) => {
                self.count(&a, depth, nodes) && self.count(&b, depth, nodes)
            }
            Type::Fn(params, ret) => {
                params.iter().all(|p| self.count(p, depth, nodes)) && self.count(&ret, depth, nodes)
            }
            _ => true,
        }
    }

    /// The oldest variable a type still holds.
    pub fn oldest_var(&self, ty: &Type) -> Option<u32> {
        let mut oldest: Option<u32> = None;
        let mut work = vec![self.head(ty)];
        while let Some(ty) = work.pop() {
            match &ty {
                Type::Var(id) => oldest = Some(oldest.map_or(*id, |o| o.min(*id))),
                Type::List(t) | Type::Option(t) => work.push(self.head(t)),
                Type::Map(a, b) | Type::Result(a, b) => {
                    work.push(self.head(a));
                    work.push(self.head(b));
                }
                Type::Fn(params, ret) => {
                    work.extend(params.iter().map(|p| self.head(p)));
                    work.push(self.head(ret));
                }
                _ => {}
            }
        }
        oldest
    }

    /// Make a variable stand for a type.
    fn bind(&mut self, id: u32, ty: Type) -> Result<(), Clash> {
        if self.occurs(id, &ty, 0) {
            return Err(Clash::Infinite);
        }
        if let Some(slot) = self.subst.get_mut(id as usize) {
            *slot = Some(ty);
            self.trail.push(id);
        }
        Ok(())
    }

    fn occurs(&self, id: u32, ty: &Type, depth: u32) -> bool {
        if depth > MAX_DEPTH {
            return true;
        }
        let d = depth.saturating_add(1);
        match self.head(ty) {
            Type::Var(other) => other == id,
            Type::List(t) | Type::Option(t) => self.occurs(id, &t, d),
            Type::Map(a, b) | Type::Result(a, b) => {
                self.occurs(id, &a, d) || self.occurs(id, &b, d)
            }
            Type::Fn(params, ret) => {
                params.iter().any(|p| self.occurs(id, p, d)) || self.occurs(id, &ret, d)
            }
            _ => false,
        }
    }

    /// Make two types equal, or say why they cannot be. Nothing is changed when they
    /// cannot. `never` agrees with every type and decides nothing.
    pub fn unify(&mut self, a: &Type, b: &Type) -> Result<(), Clash> {
        let start = self.trail.len();
        let result = self.unify_at(a, b);
        if result.is_err() {
            while self.trail.len() > start {
                if let Some(id) = self.trail.pop()
                    && let Some(slot) = self.subst.get_mut(id as usize)
                {
                    *slot = None;
                }
            }
        }
        result
    }

    fn unify_at(&mut self, a: &Type, b: &Type) -> Result<(), Clash> {
        match (self.head(a), self.head(b)) {
            (Type::Never, _) | (_, Type::Never) => Ok(()),
            (Type::Var(x), Type::Var(y)) if x == y => Ok(()),
            // The newer variable stands for the older, so that a variable that outlives
            // a statement is still seen as the older one.
            (Type::Var(x), Type::Var(y)) => self.bind(x.max(y), Type::Var(x.min(y))),
            (Type::Var(x), t) | (t, Type::Var(x)) => self.bind(x, t),
            (Type::List(x), Type::List(y)) | (Type::Option(x), Type::Option(y)) => {
                self.unify_at(&x, &y)
            }
            (Type::Map(k, v), Type::Map(l, w)) | (Type::Result(k, v), Type::Result(l, w)) => {
                self.unify_at(&k, &l)?;
                self.unify_at(&v, &w)
            }
            (Type::Fn(ps, r), Type::Fn(qs, s)) if ps.len() == qs.len() => {
                for (p, q) in ps.iter().zip(qs.iter()) {
                    self.unify_at(p, q)?;
                }
                self.unify_at(&r, &s)
            }
            (x, y) if x == y => Ok(()),
            _ => Err(Clash::Mismatch),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_unification_changes_nothing() {
        let mut u = Unifier::default();
        let a = u.fresh();
        let left = Type::Map(Rc::new(a.clone()), Rc::new(Type::Int));
        let right = Type::Map(Rc::new(Type::Str), Rc::new(Type::Bool));
        assert_eq!(u.unify(&left, &right), Err(Clash::Mismatch));
        assert_eq!(u.head(&a), a);
    }

    #[test]
    fn a_type_cannot_contain_itself() {
        let mut u = Unifier::default();
        let a = u.fresh();
        assert_eq!(
            u.unify(&a, &Type::List(Rc::new(a.clone()))),
            Err(Clash::Infinite)
        );
    }

    #[test]
    fn never_decides_nothing() {
        let mut u = Unifier::default();
        let a = u.fresh();
        assert_eq!(u.unify(&a, &Type::Never), Ok(()));
        assert_eq!(u.oldest_var(&a), Some(0));
    }
}
