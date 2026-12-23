//! From JSON to a typed value and back (SPEC 12.4).
//!
//! The name of a field or a variant in JSON is its ASCII form without the backslash:
//! the field `\name` is the key `"name"`.

use std::collections::HashMap;
use std::rc::Rc;

use erilaz_checker::types::{DefId, OPTION, Shape, Type, TypeDef};
use erilaz_core::limits::{JSON_MAX_NODES, MAX_DECODE_DEPTH};
use erilaz_core::runes::runes_to_keys;

use crate::json::{Json, JsonRef, Node};
use crate::value::{Entries, Items, Key, Text, Value};

/// The largest integer below which every integer is a float.
const EXACT: i64 = 1 << 53;

fn json_name(name: &str) -> String {
    runes_to_keys(name).unwrap_or_default()
}

/// Decode a JSON value into a type. The error names the way to what is wrong.
pub fn decode(j: &JsonRef, ty: &Type, defs: &[TypeDef]) -> Result<Value, String> {
    decode_at(j, ty, defs, 1)
}

fn inside(place: &str, e: String) -> String {
    format!("{place}: {e}")
}

fn decode_at(j: &JsonRef, ty: &Type, defs: &[TypeDef], depth: u32) -> Result<Value, String> {
    if depth > MAX_DECODE_DEPTH {
        return Err(format!("nested deeper than {MAX_DECODE_DEPTH} levels"));
    }
    let next = depth.saturating_add(1);
    let wrong = |what: &str| Err(format!("expected {what}, found {}", article(j.kind())));
    match (ty, &j.node) {
        (Type::Json, _) => Ok(Value::Json(Rc::clone(j))),
        (Type::Int, Node::Int(n)) => Ok(Value::Int(*n)),
        (Type::Int, _) => wrong("an int"),
        (Type::Bool, Node::Bool(b)) => Ok(Value::Bool(*b)),
        (Type::Bool, _) => wrong("a bool"),
        (Type::Str, Node::Str(s)) => Ok(Value::Str(s.clone())),
        (Type::Str, _) => wrong("a str"),
        (Type::Float, Node::Float(x)) => Ok(Value::Float(*x)),
        #[allow(clippy::cast_precision_loss)] // exact in this range
        (Type::Float, Node::Int(n)) if (-EXACT..=EXACT).contains(n) => Ok(Value::Float(*n as f64)),
        (Type::Float, Node::Int(_)) => Err("the integer is too large for a float".to_string()),
        (Type::Float, _) => wrong("a float"),
        (Type::Unit, Node::Null) => Ok(Value::Unit),
        (Type::Unit, _) => wrong("a null"),
        (Type::Option(_), Node::Null) => Ok(Value::none()),
        (Type::Option(t), _) => Ok(Value::some(decode_at(j, t, defs, next)?)),
        (Type::List(t), Node::List(items)) => items
            .iter()
            .enumerate()
            .map(|(i, item)| {
                decode_at(item, t, defs, next).map_err(|e| inside(&format!("element {i}"), e))
            })
            .collect::<Result<Vec<Value>, String>>()
            .map(Value::list),
        (Type::List(_), _) => wrong("a list"),
        (Type::Map(_, t), Node::Map(entries)) => {
            let mut out = Entries::default();
            for (key, item) in entries {
                let value = decode_at(item, t, defs, next)
                    .map_err(|e| inside(&format!("key {}", crate::quote(key)), e))?;
                out.set(Key::Str(key.clone()), value);
            }
            Ok(Value::Map(Rc::new(out)))
        }
        (Type::Map(..), _) => wrong("a map"),
        (Type::User(id), node) => match (defs.get(*id as usize).map(|d| &d.shape), node) {
            (Some(Shape::Struct(fields)), Node::Map(entries)) => {
                let mut found: HashMap<&str, &JsonRef> =
                    entries.iter().map(|(k, v)| (&**k, v)).collect();
                let mut out = Vec::with_capacity(fields.len());
                for (name, t) in fields {
                    let name = json_name(name);
                    let place = format!("field `{name}`");
                    out.push(match (found.remove(name.as_str()), t) {
                        (Some(item), t) => {
                            decode_at(item, t, defs, next).map_err(|e| inside(&place, e))?
                        }
                        (None, Type::Option(_)) => Value::none(),
                        (None, _) => return Err(format!("{place} is missing")),
                    });
                }
                // The first in the order of the document, so that the text is the same
                // every time.
                if let Some((key, _)) = entries.iter().find(|(k, _)| found.contains_key(&**k)) {
                    return Err(format!("unknown field {}", crate::quote(key)));
                }
                Ok(Value::Struct(*id, Rc::new(Items::parts(out))))
            }
            (Some(Shape::Enum(variants)), Node::Map(entries)) => {
                let [(key, payload)] = entries.as_slice() else {
                    return Err("expected an object with one key, the name of a variant".into());
                };
                let named = variants
                    .iter()
                    .position(|(name, _)| json_name(name) == **key)
                    .and_then(|i| Some((i, variants.get(i)?)));
                let Some((index, (_, types))) = named else {
                    return Err(format!("unknown variant {}", crate::quote(key)));
                };
                let place = format!("variant `{}`", &**key);
                decode_variant(*id, index, payload, types, defs, next)
                    .map_err(|e| inside(&place, e))
            }
            _ => wrong("a map"),
        },
        _ => Err("this type has no JSON form".to_string()),
    }
}

fn decode_variant(
    id: DefId,
    index: usize,
    payload: &JsonRef,
    types: &[Type],
    defs: &[TypeDef],
    depth: u32,
) -> Result<Value, String> {
    let index = u32::try_from(index).unwrap_or(u32::MAX);
    match &payload.node {
        Node::Null if types.is_empty() => Ok(Value::Variant(id, index, None)),
        Node::List(items) if !types.is_empty() && items.len() == types.len() => {
            let parts = items
                .iter()
                .zip(types)
                .map(|(item, t)| decode_at(item, t, defs, depth))
                .collect::<Result<Vec<Value>, String>>()?;
            Ok(Value::Variant(
                id,
                index,
                Some(Rc::new(Items::parts(parts))),
            ))
        }
        _ if types.is_empty() => Err("expected null".to_string()),
        _ => Err(format!("expected a list of {}", types.len())),
    }
}

fn article(kind: &str) -> String {
    match kind {
        "int" => "an int".to_string(),
        k => format!("a {k}"),
    }
}

/// Encode a value whose type has a JSON form. Fails when the result would be nested
/// deeper than `max_decode_depth`, or have more values than `json_max_nodes`.
pub fn encode(v: &Value, defs: &[TypeDef]) -> Result<JsonRef, String> {
    let mut nodes = 0;
    encode_at(v, defs, 1, &mut nodes)
}

fn encode_at(
    v: &Value,
    defs: &[TypeDef],
    depth: u32,
    nodes: &mut usize,
) -> Result<JsonRef, String> {
    *nodes = nodes.saturating_add(1);
    if *nodes > JSON_MAX_NODES {
        return Err(format!(
            "the JSON value would have more than {JSON_MAX_NODES} values"
        ));
    }
    let too_deep = || {
        Err(format!(
            "the JSON value would be nested deeper than {MAX_DECODE_DEPTH} levels"
        ))
    };
    if depth > MAX_DECODE_DEPTH {
        return too_deep();
    }
    let next = depth.saturating_add(1);
    let mut all = |items: &[Value]| -> Result<Vec<JsonRef>, String> {
        items
            .iter()
            .map(|item| encode_at(item, defs, next, nodes))
            .collect()
    };
    let node = match v {
        Value::Json(j) => {
            if depth.saturating_add(j.depth) > MAX_DECODE_DEPTH.saturating_add(1) {
                return too_deep();
            }
            return Ok(Rc::clone(j));
        }
        Value::Unit => Node::Null,
        Value::Bool(b) => Node::Bool(*b),
        Value::Int(n) => Node::Int(*n),
        Value::Float(x) => Node::Float(*x),
        Value::Str(s) => Node::Str(s.clone()),
        Value::List(items) => Node::List(all(items)?),
        Value::Map(map) => {
            let mut out = Vec::with_capacity(map.len());
            for (key, value) in map.iter() {
                let Key::Str(key) = key else {
                    return Err("a map whose keys are no texts has no JSON form".to_string());
                };
                let mut one = all(std::slice::from_ref(value))?;
                out.extend(one.pop().map(|j| (key.clone(), j)));
            }
            Node::Map(out)
        }
        Value::Variant(OPTION, _, payload) => {
            return match payload.as_deref().and_then(|p| p.first()) {
                Some(inner) => encode_at(inner, defs, next, nodes),
                None => Ok(Json::new(Node::Null)),
            };
        }
        Value::Struct(id, fields) => {
            let parts = all(fields)?;
            let Some(Shape::Struct(names)) = defs.get(*id as usize).map(|d| &d.shape) else {
                return Err("a struct has no declaration".to_string());
            };
            Node::Map(
                names
                    .iter()
                    .zip(parts)
                    .map(|((name, _), j)| (Text::new(json_name(name)), j))
                    .collect(),
            )
        }
        Value::Variant(id, index, payload) => {
            let name = match defs.get(*id as usize).map(|d| &d.shape) {
                Some(Shape::Enum(variants)) => variants.get(*index as usize).map(|(n, _)| n),
                _ => None,
            };
            let Some(name) = name else {
                return Err("a variant has no declaration".to_string());
            };
            let payload = match payload {
                Some(p) => Json::new(Node::List(all(p)?)),
                None => Json::new(Node::Null),
            };
            Node::Map(vec![(Text::new(json_name(name)), payload)])
        }
        _ => return Err("this value has no JSON form".to_string()),
    };
    Ok(Json::new(node))
}
