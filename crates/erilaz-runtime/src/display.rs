//! The printed form of a value (SPEC 10.4) and of a text (SPEC 11.1).

use std::fmt::Write;

use erilaz_checker::types::{Shape, TypeDef};
use erilaz_core::Style;
use erilaz_core::diag::is_hidden;
use erilaz_core::runes::{Keyword, ident_text};

use crate::encode::hex;
use crate::json::{Layout, text as json_text};
use crate::value::{Key, Value};

fn escape(out: &mut String, c: char) {
    match c {
        '\r' => out.push_str("\\r"),
        '\0' => out.push_str("\\0"),
        c => {
            let _ = write!(out, "\\u{{{:x}}}", u32::from(c));
        }
    }
}

/// A text as the printing functions write it: a control character other than the line
/// feed and the tab is written as an escape.
pub fn printable(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c.is_control() && c != '\n' && c != '\t' {
            escape(&mut out, c);
        } else {
            out.push(c);
        }
    }
    out
}

/// A text as a string literal writes it, with an escape for everything that cannot be
/// seen.
pub fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len().saturating_add(2));
    out.push('"');
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if is_hidden(c) => escape(&mut out, c),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// What the display of a value needs to know of the program.
pub struct Names<'a> {
    /// The declared types.
    pub defs: &'a [TypeDef],
    /// The name of a declared function.
    pub function: &'a dyn Fn(u32) -> String,
    /// Runes, or their ASCII form.
    pub style: Style,
}

impl Names<'_> {
    fn constructor(&self, def: u32, variant: Option<u32>) -> String {
        let name = self.defs.get(def as usize).and_then(|d| match variant {
            None => Some(&d.name),
            Some(v) => match &d.shape {
                Shape::Enum(variants) => variants.get(v as usize).map(|(n, _)| n),
                Shape::Struct(_) => None,
            },
        });
        name.map_or_else(|| "?".to_string(), |n| ident_text(n, self.style))
    }

    fn boolean(&self, b: bool) -> String {
        let kw = if b { Keyword::True } else { Keyword::False };
        kw.text(self.style)
    }
}

enum Work<'a> {
    /// A value, and whether it stands inside another.
    Value(&'a Value, bool),
    Key(&'a Key),
    Text(&'static str),
}

/// The display of a value, or none when it is longer than `limit` bytes. It uses a list
/// of work and not the stack, since a value can be of any depth.
pub fn display(v: &Value, names: &Names<'_>, limit: usize) -> Option<String> {
    let mut out = String::new();
    let mut work = vec![Work::Value(v, false)];
    while let Some(next) = work.pop() {
        if out.len() > limit {
            return None;
        }
        let (v, nested) = match next {
            Work::Text(s) => {
                out.push_str(s);
                continue;
            }
            Work::Key(k) => {
                match k {
                    Key::Int(n) => {
                        let _ = write!(out, "{n}");
                    }
                    Key::Bool(b) => out.push_str(&names.boolean(*b)),
                    Key::Str(s) => out.push_str(&quote(s)),
                }
                continue;
            }
            Work::Value(v, nested) => (v, nested),
        };
        match v {
            Value::Unit => out.push_str("()"),
            Value::Bool(b) => out.push_str(&names.boolean(*b)),
            Value::Int(n) => {
                let _ = write!(out, "{n}");
            }
            Value::Float(x) => {
                let _ = write!(out, "{x:?}");
            }
            Value::Str(s) | Value::Path(s) => {
                if nested {
                    out.push_str(&quote(s));
                } else {
                    out.push_str(s);
                }
            }
            Value::Bytes(b) if b.is_empty() => out.push_str("<bytes>"),
            Value::Bytes(b) => {
                if b.len() > limit {
                    return None;
                }
                let _ = write!(out, "<bytes {}>", hex(b));
            }
            Value::Sealed(_) => out.push_str("<sealed>"),
            Value::Func(id) => {
                let _ = write!(
                    out,
                    "<function {}>",
                    ident_text(&(names.function)(*id), names.style)
                );
            }
            Value::Ctor(def, variant) => {
                let _ = write!(out, "<function {}>", names.constructor(*def, *variant));
            }
            Value::Builtin(b, _) => {
                let _ = write!(out, "<builtin {}>", ident_text(&b.name(), names.style));
            }
            Value::Closure(..) => out.push_str("<closure>"),
            Value::Json(j) => {
                out.push_str(&json_text(j, Layout::Display, limit).ok()?);
            }
            Value::List(items) => {
                out.push('[');
                push_all(&mut work, items, "]");
            }
            Value::Struct(def, fields) => {
                out.push_str(&names.constructor(*def, None));
                out.push('(');
                push_all(&mut work, fields, ")");
            }
            Value::Variant(def, variant, payload) => {
                out.push_str(&names.constructor(*def, Some(*variant)));
                if let Some(payload) = payload {
                    out.push('(');
                    push_all(&mut work, payload, ")");
                }
            }
            Value::Map(map) => {
                out.push('{');
                work.push(Work::Text("}"));
                let mut left = map.len();
                for (key, value) in map.iter().rev() {
                    left = left.saturating_sub(1);
                    work.push(Work::Value(value, true));
                    work.push(Work::Text(": "));
                    work.push(Work::Key(key));
                    if left > 0 {
                        work.push(Work::Text(", "));
                    }
                }
            }
        }
    }
    (out.len() <= limit).then_some(out)
}

fn push_all<'a>(work: &mut Vec<Work<'a>>, items: &'a [Value], close: &'static str) {
    work.push(Work::Text(close));
    for (i, item) in items.iter().enumerate().rev() {
        work.push(Work::Value(item, true));
        if i > 0 {
            work.push(Work::Text(", "));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn printing_keeps_everything_but_control_characters() {
        assert_eq!(printable("a\tb\n\\ é ᚠ\u{200d}"), "a\tb\n\\ é ᚠ\u{200d}");
        assert_eq!(
            printable("\u{1b}[2J\r\0\u{9b}\u{7f}"),
            "\\u{1b}[2J\\r\\0\\u{9b}\\u{7f}"
        );
    }

    #[test]
    fn a_quoted_text_hides_nothing() {
        assert_eq!(
            quote("a\"\\\n\t\r\0\u{200b}\u{202e}\u{e0041}"),
            "\"a\\\"\\\\\\n\\t\\r\\0\\u{200b}\\u{202e}\\u{e0041}\""
        );
    }
}
