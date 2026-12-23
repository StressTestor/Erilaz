//! The standard library (SPEC 11).

use std::io::Read;
use std::rc::Rc;

use erilaz_capability::Checked;
use erilaz_checker::types::{Spelling, type_text};
use erilaz_checker::{Builtin, Type};
use erilaz_core::limits::{MAX_LIST_LEN, MAX_MAP_LEN, MAX_STRING_BYTES};
use erilaz_core::{Code, Span};

use crate::digest::{hmac_sha256, same, sha256};
use crate::encode::{Base64, base64, hex, parse_base64, parse_hex};
use crate::interp::{Interp, Stop, V, Wrong, at, join_lists, out_of_range, too_long};
use crate::json::{self, Layout, NoText, Node};
use crate::sort::merge_sort;
use crate::typed_json;
use crate::value::{Blob, Items, Key, Text, Value, equal};
use crate::{printable, quote};

type W<T = Value> = Result<T, Wrong>;

fn int(n: usize) -> Value {
    Value::Int(i64::try_from(n).unwrap_or(i64::MAX))
}

/// A text that is not longer than the limit.
fn text(s: String) -> W {
    if s.len() > MAX_STRING_BYTES {
        return Err((Code::E3006, too_long("string", MAX_STRING_BYTES)));
    }
    Ok(Value::str(s))
}

fn list(items: Vec<Value>) -> W {
    if items.len() > MAX_LIST_LEN {
        return Err((Code::E3006, too_long("list", MAX_LIST_LEN)));
    }
    Ok(Value::list(items))
}

/// A list of what an iterator gives, which stops as soon as it is too long.
fn collect(items: impl Iterator<Item = Value>) -> W {
    list(items.take(MAX_LIST_LEN.saturating_add(1)).collect())
}

fn text_err(r: Result<Value, &str>) -> Value {
    Value::result(r.map_err(str::to_string))
}

/// The payload of `\some`, `\ok` or `\err`, and which of them it is.
fn unwrap(v: &Value) -> Option<(u32, u32, Option<&Value>)> {
    match v {
        Value::Variant(def, v, payload) => {
            Some((*def, *v, payload.as_ref().and_then(|p| p.first())))
        }
        _ => None,
    }
}

/// The value inside `\some` or `\ok`.
fn good(v: &Value) -> Option<&Value> {
    use erilaz_checker::types::{OPTION, RESULT};
    match unwrap(v)? {
        (OPTION, 1, inner) | (RESULT, 0, inner) => inner,
        _ => None,
    }
}

/// The value inside `\err`.
fn bad(v: &Value) -> Option<&Value> {
    match unwrap(v)? {
        (erilaz_checker::types::RESULT, 1, inner) => inner,
        _ => None,
    }
}

fn is_key_of_items(items: &[Value], x: &Value) -> bool {
    items.iter().any(|v| equal(v, x))
}

/// A path that is a name for a file: not empty, and without control characters.
fn path_text(s: &str) -> Result<(), &'static str> {
    if s.is_empty() {
        Err("a path cannot be empty")
    } else if s.chars().any(char::is_control) {
        Err("a path cannot hold a control character")
    } else {
        Ok(())
    }
}

/// `name` below `base`, by the rule of SPEC 6.4.
fn join_path(base: &str, name: &str) -> Result<Value, &'static str> {
    path_text(name)?;
    if name.contains('\\') || name.split('/').any(|part| matches!(part, "" | "." | "..")) {
        return Err("the name could lead out of the directory");
    }
    let slash = if base.ends_with('/') { "" } else { "/" };
    let whole = [base, slash, name].concat();
    Ok(Value::Path(Text::new(whole)))
}

fn parse_int(s: &str) -> Option<i64> {
    let digits = s.strip_prefix('-').unwrap_or(s);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

fn parse_float(s: &str) -> Option<f64> {
    let body = s.strip_prefix('-').unwrap_or(s);
    let (mantissa, exponent) = match body.split_once(['e', 'E']) {
        Some((m, e)) => (m, Some(e.strip_prefix(['+', '-']).unwrap_or(e))),
        None => (body, None),
    };
    let (whole, fraction) = match mantissa.split_once('.') {
        Some((w, f)) => (w, Some(f)),
        None => (mantissa, None),
    };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !digits(whole) || !fraction.is_none_or(digits) || !exponent.is_none_or(digits) {
        return None;
    }
    s.parse().ok().filter(|x: &f64| x.is_finite())
}

/// The bounds of a range inside something of this length.
fn bounds(start: i64, end: i64, len: usize) -> Option<(usize, usize)> {
    let start = usize::try_from(start).ok()?;
    let end = usize::try_from(end).ok()?;
    (start <= end && end <= len).then_some((start, end))
}

fn substring(s: &str, start: i64, end: i64) -> Result<Value, &'static str> {
    let wrong = "the range is not inside the text";
    // The number of code points is counted only as far as the end of the range.
    let (start, end) = bounds(start, end, s.len()).ok_or(wrong)?;
    let offset = |n: usize| {
        s.char_indices()
            .map(|(i, _)| i)
            .chain([s.len()])
            .nth(n)
            .ok_or(wrong)
    };
    let part = s.get(offset(start)?..offset(end)?).ok_or(wrong)?;
    Ok(Value::str(part))
}

fn shift(a: i64, n: i64, left: bool) -> W {
    let n = u32::try_from(n).ok().filter(|n| *n < 64).ok_or((
        Code::E3007,
        format!("a shift by {n} places: it must be from 0 to 63"),
    ))?;
    let bits = a.cast_unsigned();
    let moved = if left { bits << n } else { bits >> n };
    Ok(Value::Int(moved.cast_signed()))
}

#[allow(clippy::cast_possible_truncation)] // the range is checked first
fn to_int(x: f64) -> W {
    // 2^63 is a float; the largest `Int` is not.
    const TOP: f64 = 9_223_372_036_854_775_808.0;
    if x.is_nan() || !(-TOP..TOP).contains(&x) {
        return Err((Code::E3007, format!("`{x:?}` has no `Int`")));
    }
    Ok(Value::Int(x.trunc() as i64))
}

fn range(start: i64, end: i64) -> W {
    let count = end.checked_sub(start).unwrap_or(i64::MAX).max(0);
    if usize::try_from(count).map_or(true, |n| n > MAX_LIST_LEN) {
        return Err((Code::E3006, too_long("list", MAX_LIST_LEN)));
    }
    Ok(Value::list((start..end).map(Value::Int).collect()))
}

/// The built-ins that change their first argument.
pub(crate) fn change(b: Builtin, target: &mut Value, args: Vec<Value>) -> W {
    let mut args = args.into_iter();
    let (first, second) = (args.next(), args.next());
    match (b, target, first, second) {
        (Builtin::Push, Value::List(xs), Some(x), None) => {
            if xs.len() >= MAX_LIST_LEN {
                return Err((Code::E3006, too_long("list", MAX_LIST_LEN)));
            }
            Rc::make_mut(xs).change(|v| v.push(x));
            Ok(Value::Unit)
        }
        (Builtin::Pop, Value::List(xs), None, None) => {
            Ok(Value::option(Rc::make_mut(xs).change(Vec::pop)))
        }
        (Builtin::Insert, Value::List(xs), Some(Value::Int(i)), Some(x)) => {
            if xs.len() >= MAX_LIST_LEN {
                return Err((Code::E3006, too_long("list", MAX_LIST_LEN)));
            }
            let len = xs.len();
            let at = usize::try_from(i).ok().filter(|i| *i <= len).ok_or((
                Code::E3007,
                format!("cannot insert at {i}: it must be from 0 to {len}"),
            ))?;
            Rc::make_mut(xs).change(|v| v.insert(at, x));
            Ok(Value::Unit)
        }
        (Builtin::Take, Value::List(xs), Some(Value::Int(i)), None) => {
            let len = xs.len();
            let at = usize::try_from(i)
                .ok()
                .filter(|i| *i < len)
                .ok_or_else(|| out_of_range(i, len))?;
            Ok(Rc::make_mut(xs).change(|v| v.remove(at)))
        }
        (Builtin::Take, Value::Map(m), Some(key), None) => {
            let found = Key::of(&key).and_then(|k| Rc::make_mut(m).take(&k));
            Ok(Value::option(found))
        }
        (Builtin::Wipe, Value::List(xs), None, None) => {
            *xs = Rc::new(Items::list(Vec::new()));
            Ok(Value::Unit)
        }
        (Builtin::Set, Value::Map(m), Some(key), Some(v)) => {
            let Some(key) = Key::of(&key) else {
                return Err(unfit(b));
            };
            if m.get(&key).is_none() && m.len() >= MAX_MAP_LEN {
                return Err((Code::E3006, too_long("map", MAX_MAP_LEN)));
            }
            Rc::make_mut(m).set(key, v);
            Ok(Value::Unit)
        }
        _ => Err(unfit(b)),
    }
}

fn unfit(b: Builtin) -> Wrong {
    (
        Code::E6001,
        format!(
            "internal error: `\\{}` was given arguments of other types. This is a bug in \
             erilaz, not in the program",
            b.keys()
        ),
    )
}

/// The built-ins that need nothing but their arguments. None when `b` is not one of them.
fn pure(b: Builtin, args: &[Value]) -> Option<W> {
    use Builtin as B;
    use Value::{Bytes, Float, Int, Json, List, Map, Path, Sealed, Str};
    let option = |v: Option<Value>| Ok(Value::option(v));
    let boolean = |b: bool| Ok(Value::Bool(b));
    let bytes = |b: Vec<u8>| Bytes(Blob::new(b));
    Some(match (b, args) {
        // texts
        (B::Show, [Str(s)]) => text(quote(s)),
        (B::Length, [Str(s)]) => Ok(int(s.chars().count())),
        (B::ByteLength, [Str(s)]) => Ok(int(s.len())),
        (B::ToUpper, [Str(s)]) => text(s.to_uppercase()),
        (B::ToLower, [Str(s)]) => text(s.to_lowercase()),
        (B::Trim, [Str(s)]) => text(s.trim().to_string()),
        (B::Split | B::Rewrite, [Str(_), Str(sep), ..]) if sep.is_empty() => {
            Err((Code::E3007, "the text to look for is empty".to_string()))
        }
        (B::Split, [Str(s), Str(sep)]) => collect(s.split(&**sep).map(Value::str)),
        (B::Rewrite, [Str(s), Str(from), Str(to)]) => {
            let count = s.matches(&**from).count();
            let size = s
                .len()
                .saturating_sub(count.saturating_mul(from.len()))
                .saturating_add(count.saturating_mul(to.len()));
            if size > MAX_STRING_BYTES {
                Err((Code::E3006, too_long("string", MAX_STRING_BYTES)))
            } else {
                text(s.replace(&**from, to))
            }
        }
        (B::Join, [List(parts), Str(sep)]) => join(parts, sep),
        (B::Has, [Str(s), Str(sub)]) => boolean(s.contains(&**sub)),
        (B::StartsWith, [Str(s), Str(p)]) => boolean(s.starts_with(&**p)),
        (B::EndsWith, [Str(s), Str(p)]) => boolean(s.ends_with(&**p)),
        (B::Find, [Str(s), Str(sub)]) => option(
            s.find(&**sub)
                .and_then(|i| s.get(..i))
                .map(|before| int(before.chars().count())),
        ),
        (B::Substring, [Str(s), Int(start), Int(end)]) => Ok(text_err(substring(s, *start, *end))),
        (B::Glyphs, [Str(s)]) => {
            let mut one = [0u8; 4];
            collect(s.chars().map(|c| Value::str(&*c.encode_utf8(&mut one))))
        }
        (B::Ord, [Str(s)]) => {
            let mut chars = s.chars();
            Ok(text_err(match (chars.next(), chars.next()) {
                (Some(c), None) => Ok(Int(i64::from(u32::from(c)))),
                _ => Err("the text is not one code point"),
            }))
        }
        (B::Glyph, [Int(n)]) => Ok(text_err(
            u32::try_from(*n)
                .ok()
                .and_then(char::from_u32)
                .map(|c| Value::str(c.to_string()))
                .ok_or("the number is not that of a code point"),
        )),
        (B::ParseInt, [Str(s)]) => option(parse_int(s).map(Int)),
        (B::ParseFloat, [Str(s)]) => option(parse_float(s).map(Float)),
        // paths
        (B::ToPath, [Str(s)]) => Ok(text_err(path_text(s).map(|()| Path(s.clone())))),
        (B::JoinPath, [Path(base), Str(name)]) => Ok(text_err(join_path(base, name))),
        // bytes and secrets
        (B::ToBytes, [Str(s)]) => Ok(bytes(s.as_bytes().to_vec())),
        (B::ToText, [Bytes(b)]) => Ok(text_err(
            std::str::from_utf8(b)
                .map(Value::str)
                .map_err(|_| "the bytes are not UTF-8"),
        )),
        (B::FromList, [List(xs)]) => Ok(text_err(
            xs.iter()
                .map(|x| match x {
                    Int(n) => u8::try_from(*n).ok(),
                    _ => None,
                })
                .collect::<Option<Vec<u8>>>()
                .map(bytes)
                .ok_or("an element is not from 0 to 255"),
        )),
        (B::ToList, [Bytes(b)]) => collect(b.iter().map(|b| Int(i64::from(*b)))),
        (B::Hex, [Bytes(b)]) => text(hex(b)),
        (B::ParseHex, [Str(s)]) => Ok(Value::result(parse_hex(s).map(bytes))),
        (B::Base64, [Bytes(b)]) => text(base64(b, Base64::Standard)),
        (B::Base64Url, [Bytes(b)]) => text(base64(b, Base64::Url)),
        (B::ParseBase64, [Str(s)]) => {
            Ok(Value::result(parse_base64(s, Base64::Standard).map(bytes)))
        }
        (B::ParseBase64Url, [Str(s)]) => Ok(Value::result(parse_base64(s, Base64::Url).map(bytes))),
        (B::Seal, [Str(s)]) => Ok(Sealed(Blob::new(s.as_bytes().to_vec()))),
        (B::Seal, [Bytes(b)]) => Ok(Sealed(b.clone())),
        (B::Unseal, [Sealed(b)]) => Ok(Bytes(b.clone())),
        (B::Same, [Sealed(a), Sealed(b)] | [Bytes(a), Bytes(b)]) => boolean(same(a, b)),
        (B::Sha256, [Bytes(b)]) => Ok(bytes(sha256(b))),
        (B::KeyedSha256, [Sealed(key), Bytes(data)]) => Ok(bytes(hmac_sha256(key, data))),
        (B::Length, [Bytes(b)]) => Ok(int(b.len())),
        (B::Get, [Bytes(b), Int(i)]) => option(at(b, *i).map(|b| Int(i64::from(*b)))),
        (B::Segment, [Bytes(b), Int(start), Int(end)]) => Ok(text_err(
            bounds(*start, *end, b.len())
                .and_then(|(s, e)| b.get(s..e))
                .map(|part| bytes(part.to_vec()))
                .ok_or("the range is not inside the byte string"),
        )),
        // bits
        (B::BitAnd, [Int(a), Int(b)]) => Ok(Int(a & b)),
        (B::BitOr, [Int(a), Int(b)]) => Ok(Int(a | b)),
        (B::BitXor, [Int(a), Int(b)]) => Ok(Int(a ^ b)),
        (B::BitNot, [Int(a)]) => Ok(Int(!a)),
        (B::ShiftLeft, [Int(a), Int(n)]) => shift(*a, *n, true),
        (B::ShiftRight, [Int(a), Int(n)]) => shift(*a, *n, false),
        // lists
        (B::Length, [List(xs)]) => Ok(int(xs.len())),
        (B::Has, [List(xs), x]) => boolean(is_key_of_items(xs, x)),
        (B::Get, [List(xs), Int(i)]) => option(at(xs, *i).cloned()),
        (B::Append, [List(xs), List(ys)]) => join_lists(Rc::clone(xs), ys),
        (B::Flip, [List(xs)]) => Ok(Value::list(xs.iter().rev().cloned().collect())),
        (B::Range, [Int(end)]) => range(0, *end),
        (B::Range, [Int(start), Int(end)]) => range(*start, *end),
        (B::First, [List(xs)]) => option(xs.first().cloned()),
        (B::Last, [List(xs)]) => option(xs.last().cloned()),
        (B::Rest, [List(xs)]) => Ok(Value::list(xs.iter().skip(1).cloned().collect())),
        (B::Segment, [List(xs), Int(start), Int(end)]) => Ok(text_err(
            bounds(*start, *end, xs.len())
                .and_then(|(s, e)| xs.get(s..e))
                .map(|part| Value::list(part.to_vec()))
                .ok_or("the range is not inside the list"),
        )),
        (B::Sum, [List(xs)]) => xs
            .iter()
            .try_fold(0i64, |n, x| match x {
                Int(x) => n.checked_add(*x),
                _ => None,
            })
            .map(Int)
            .ok_or((Code::E3001, "the sum does not fit in an `Int`".to_string())),
        (B::Sort, [List(xs)]) => {
            let mut out = xs.to_vec();
            out.sort_by(|a, b| match (a, b) {
                (Int(a), Int(b)) => a.cmp(b),
                (Float(a), Float(b)) => a.total_cmp(b),
                (Str(a), Str(b)) => (**a).cmp(&**b),
                _ => std::cmp::Ordering::Equal,
            });
            Ok(Value::list(out))
        }
        // maps
        (B::Length, [Map(m)]) => Ok(int(m.len())),
        (B::Has, [Map(m), k]) => boolean(Key::of(k).is_some_and(|k| m.get(&k).is_some())),
        (B::Get, [Map(m), k]) => option(Key::of(k).and_then(|k| m.get(&k).cloned())),
        (B::Keys, [Map(m)]) => collect(m.iter().map(|(k, _)| k.value())),
        (B::Items, [Map(m)]) => collect(m.iter().map(|(_, v)| v.clone())),
        // options and results
        (B::IsSome | B::IsOk, [x]) => boolean(good(x).is_some()),
        (B::IsNone, [x]) => boolean(good(x).is_none()),
        (B::IsErr, [x]) => boolean(bad(x).is_some()),
        (B::UnwrapOr, [x, default]) => Ok(good(x).unwrap_or(default).clone()),
        (B::OkInner, [x]) => option(good(x).cloned()),
        (B::ErrInner, [x]) => option(bad(x).cloned()),
        // JSON
        (B::JsonParse, [Str(s)]) => Ok(Value::result(json::parse(s).map(Json))),
        (B::JsonStr, [Json(j)]) => json_text(j, Layout::Compact),
        (B::JsonPretty, [Json(j)]) => json_text(j, Layout::Pretty),
        (B::JsonGet, [Json(j), Str(key)]) => option(match &j.node {
            Node::Map(entries) => entries
                .iter()
                .find(|(k, _)| **k == **key)
                .map(|(_, v)| Json(Rc::clone(v))),
            _ => None,
        }),
        (B::JsonAt, [Json(j), Int(i)]) => option(match &j.node {
            Node::List(items) => at(items, *i).map(|v| Json(Rc::clone(v))),
            _ => None,
        }),
        (B::JsonKind, [Json(j)]) => Ok(Value::str(j.kind())),
        // numbers
        (B::Abs, [Int(n)]) => n.checked_abs().map(Int).ok_or((
            Code::E3001,
            format!("`\\abs({n})` does not fit in an `Int`"),
        )),
        (B::Abs, [Float(x)]) => Ok(Float(x.abs())),
        (B::Min, [Int(a), Int(b)]) => Ok(Int(*a.min(b))),
        (B::Max, [Int(a), Int(b)]) => Ok(Int(*a.max(b))),
        (B::Min, [Float(a), Float(b)]) => Ok(Float(a.min(*b))),
        (B::Max, [Float(a), Float(b)]) => Ok(Float(a.max(*b))),
        (B::Sqrt, [Float(x)]) => Ok(Float(x.sqrt())),
        (B::Floor, [Float(x)]) => Ok(Float(x.floor())),
        (B::RoundUp, [Float(x)]) => Ok(Float(x.ceil())),
        (B::Round, [Float(x)]) => Ok(Float(x.round())),
        (B::ToInt, [Float(x)]) => to_int(*x),
        #[allow(clippy::cast_precision_loss)] // the spec says it rounds
        (B::ToFloat, [Int(n)]) => Ok(Float(*n as f64)),
        (B::MinInt, []) => Ok(Int(i64::MIN)),
        (B::MaxInt, []) => Ok(Int(i64::MAX)),
        _ => return None,
    })
}

fn join(parts: &[Value], sep: &str) -> W {
    let parts: Vec<&str> = parts
        .iter()
        .filter_map(|p| match p {
            Value::Str(s) => Some(&**s),
            _ => None,
        })
        .collect();
    let gaps = parts.len().saturating_sub(1).saturating_mul(sep.len());
    let size = parts.iter().fold(gaps, |n, p| n.saturating_add(p.len()));
    if size > MAX_STRING_BYTES {
        return Err((Code::E3006, too_long("string", MAX_STRING_BYTES)));
    }
    text(parts.join(sep))
}

fn json_text(j: &json::Json, layout: Layout) -> W {
    json::text(j, layout, MAX_STRING_BYTES)
        .map(Value::str)
        .map_err(|e| match e {
            NoText::NotFinite => (
                Code::E3007,
                "a float that is not finite has no JSON text".to_string(),
            ),
            NoText::TooLong => (Code::E3006, too_long("string", MAX_STRING_BYTES)),
        })
}

impl Interp {
    /// Call a built-in that does not change its first argument.
    #[inline(never)]
    pub(crate) fn builtin(
        &mut self,
        b: Builtin,
        args: Vec<Value>,
        ty: Option<&Rc<Type>>,
        span: Span,
    ) -> V {
        let value = match pure(b, &args) {
            Some(result) => self.wrong(result, span)?,
            None => self.effect(b, &args, ty, span)?,
        };
        drop(args);
        self.memory(span)?;
        Ok(value)
    }

    #[inline(never)]
    fn effect(&mut self, b: Builtin, args: &[Value], ty: Option<&Rc<Type>>, span: Span) -> V {
        use Builtin as B;
        use Value::{Bytes, Int, Json, List, Path, Sealed, Str};
        match (b, args) {
            (B::Print, [Str(s)]) => self.write_out(&printable(s), span).map(|()| Value::Unit),
            (B::Println, [Str(s)]) => {
                let mut line = printable(s);
                line.push('\n');
                self.write_out(&line, span).map(|()| Value::Unit)
            }
            (B::Eprint, [Str(s)]) => self.write_err(&printable(s), span).map(|()| Value::Unit),
            (B::Eprintln, [Str(s)]) => {
                let mut line = printable(s);
                line.push('\n');
                self.write_err(&line, span).map(|()| Value::Unit)
            }
            (B::PrintRaw, [Str(s)]) => self.write_out(s, span).map(|()| Value::Unit),
            (B::EprintRaw, [Str(s)]) => self.write_err(s, span).map(|()| Value::Unit),
            (B::ReadLine, []) => {
                self.flush(span)?;
                Ok(Value::result(self.read_line()))
            }
            (B::ReadAll, []) => {
                self.flush(span)?;
                Ok(Value::result(self.read_all()))
            }
            (B::Args, []) => {
                let args = self.args.iter().map(|a| Value::str(a.as_str())).collect();
                Ok(Value::list(args))
            }
            (B::Exit, [Int(n)]) => {
                let low = i32::try_from(n & 255).unwrap_or(0);
                Err(Stop::Exit(low))
            }
            (B::ReadText, [Path(p)]) => {
                let read = self.grants.read(p, MAX_STRING_BYTES);
                let text = self.allowed(read, span)?.and_then(|bytes| {
                    String::from_utf8(bytes)
                        .map(Value::str)
                        .map_err(|_| "the file is not UTF-8".to_string())
                });
                Ok(Value::result(text))
            }
            (B::ReadBytes, [Path(p)]) => {
                let read = self.grants.read(p, MAX_STRING_BYTES);
                let read = self.allowed(read, span)?;
                Ok(Value::result(read.map(|b| Bytes(Blob::new(b)))))
            }
            (B::WriteText | B::AppendText, [Path(p), Str(s)]) => {
                let done = self.grants.write(p, s.as_bytes(), b == B::AppendText);
                let done = self.allowed(done, span)?;
                Ok(Value::result(done.map(|()| Value::Unit)))
            }
            (B::WriteBytes, [Path(p), Bytes(data)]) => {
                let done = self.grants.write(p, data, false);
                let done = self.allowed(done, span)?;
                Ok(Value::result(done.map(|()| Value::Unit)))
            }
            (B::FileExists, [Path(p)]) => match self.grants.exists(p) {
                Ok(found) => Ok(Value::Bool(found)),
                Err(d) => Err(self.denied(&d, span)),
            },
            (B::ListDir, [Path(p)]) => {
                let names = self.grants.list_dir(p, MAX_LIST_LEN);
                let names = self.allowed(names, span)?;
                Ok(Value::result(names.map(|names| {
                    Value::list(names.into_iter().map(Value::str).collect())
                })))
            }
            (B::Setting | B::SealedSetting, [Str(name)]) => match self.grants.env(name) {
                Err(d) => Err(self.denied(&d, span)),
                Ok(None) => Ok(Value::none()),
                Ok(Some(bytes)) if b == B::SealedSetting => {
                    Ok(Value::some(Sealed(Blob::new(bytes))))
                }
                // A value that is not UTF-8 is no `Str`.
                Ok(Some(bytes)) => Ok(Value::option(String::from_utf8(bytes).ok().map(Value::str))),
            },
            (B::Str, [v]) => {
                let shown = self
                    .show(v)
                    .ok_or((Code::E3006, too_long("string", MAX_STRING_BYTES)));
                self.wrong(shown, span).map(Value::str)
            }
            (B::TypeName, [_]) => {
                let ty = ty.map_or(&Type::Never, |t| &**t);
                Ok(Value::str(type_text(
                    ty,
                    &self.defs,
                    Spelling::Source(self.style),
                )))
            }
            (B::Unwrap, [x]) => match good(x) {
                Some(v) => Ok(v.clone()),
                None => Err(self.unwrap_failed(x, None, span)),
            },
            (B::Must, [x, Str(msg)]) => match good(x) {
                Some(v) => Ok(v.clone()),
                None => Err(self.unwrap_failed(x, Some(msg), span)),
            },
            (B::Dekode, [Json(j)]) => {
                let ty = ty.map_or(&Type::Never, |t| &**t);
                Ok(Value::result(typed_json::decode(j, ty, &self.defs)))
            }
            (B::ToJson, [x]) => {
                let encoded = typed_json::encode(x, &self.defs).map_err(|e| (Code::E3006, e));
                self.wrong(encoded, span).map(Json)
            }
            (B::Map, [List(xs), f]) => {
                let mut out = Vec::with_capacity(xs.len());
                for x in xs.iter() {
                    out.push(self.apply(f, vec![x.clone()], span)?);
                }
                Ok(Value::list(out))
            }
            (B::Filter, [List(xs), f]) => {
                let mut out = Vec::new();
                for x in xs.iter() {
                    if matches!(self.apply(f, vec![x.clone()], span)?, Value::Bool(true)) {
                        out.push(x.clone());
                    }
                }
                Ok(Value::list(out))
            }
            (B::Fold, [List(xs), start, f]) => {
                let mut acc = start.clone();
                for x in xs.iter() {
                    acc = self.apply(f, vec![acc, x.clone()], span)?;
                }
                Ok(acc)
            }
            (B::SortBy, [List(xs), f]) => {
                let sorted = merge_sort(xs.to_vec(), &mut |a, b| {
                    let order = self.apply(f, vec![a.clone(), b.clone()], span)?;
                    Ok(matches!(order, Int(n) if n > 0))
                })?;
                Ok(Value::list(sorted))
            }
            _ => {
                let (code, message) = unfit(b);
                Err(self.failure(code, message, span))
            }
        }
    }

    /// The result of an operation the grants allowed. One they did not ends the program.
    fn allowed<T>(&self, checked: Checked<T>, span: Span) -> V<Result<T, String>> {
        checked.map_err(|d| self.denied(&d, span))
    }

    fn unwrap_failed(&self, x: &Value, msg: Option<&str>, span: Span) -> Stop {
        let short = |s: &str| -> String {
            let mut out: String = s.chars().take(200).collect();
            if out.len() < s.len() {
                out.push('…');
            }
            quote(&out)
        };
        let held = match bad(x) {
            None => "`\\none`".to_string(),
            Some(Value::Str(s)) => format!("`\\err({})`", short(s)),
            Some(_) => "`\\err`".to_string(),
        };
        let message = match msg {
            Some(msg) => format!("{}, on {held}", short(msg)),
            None => format!("`\\unwrap` on {held}"),
        };
        self.failure(Code::E3004, message, span)
    }

    fn read_line(&mut self) -> Result<Value, String> {
        let mut bytes = Vec::new();
        let most = u64::try_from(MAX_STRING_BYTES).unwrap_or(u64::MAX);
        let mut limited = (&mut self.io.input).take(most.saturating_add(2));
        std::io::BufRead::read_until(&mut limited, b'\n', &mut bytes)
            .map_err(|_| "stdin could not be read".to_string())?;
        if bytes.is_empty() {
            return Ok(Value::none());
        }
        if bytes.pop_if(|b| *b == b'\n').is_some() {
            let _ = bytes.pop_if(|b| *b == b'\r');
        }
        if bytes.len() > MAX_STRING_BYTES {
            return Err("the line is too long".to_string());
        }
        String::from_utf8(bytes)
            .map(|s| Value::some(Value::str(s)))
            .map_err(|_| "the line is not UTF-8".to_string())
    }

    fn read_all(&mut self) -> Result<Value, String> {
        let mut bytes = Vec::new();
        let most = u64::try_from(MAX_STRING_BYTES).unwrap_or(u64::MAX);
        (&mut self.io.input)
            .take(most.saturating_add(1))
            .read_to_end(&mut bytes)
            .map_err(|_| "stdin could not be read".to_string())?;
        if bytes.len() > MAX_STRING_BYTES {
            return Err("the input is too long".to_string());
        }
        String::from_utf8(bytes)
            .map(Value::str)
            .map_err(|_| "the input is not UTF-8".to_string())
    }
}
