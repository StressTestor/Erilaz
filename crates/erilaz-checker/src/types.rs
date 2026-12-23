//! Types, the declared types of a program, and how a type is written.

use std::collections::HashSet;
use std::rc::Rc;

use erilaz_core::runes::{ident_text, keys_to_runes};
use erilaz_core::{Style, runes::ident_both};

/// The index of a declared type. `Option` and `Result` are the first two.
pub type DefId = u32;
/// `Option`, declared before every program.
pub const OPTION: DefId = 0;
/// `Result`, declared before every program.
pub const RESULT: DefId = 1;

/// A type. Equality is exact: there is no subtyping.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Type {
    /// 64-bit signed integer.
    Int,
    /// 64-bit float.
    Float,
    /// `tiwaz` or `naudiz`.
    Bool,
    /// UTF-8 text.
    Str,
    /// The type of `()`.
    Unit,
    /// Free-form JSON.
    Json,
    /// A string of bytes.
    Bytes,
    /// The name of a file or directory.
    Path,
    /// A secret.
    Sealed,
    /// The type of what produces no value. It cannot be written.
    Never,
    /// `List<T>`.
    List(Rc<Type>),
    /// `Map<K, V>`.
    Map(Rc<Type>, Rc<Type>),
    /// `Option<T>`.
    Option(Rc<Type>),
    /// `Result<T, E>`.
    Result(Rc<Type>, Rc<Type>),
    /// `(A, B) -> R`.
    Fn(Rc<[Type]>, Rc<Type>),
    /// A declared struct or enum.
    User(DefId),
    /// A variable of the inference.
    Var(u32),
    /// A letter of a built-in signature: `a` is 0, `b` is 1.
    Letter(u32),
}

/// A declared struct or enum.
#[derive(Clone, Debug)]
pub struct TypeDef {
    /// Its name, in runes.
    pub name: Rc<str>,
    /// What it is made of.
    pub shape: Shape,
}

/// The fields of a struct, or the variants of an enum.
#[derive(Clone, Debug)]
pub enum Shape {
    /// Field names and types, in order.
    Struct(Vec<(Rc<str>, Type)>),
    /// Variant names and payload types, in order.
    Enum(Vec<(Rc<str>, Vec<Type>)>),
}

/// The declared types every program starts with.
pub fn prelude() -> Vec<TypeDef> {
    let name = |keys: &str| Rc::from(keys_to_runes(keys).unwrap_or_default());
    vec![
        TypeDef {
            name: name("option"),
            shape: Shape::Enum(vec![
                (name("none"), vec![]),
                (name("some"), vec![Type::Letter(0)]),
            ]),
        },
        TypeDef {
            name: name("result"),
            shape: Shape::Enum(vec![
                (name("ok"), vec![Type::Letter(0)]),
                (name("err"), vec![Type::Letter(1)]),
            ]),
        },
    ]
}

/// How a type is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spelling {
    /// As the spec and the diagnostics write it: `List<Int>`.
    Prose,
    /// As a program writes it, in runes or in ASCII.
    Source(Style),
}

/// The names of the built-in types: how prose and how a program writes each.
pub const TYPE_NAMES: [(&str, &str); 13] = [
    ("Int", "int"),
    ("Float", "float"),
    ("Bool", "bool"),
    ("Str", "str"),
    ("Unit", "unit"),
    ("Json", "json"),
    ("Bytes", "bytes"),
    ("Path", "path"),
    ("Sealed", "sealed"),
    ("List", "list"),
    ("Map", "map"),
    ("Option", "option"),
    ("Result", "result"),
];

/// Write a type. It is cut short with `…` when it is very large.
pub fn type_text(ty: &Type, defs: &[TypeDef], how: Spelling) -> String {
    let mut out = String::new();
    write_type(&mut out, ty, defs, how);
    out
}

fn write_type(out: &mut String, ty: &Type, defs: &[TypeDef], how: Spelling) {
    if out.len() > 2_000 {
        out.push('…');
        return;
    }
    let word = |out: &mut String, prose: &str| match how {
        Spelling::Prose => out.push_str(prose),
        Spelling::Source(style) => {
            let keys = TYPE_NAMES
                .iter()
                .find(|(p, _)| *p == prose)
                .map_or("", |(_, k)| *k);
            out.push_str(&ident_text(&keys_to_runes(keys).unwrap_or_default(), style));
        }
    };
    let args = |out: &mut String, args: &[&Type]| {
        out.push('<');
        for (i, arg) in args.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            write_type(out, arg, defs, how);
        }
        out.push('>');
    };
    match ty {
        Type::Int => word(out, "Int"),
        Type::Float => word(out, "Float"),
        Type::Bool => word(out, "Bool"),
        Type::Str => word(out, "Str"),
        Type::Unit => out.push_str("()"),
        Type::Json => word(out, "Json"),
        Type::Bytes => word(out, "Bytes"),
        Type::Path => word(out, "Path"),
        Type::Sealed => word(out, "Sealed"),
        Type::Never => out.push_str("never"),
        Type::Var(_) => out.push('_'),
        Type::Letter(n) => out.push(char::from(
            b'a'.saturating_add(u8::try_from(*n).unwrap_or(0)),
        )),
        Type::List(t) => {
            word(out, "List");
            args(out, &[t]);
        }
        Type::Option(t) => {
            word(out, "Option");
            args(out, &[t]);
        }
        Type::Map(k, v) => {
            word(out, "Map");
            args(out, &[k, v]);
        }
        Type::Result(t, e) => {
            word(out, "Result");
            args(out, &[t, e]);
        }
        Type::Fn(params, ret) => {
            out.push('(');
            for (i, param) in params.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                write_type(out, param, defs, how);
            }
            out.push_str(") -> ");
            write_type(out, ret, defs, how);
        }
        Type::User(id) => match defs.get(*id as usize) {
            Some(def) => match how {
                Spelling::Prose => out.push_str(&ident_both(&def.name).replace('`', "")),
                Spelling::Source(style) => out.push_str(&ident_text(&def.name, style)),
            },
            None => out.push('?'),
        },
    }
}

/// Does this type, or one it can hold, satisfy the test? Declared types are entered once.
pub fn holds(ty: &Type, defs: &[TypeDef], test: &dyn Fn(&Type) -> bool) -> bool {
    let mut seen: HashSet<DefId> = HashSet::new();
    let mut work: Vec<Type> = vec![ty.clone()];
    while let Some(ty) = work.pop() {
        if test(&ty) {
            return true;
        }
        match &ty {
            Type::List(t) | Type::Option(t) => work.push((**t).clone()),
            Type::Map(a, b) | Type::Result(a, b) => {
                work.push((**a).clone());
                work.push((**b).clone());
            }
            Type::Fn(params, ret) => {
                work.extend(params.iter().cloned());
                work.push((**ret).clone());
            }
            Type::User(id) if seen.insert(*id) => match defs.get(*id as usize).map(|d| &d.shape) {
                Some(Shape::Struct(fields)) => work.extend(fields.iter().map(|(_, t)| t.clone())),
                Some(Shape::Enum(variants)) => {
                    work.extend(variants.iter().flat_map(|(_, p)| p.iter().cloned()));
                }
                None => {}
            },
            _ => {}
        }
    }
    false
}

/// Can two values of this type be compared with `==`?
pub fn has_equality(ty: &Type, defs: &[TypeDef]) -> bool {
    !holds(ty, defs, &|t| matches!(t, Type::Fn(..) | Type::Sealed))
}

/// Can two values of this type be compared with `<`?
pub fn has_order(ty: &Type) -> bool {
    matches!(ty, Type::Int | Type::Float | Type::Str | Type::Never)
}

/// Has a value of this type a JSON form (SPEC 12.4)?
pub fn has_json(ty: &Type, defs: &[TypeDef]) -> bool {
    !holds(ty, defs, &|t| match t {
        Type::Fn(..) | Type::Sealed | Type::Bytes | Type::Path | Type::Result(..) => true,
        Type::Map(k, _) => **k != Type::Str,
        _ => false,
    })
}

/// Is this a type a map can have for its keys?
pub fn is_key(ty: &Type) -> bool {
    matches!(ty, Type::Int | Type::Str | Type::Bool | Type::Never)
}
