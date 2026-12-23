//! Values: immutable trees that are shared by counting and copied when a shared one is
//! changed.
//!
//! Two things are taken care of here for the whole interpreter. A value can be as deep as
//! a program makes it, so dropping and comparing one use a list of work and not the stack
//! of the host. And the content of texts, byte strings, lists and maps is counted while
//! it lives, by the rule of `SPEC.md` 13.1, so that `--max-memory` can bound it.

use std::cell::Cell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::ops::Deref;
use std::rc::Rc;

use erilaz_checker::ir::Lambda;
use erilaz_checker::types::{DefId, OPTION, RESULT};
use erilaz_checker::{Builtin, Type};

use crate::json::JsonRef;

/// What each element of a list counts for, in bytes.
pub const LIST_ELEMENT: u64 = 16;
/// What each entry of a map counts for, in bytes.
pub const MAP_ENTRY: u64 = 48;

thread_local! {
    static LIVE: Cell<u64> = const { Cell::new(0) };
}

/// The bytes the live values of this thread hold.
pub fn live_bytes() -> u64 {
    LIVE.with(Cell::get)
}

/// A number of bytes that counts as live for as long as this exists.
#[derive(Debug, Default)]
pub struct Charge(u64);

impl Charge {
    /// Count so many bytes.
    pub fn new(bytes: u64) -> Charge {
        let mut c = Charge(0);
        c.set(bytes);
        c
    }

    /// Count this many instead.
    pub fn set(&mut self, bytes: u64) {
        LIVE.with(|live| live.set(live.get().saturating_sub(self.0).saturating_add(bytes)));
        self.0 = bytes;
    }
}

impl Drop for Charge {
    fn drop(&mut self) {
        self.set(0);
    }
}

fn wide(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

/// A shared text.
#[derive(Clone)]
pub struct Text(Rc<(Rc<str>, Charge)>);

impl Text {
    /// A text with this content.
    pub fn new(s: impl Into<Rc<str>>) -> Text {
        let s: Rc<str> = s.into();
        let charge = Charge::new(wide(s.len()));
        Text(Rc::new((s, charge)))
    }
}

impl Deref for Text {
    type Target = str;
    fn deref(&self) -> &str {
        &self.0.0
    }
}

/// A shared byte string.
#[derive(Clone)]
pub struct Blob(Rc<(Vec<u8>, Charge)>);

impl Blob {
    /// A byte string with this content.
    pub fn new(bytes: Vec<u8>) -> Blob {
        let charge = Charge::new(wide(bytes.len()));
        Blob(Rc::new((bytes, charge)))
    }
}

impl Deref for Blob {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        &self.0.0
    }
}

/// The key of a map.
#[derive(Clone)]
pub enum Key {
    /// An integer.
    Int(i64),
    /// A Boolean.
    Bool(bool),
    /// A text.
    Str(Text),
}

impl PartialEq for Key {
    fn eq(&self, other: &Key) -> bool {
        match (self, other) {
            (Key::Int(a), Key::Int(b)) => a == b,
            (Key::Bool(a), Key::Bool(b)) => a == b,
            (Key::Str(a), Key::Str(b)) => **a == **b,
            _ => false,
        }
    }
}

impl Eq for Key {}

impl Hash for Key {
    fn hash<H: Hasher>(&self, state: &mut H) {
        match self {
            Key::Int(n) => n.hash(state),
            Key::Bool(b) => b.hash(state),
            Key::Str(s) => (**s).hash(state),
        }
    }
}

impl Key {
    /// The key a value is.
    pub fn of(v: &Value) -> Option<Key> {
        match v {
            Value::Int(n) => Some(Key::Int(*n)),
            Value::Bool(b) => Some(Key::Bool(*b)),
            Value::Str(s) => Some(Key::Str(s.clone())),
            _ => None,
        }
    }

    /// The value a key is.
    pub fn value(&self) -> Value {
        match self {
            Key::Int(n) => Value::Int(*n),
            Key::Bool(b) => Value::Bool(*b),
            Key::Str(s) => Value::Str(s.clone()),
        }
    }
}

/// Values in a row: the elements of a list, the fields of a struct, the payload of a
/// variant, or what a closure copied. Only a list is counted.
#[derive(Default)]
pub struct Items {
    vals: Vec<Value>,
    charge: Option<Charge>,
}

impl Items {
    /// The elements of a list.
    pub fn list(vals: Vec<Value>) -> Items {
        let charge = Charge::new(wide(vals.len()).saturating_mul(LIST_ELEMENT));
        Items {
            vals,
            charge: Some(charge),
        }
    }

    /// The parts of any other value.
    pub fn parts(vals: Vec<Value>) -> Items {
        Items { vals, charge: None }
    }

    /// One element, to change it. The number of elements stays as it is.
    pub fn part_mut(&mut self, at: usize) -> Option<&mut Value> {
        self.vals.get_mut(at)
    }

    /// Change the elements, and count them anew.
    pub fn change<T>(&mut self, f: impl FnOnce(&mut Vec<Value>) -> T) -> T {
        let out = f(&mut self.vals);
        if let Some(charge) = &mut self.charge {
            charge.set(wide(self.vals.len()).saturating_mul(LIST_ELEMENT));
        }
        out
    }
}

impl Deref for Items {
    type Target = [Value];
    fn deref(&self) -> &[Value] {
        &self.vals
    }
}

impl Clone for Items {
    fn clone(&self) -> Items {
        if self.charge.is_some() {
            Items::list(self.vals.clone())
        } else {
            Items::parts(self.vals.clone())
        }
    }
}

impl Drop for Items {
    fn drop(&mut self) {
        drop_all(std::mem::take(&mut self.vals));
    }
}

/// Drop values without recursing: what a value held alone is put on the list.
fn drop_all(mut work: Vec<Value>) {
    while let Some(v) = work.pop() {
        match v {
            Value::List(rc) | Value::Struct(_, rc) | Value::Variant(_, _, Some(rc)) => {
                if let Some(mut items) = Rc::into_inner(rc) {
                    work.append(&mut items.vals);
                }
            }
            Value::Closure(_, _, rc) => {
                if let Some(mut items) = Rc::into_inner(rc) {
                    work.append(&mut items.vals);
                }
            }
            Value::Map(rc) => {
                if let Some(mut map) = Rc::into_inner(rc) {
                    work.extend(std::mem::take(&mut map.order).into_values().map(|(_, v)| v));
                }
            }
            _ => {}
        }
    }
}

/// The entries of a map, in the order they were added.
#[derive(Default)]
pub struct Entries {
    index: HashMap<Key, u64>,
    order: BTreeMap<u64, (Key, Value)>,
    next: u64,
    charge: Charge,
}

impl Entries {
    /// How many entries there are.
    pub fn len(&self) -> usize {
        self.order.len()
    }

    /// Is there none?
    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    /// The value of a key.
    pub fn get(&self, key: &Key) -> Option<&Value> {
        self.order.get(self.index.get(key)?).map(|(_, v)| v)
    }

    /// The value of a key, to change it.
    pub fn get_mut(&mut self, key: &Key) -> Option<&mut Value> {
        self.order.get_mut(self.index.get(key)?).map(|(_, v)| v)
    }

    /// Set the value of a key. A new key goes to the end.
    pub fn set(&mut self, key: Key, value: Value) {
        if let Some(old) = self.get_mut(&key) {
            *old = value;
            return;
        }
        self.index.insert(key.clone(), self.next);
        self.order.insert(self.next, (key, value));
        self.next = self.next.saturating_add(1);
        self.count();
    }

    /// Remove a key and give its value.
    pub fn take(&mut self, key: &Key) -> Option<Value> {
        let at = self.index.remove(key)?;
        let found = self.order.remove(&at).map(|(_, v)| v);
        self.count();
        found
    }

    fn count(&mut self) {
        let n = wide(self.order.len()).saturating_mul(MAP_ENTRY);
        self.charge.set(n);
    }

    /// The entries, in order.
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &(Key, Value)> {
        self.order.values()
    }
}

impl Clone for Entries {
    fn clone(&self) -> Entries {
        let mut out = Entries {
            index: self.index.clone(),
            order: self.order.clone(),
            next: self.next,
            charge: Charge::default(),
        };
        out.count();
        out
    }
}

impl Drop for Entries {
    fn drop(&mut self) {
        drop_all(
            std::mem::take(&mut self.order)
                .into_values()
                .map(|(_, v)| v)
                .collect(),
        );
    }
}

/// A value of a running program.
#[derive(Clone, Default)]
pub enum Value {
    /// `()`.
    #[default]
    Unit,
    /// A Boolean.
    Bool(bool),
    /// An integer.
    Int(i64),
    /// A float.
    Float(f64),
    /// A text.
    Str(Text),
    /// A byte string.
    Bytes(Blob),
    /// A path.
    Path(Text),
    /// A secret.
    Sealed(Blob),
    /// A list.
    List(Rc<Items>),
    /// A map.
    Map(Rc<Entries>),
    /// A struct.
    Struct(DefId, Rc<Items>),
    /// A variant, with its payload when it has one.
    Variant(DefId, u32, Option<Rc<Items>>),
    /// A declared function.
    Func(u32),
    /// A built-in, with the type it needs.
    Builtin(Builtin, Option<Rc<Type>>),
    /// A constructor.
    Ctor(DefId, Option<u32>),
    /// A closure: its code, the source it is from, and what it copied.
    Closure(Rc<Lambda>, u32, Rc<Items>),
    /// A JSON value.
    Json(JsonRef),
}

impl Value {
    /// A text.
    pub fn str(s: impl Into<Rc<str>>) -> Value {
        Value::Str(Text::new(s))
    }

    /// A list.
    pub fn list(vals: Vec<Value>) -> Value {
        Value::List(Rc::new(Items::list(vals)))
    }

    /// `\none`.
    pub fn none() -> Value {
        Value::Variant(OPTION, 0, None)
    }

    /// `\some(v)`.
    pub fn some(v: Value) -> Value {
        Value::Variant(OPTION, 1, Some(Rc::new(Items::parts(vec![v]))))
    }

    /// `\none` or `\some(v)`.
    pub fn option(v: Option<Value>) -> Value {
        v.map_or_else(Value::none, Value::some)
    }

    /// `\ok(v)`.
    pub fn ok(v: Value) -> Value {
        Value::Variant(RESULT, 0, Some(Rc::new(Items::parts(vec![v]))))
    }

    /// `\err(v)`.
    pub fn err(v: Value) -> Value {
        Value::Variant(RESULT, 1, Some(Rc::new(Items::parts(vec![v]))))
    }

    /// `\ok(v)`, or `\err` with a text.
    pub fn result(r: Result<Value, String>) -> Value {
        match r {
            Ok(v) => Value::ok(v),
            Err(e) => Value::err(Value::str(e)),
        }
    }
}

/// Where a shared value is, to know it again.
fn address(v: &Value) -> Option<(usize, bool)> {
    Some(match v {
        Value::List(rc) | Value::Struct(_, rc) | Value::Variant(_, _, Some(rc)) => {
            (Rc::as_ptr(rc).addr(), Rc::strong_count(rc) > 1)
        }
        Value::Map(rc) => (Rc::as_ptr(rc).addr(), Rc::strong_count(rc) > 1),
        _ => return None,
    })
}

/// Are two values equal by `==`? Floats compare by IEEE 754, so a list that holds a NaN is
/// not equal to itself. Pairs of shared parts are compared once.
pub fn equal(a: &Value, b: &Value) -> bool {
    let mut seen: HashSet<(usize, usize)> = HashSet::new();
    let mut work: Vec<(&Value, &Value)> = vec![(a, b)];
    while let Some((a, b)) = work.pop() {
        if let (Some((x, true)), Some((y, true))) = (address(a), address(b))
            && !seen.insert((x, y))
        {
            continue;
        }
        let same = match (a, b) {
            (Value::Unit, Value::Unit) => true,
            (Value::Bool(x), Value::Bool(y)) => x == y,
            (Value::Int(x), Value::Int(y)) => x == y,
            (Value::Float(x), Value::Float(y)) => x == y,
            (Value::Str(x), Value::Str(y)) | (Value::Path(x), Value::Path(y)) => **x == **y,
            (Value::Bytes(x), Value::Bytes(y)) => **x == **y,
            (Value::Json(x), Value::Json(y)) => crate::json::equal(x, y),
            (Value::List(x), Value::List(y)) | (Value::Struct(_, x), Value::Struct(_, y)) => {
                work.extend(x.iter().zip(y.iter()));
                x.len() == y.len()
            }
            (Value::Variant(_, i, x), Value::Variant(_, j, y)) => {
                if let (Some(x), Some(y)) = (x, y) {
                    work.extend(x.iter().zip(y.iter()));
                }
                i == j
            }
            (Value::Map(x), Value::Map(y)) => {
                let mut same = x.len() == y.len();
                for (key, v) in x.iter() {
                    match y.get(key) {
                        Some(w) if same => work.push((v, w)),
                        _ => {
                            same = false;
                            break;
                        }
                    }
                }
                same
            }
            _ => false,
        };
        if !same {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_very_deep_value_is_compared_and_dropped_without_the_stack() {
        let deep = || (0..1_000_000).fold(Value::none(), |v, _| Value::some(v));
        let (a, b) = (deep(), deep());
        assert!(equal(&a, &b));
        assert!(!equal(&a, &Value::some(b)));
    }

    #[test]
    fn values_that_share_their_parts_compare_in_linear_time() {
        let twice = || (0..200).fold(Value::Int(1), |v, _| Value::list(vec![v.clone(), v]));
        assert!(equal(&twice(), &twice()));
    }

    #[test]
    fn content_is_counted_while_it_lives_and_once_when_it_is_shared() {
        let before = live_bytes();
        let text = Value::str("abcd");
        assert_eq!(live_bytes() - before, 4);
        let list = Value::list(vec![text.clone(), text.clone(), Value::Int(1)]);
        assert_eq!(live_bytes() - before, 4 + 3 * LIST_ELEMENT);
        let again = list.clone();
        assert_eq!(live_bytes() - before, 4 + 3 * LIST_ELEMENT);
        let mut map = Entries::default();
        map.set(Key::Int(1), list);
        map.set(Key::Int(1), Value::Unit);
        assert_eq!(live_bytes() - before, 4 + 3 * LIST_ELEMENT + MAP_ENTRY);
        drop((map, again, text));
        assert_eq!(live_bytes(), before);
    }

    #[test]
    fn a_map_keeps_the_order_its_keys_were_added_in() {
        let mut m = Entries::default();
        for k in [3, 1, 2] {
            m.set(Key::Int(k), Value::Int(k * 10));
        }
        m.take(&Key::Int(1));
        m.set(Key::Int(3), Value::Int(0));
        m.set(Key::Int(1), Value::Int(5));
        let keys: Vec<i64> = m
            .iter()
            .map(|(k, _)| if let Key::Int(n) = k { *n } else { 0 })
            .collect();
        assert_eq!(keys, [3, 2, 1]);
    }

    #[test]
    fn nan_is_not_equal_to_itself_inside_a_list() {
        let l = Value::list(vec![Value::Float(f64::NAN)]);
        assert!(!equal(&l, &l.clone()));
    }
}
